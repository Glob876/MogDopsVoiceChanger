use crate::audio::SAMPLE_RATE;
use crate::dsp::VoiceDsp;
use crate::params::VoiceSettings;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const PROCESS_CHUNK_SAMPLES: usize = 4096;

/// Ищет бинарник `ffmpeg` / `ffplay`: сначала рядом с исполняемым файлом
/// (для Windows-установщика со встроенным ffmpeg), затем в системном `PATH`.
fn find_media_tool(base_name: &str) -> PathBuf {
    let exe_name = if cfg!(target_os = "windows") {
        format!("{base_name}.exe")
    } else {
        base_name.to_string()
    };

    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(dir) = current_exe.parent() {
            let direct = dir.join(&exe_name);
            if direct.is_file() {
                return direct;
            }
            let nested = dir.join("ffmpeg").join(&exe_name);
            if nested.is_file() {
                return nested;
            }
        }
    }

    PathBuf::from(exe_name)
}

#[derive(Debug, Clone)]
pub struct ProcessSummary {
    pub output_path: PathBuf,
    pub samples_processed: u64,
    pub duration_secs: f32,
}

/// Открывает системный диалог выбора входного аудиофайла.
#[cfg(target_os = "linux")]
pub fn pick_input_audio_file() -> Option<PathBuf> {
    let output = Command::new("zenity")
        .args([
            "--file-selection",
            "--title=Выберите аудиофайл для обработки",
            "--file-filter=Аудио и видео | *.wav *.mp3 *.ogg *.flac *.m4a *.opus *.aac *.wma *.webm *.mp4 *.mkv *.mov",
            "--file-filter=Все файлы | *",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }
    let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path_str.is_empty() {
        None
    } else {
        Some(PathBuf::from(path_str))
    }
}

#[cfg(target_os = "windows")]
pub fn pick_input_audio_file() -> Option<PathBuf> {
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$d = New-Object System.Windows.Forms.OpenFileDialog
$d.Title = "Select audio file"
$d.Filter = "Audio & Video|*.wav;*.mp3;*.ogg;*.flac;*.m4a;*.opus;*.aac;*.wma;*.webm;*.mp4;*.mkv;*.mov|All files|*.*"
if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $d.FileName }
"#;
    let output = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", script])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path_str.is_empty() {
        None
    } else {
        Some(PathBuf::from(path_str))
    }
}

#[cfg(target_os = "macos")]
pub fn pick_input_audio_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Select audio file")
        .add_filter(
            "Audio & Video",
            &[
                "wav", "mp3", "ogg", "flac", "m4a", "opus", "aac", "wma", "webm", "mp4", "mkv",
                "mov",
            ],
        )
        .add_filter("All files", &["*"])
        .pick_file()
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn pick_input_audio_file() -> Option<PathBuf> {
    None
}

/// Открывает системный диалог сохранения выходного аудиофайла.
#[cfg(target_os = "linux")]
pub fn pick_output_audio_file(default_path: &Path) -> Option<PathBuf> {
    let default_str = default_path.to_string_lossy().to_string();
    let output = Command::new("zenity")
        .args([
            "--file-selection",
            "--save",
            "--confirm-overwrite",
            "--title=Сохранить обработанный файл как",
            &format!("--filename={default_str}"),
            "--file-filter=Аудио (wav, mp3, ogg, flac, m4a, opus) | *.wav *.mp3 *.ogg *.flac *.m4a *.opus",
            "--file-filter=Все файлы | *",
        ])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }
    let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path_str.is_empty() {
        None
    } else {
        Some(PathBuf::from(path_str))
    }
}

#[cfg(target_os = "windows")]
pub fn pick_output_audio_file(default_path: &Path) -> Option<PathBuf> {
    let escaped = default_path.to_string_lossy().replace('\'', "''");
    let script = format!(
        r#"
Add-Type -AssemblyName System.Windows.Forms
$d = New-Object System.Windows.Forms.SaveFileDialog
$d.Title = "Save processed audio file"
$d.FileName = '{escaped}'
$d.Filter = "Audio|*.wav;*.mp3;*.ogg;*.flac;*.m4a;*.opus|All files|*.*"
if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{ Write-Output $d.FileName }}
"#
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-STA", "-Command", &script])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let path_str = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if path_str.is_empty() {
        None
    } else {
        Some(PathBuf::from(path_str))
    }
}

#[cfg(target_os = "macos")]
pub fn pick_output_audio_file(default_path: &Path) -> Option<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .set_title("Save processed audio file")
        .add_filter("Audio", &["wav", "mp3", "ogg", "flac", "m4a", "opus"])
        .add_filter("All files", &["*"]);

    if let Some(file_name) = default_path.file_name().and_then(|name| name.to_str()) {
        dialog = dialog.set_file_name(file_name);
    }
    if let Some(parent) = default_path.parent()
        && !parent.as_os_str().is_empty()
    {
        dialog = dialog.set_directory(parent);
    }

    dialog.save_file()
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn pick_output_audio_file(_default_path: &Path) -> Option<PathBuf> {
    None
}

/// Предлагает путь выходного файла рядом со входным с понятным суффиксом пресета.
pub fn suggest_output_path(input_path: &Path, preset_name: &str) -> PathBuf {
    let parent = input_path.parent().unwrap_or_else(|| Path::new("."));
    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("audio");

    let safe_preset: String = preset_name
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let clean_preset = safe_preset.trim_matches('_');
    let suffix = if clean_preset.is_empty() {
        "filtered"
    } else {
        clean_preset
    };

    let ext = match input_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("wav" | "mp3" | "ogg" | "flac" | "m4a" | "opus") => {
            input_path.extension().and_then(|e| e.to_str()).unwrap_or("wav")
        }
        _ => "wav",
    };

    parent.join(format!("{stem}_{suffix}.{ext}"))
}

/// Прогоняет любой поддерживаемый `ffmpeg` аудио/видеофайл через текущий DSP-фильтр.
/// Работает потоково (блоками по 4096 сэмплов), поэтому не загружает весь файл в память.
pub fn process_audio_file(
    input_path: &Path,
    output_path: &Path,
    settings: &VoiceSettings,
) -> Result<ProcessSummary, String> {
    if !input_path.exists() {
        return Err(format!("Файл не найден: {}", input_path.display()));
    }
    if input_path == output_path {
        return Err("Входной и выходной пути не должны совпадать.".to_string());
    }

    let ffmpeg_bin = find_media_tool("ffmpeg");

    let mut decoder = Command::new(&ffmpeg_bin)
        .args([
            "-v",
            "error",
            "-nostdin",
            "-i",
        ])
        .arg(input_path)
        .args([
            "-vn",
            "-f",
            "f32le",
            "-acodec",
            "pcm_f32le",
            "-ac",
            "1",
            "-ar",
            &SAMPLE_RATE.to_string(),
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("Не удалось запустить ffmpeg (декодер): {err}"))?;

    let mut encoder = Command::new(&ffmpeg_bin)
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "f32le",
            "-ar",
            &SAMPLE_RATE.to_string(),
            "-ac",
            "1",
            "-i",
            "pipe:0",
        ])
        .arg(output_path)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| {
            let _ = decoder.kill();
            let _ = decoder.wait();
            format!("Не удалось запустить ffmpeg (кодер): {err}")
        })?;

    let mut dec_stdout = decoder
        .stdout
        .take()
        .ok_or_else(|| "Не удалось открыть поток чтения ffmpeg".to_string())?;
    let mut enc_stdin = encoder
        .stdin
        .take()
        .ok_or_else(|| "Не удалось открыть поток записи ffmpeg".to_string())?;

    let mut dsp = VoiceDsp::new(SAMPLE_RATE as f32);
    let mut raw_bytes = vec![0u8; PROCESS_CHUNK_SAMPLES * 4];
    let mut leftover = Vec::<u8>::with_capacity(4);
    let mut samples = Vec::<f32>::with_capacity(PROCESS_CHUNK_SAMPLES);
    let mut out_bytes = Vec::<u8>::with_capacity(PROCESS_CHUNK_SAMPLES * 4);
    let mut samples_processed: u64 = 0;

    loop {
        let read_count = match dec_stdout.read(&mut raw_bytes) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) => {
                let _ = decoder.kill();
                let _ = encoder.kill();
                let _ = decoder.wait();
                let _ = encoder.wait();
                return Err(format!("Ошибка чтения аудиопотока: {err}"));
            }
        };

        let mut combined_idx = 0usize;
        samples.clear();

        if !leftover.is_empty() {
            while leftover.len() < 4 && combined_idx < read_count {
                leftover.push(raw_bytes[combined_idx]);
                combined_idx += 1;
            }
            if leftover.len() == 4 {
                let sample = f32::from_le_bytes([leftover[0], leftover[1], leftover[2], leftover[3]]);
                samples.push(sample);
                leftover.clear();
            }
        }

        let remaining = &raw_bytes[combined_idx..read_count];
        let full_chunks = remaining.len() / 4;
        for chunk_idx in 0..full_chunks {
            let offset = chunk_idx * 4;
            let sample = f32::from_le_bytes([
                remaining[offset],
                remaining[offset + 1],
                remaining[offset + 2],
                remaining[offset + 3],
            ]);
            samples.push(sample);
        }

        let tail_start = full_chunks * 4;
        if tail_start < remaining.len() {
            leftover.extend_from_slice(&remaining[tail_start..]);
        }

        if samples.is_empty() {
            continue;
        }

        dsp.process_block(&mut samples, settings, false, false);
        samples_processed += samples.len() as u64;

        out_bytes.clear();
        for &sample in &samples {
            out_bytes.extend_from_slice(&sample.to_le_bytes());
        }

        if let Err(err) = enc_stdin.write_all(&out_bytes) {
            let _ = decoder.kill();
            let _ = decoder.wait();
            let enc_out = encoder.wait_with_output().ok();
            let stderr = enc_out
                .map(|o| String::from_utf8_lossy(&o.stderr).trim().to_string())
                .unwrap_or_default();
            if stderr.is_empty() {
                return Err(format!("Ошибка записи выходного файла: {err}"));
            }
            return Err(format!("Ошибка ffmpeg при записи: {stderr}"));
        }
    }

    drop(enc_stdin);
    let dec_out = decoder
        .wait_with_output()
        .map_err(|err| format!("Ошибка ожидания декодера ffmpeg: {err}"))?;
    let enc_out = encoder
        .wait_with_output()
        .map_err(|err| format!("Ошибка ожидания кодера ffmpeg: {err}"))?;

    if !dec_out.status.success() {
        let stderr = String::from_utf8_lossy(&dec_out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "ffmpeg не смог декодировать входной файл.".to_string()
        } else {
            format!("Ошибка декодирования: {stderr}")
        });
    }

    if !enc_out.status.success() {
        let stderr = String::from_utf8_lossy(&enc_out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "ffmpeg не смог сохранить выходной файл.".to_string()
        } else {
            format!("Ошибка сохранения: {stderr}")
        });
    }

    let duration_secs = samples_processed as f32 / SAMPLE_RATE as f32;
    Ok(ProcessSummary {
        output_path: output_path.to_path_buf(),
        samples_processed,
        duration_secs,
    })
}

/// Запускает прослушивание файла через `ffplay` в фоне.
pub fn preview_audio_file(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err("Файл ещё не создан.".to_string());
    }
    let ffplay_bin = find_media_tool("ffplay");
    Command::new(ffplay_bin)
        .args(["-nodisp", "-autoexit", "-loglevel", "quiet"])
        .arg(path)
        .spawn()
        .map_err(|err| format!("Не удалось запустить ffplay: {err}"))?;
    Ok(())
}

/// Открывает папку с файлом в системном файловом менеджере.
pub fn open_containing_folder(path: &Path) -> Result<(), String> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|err| format!("Failed to open folder: {err}"))?;
        return Ok(());
    }
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(dir)
            .spawn()
            .map_err(|err| format!("Failed to open folder: {err}"))?;
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(dir)
            .spawn()
            .map_err(|err| format!("Не удалось открыть папку: {err}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::builtin_presets;

    #[test]
    fn process_audio_file_creates_filtered_wav() {
        let temp_dir = std::env::temp_dir().join("mogdop_vc_file_test");
        let _ = std::fs::create_dir_all(&temp_dir);
        let input_path = temp_dir.join("in_tone.wav");
        let output_path = temp_dir.join("out_robot.wav");

        // Создаём 0.4 сек тестового тона 220 Гц через ffmpeg
        let gen_status = Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=220:duration=0.4",
            ])
            .arg(&input_path)
            .status()
            .expect("ffmpeg must be available");
        assert!(gen_status.success());

        let robot_preset = builtin_presets()
            .into_iter()
            .find(|p| p.name == "Робот")
            .expect("robot preset must exist");

        let summary = process_audio_file(&input_path, &output_path, &robot_preset.settings)
            .expect("file processing must succeed");

        assert!(summary.output_path.exists());
        assert!(summary.samples_processed > 10_000);
        assert!(summary.duration_secs > 0.35);

        let meta = std::fs::metadata(&output_path).expect("output metadata");
        assert!(meta.len() > 10_000);

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
