use crate::params::SharedParams;
use std::sync::Arc;

pub const VIRTUAL_SINK_NAME: &str = "mogdop_vc_sink";
pub const VIRTUAL_MIC_NAME: &str = "mogdop_vc_mic";
pub const SAMPLE_RATE: u32 = 48_000;
pub const CHUNK_FRAMES: usize = 512; // ~10.6 мс на блок при 48 кГц

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub name: String,
    pub label: String,
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use crate::dsp::VoiceDsp;
    use crate::pulse_simple::PulseStream;
    use std::process::Command;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, SyncSender, TrySendError};
    use std::thread::{self, JoinHandle};

    pub struct VirtualMicGuard {
        module_ids: Vec<u32>,
        pub active: bool,
        pub status_message: String,
    }

    impl VirtualMicGuard {
        pub fn inactive() -> Self {
            Self {
                module_ids: Vec::new(),
                active: false,
                status_message: "Виртуальный микрофон выключен".to_string(),
            }
        }

        pub fn ensure_created() -> Self {
            unload_stale_virtual_modules();

            let sink_arg = format!(
                "sink_name={VIRTUAL_SINK_NAME} sink_properties=device.description=\"MogDop's_Voice_Changer_Bus\""
            );
            let sink_result = Command::new("pactl")
                .args(["load-module", "module-null-sink", &sink_arg])
                .output();

            let sink_id = match sink_result {
                Ok(output) if output.status.success() => {
                    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    match text.parse::<u32>() {
                        Ok(id) => id,
                        Err(_) => {
                            return Self {
                                module_ids: Vec::new(),
                                active: false,
                                status_message: format!("Неожиданный ответ pactl: {text}"),
                            };
                        }
                    }
                }
                Ok(output) => {
                    let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    return Self {
                        module_ids: Vec::new(),
                        active: false,
                        status_message: format!("Не удалось создать виртуальный выход: {err}"),
                    };
                }
                Err(err) => {
                    return Self {
                        module_ids: Vec::new(),
                        active: false,
                        status_message: format!("Команда pactl недоступна: {err}"),
                    };
                }
            };

            let mic_arg = format!(
                "master={VIRTUAL_SINK_NAME}.monitor source_name={VIRTUAL_MIC_NAME} source_properties=device.description=\"MogDop's_Voice_Changer_Mic\""
            );
            let mic_result = Command::new("pactl")
                .args(["load-module", "module-remap-source", &mic_arg])
                .output();

            let mut module_ids = vec![sink_id];
            match mic_result {
                Ok(output) if output.status.success() => {
                    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    if let Ok(id) = text.parse::<u32>() {
                        module_ids.push(id);
                    }
                    Self {
                        module_ids,
                        active: true,
                        status_message: "Виртуальный микрофон готов (MogDop's Voice Changer Mic)"
                            .to_string(),
                    }
                }
                Ok(output) => {
                    let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    Self {
                        module_ids,
                        active: false,
                        status_message: format!("Ошибка создания виртуального микрофона: {err}"),
                    }
                }
                Err(err) => Self {
                    module_ids,
                    active: false,
                    status_message: format!("Ошибка запуска pactl: {err}"),
                },
            }
        }

        pub fn teardown(&mut self) {
            for module_id in self.module_ids.drain(..).rev() {
                let _ = Command::new("pactl")
                    .args(["unload-module", &module_id.to_string()])
                    .output();
            }
            self.active = false;
            self.status_message = "Виртуальный микрофон выключен".to_string();
        }
    }

    impl Drop for VirtualMicGuard {
        fn drop(&mut self) {
            self.teardown();
        }
    }

    fn unload_stale_virtual_modules() {
        let Ok(output) = Command::new("pactl")
            .args(["list", "short", "modules"])
            .output()
        else {
            return;
        };
        if !output.status.success() {
            return;
        }

        let text = String::from_utf8_lossy(&output.stdout);
        let mut ids_to_remove = Vec::new();
        for line in text.lines() {
            if line.contains(VIRTUAL_SINK_NAME) || line.contains(VIRTUAL_MIC_NAME) {
                if let Some(id_str) = line.split_whitespace().next() {
                    if let Ok(id) = id_str.parse::<u32>() {
                        ids_to_remove.push(id);
                    }
                }
            }
        }

        for id in ids_to_remove.into_iter().rev() {
            let _ = Command::new("pactl")
                .args(["unload-module", &id.to_string()])
                .output();
        }
    }

    pub fn list_input_devices() -> Vec<AudioDevice> {
        parse_pactl_devices("sources", |name| {
            !name.ends_with(".monitor") && name != VIRTUAL_MIC_NAME
        })
    }

    pub fn list_output_devices() -> Vec<AudioDevice> {
        parse_pactl_devices("sinks", |name| name != VIRTUAL_SINK_NAME)
    }

    fn parse_pactl_devices<F>(kind: &str, keep: F) -> Vec<AudioDevice>
    where
        F: Fn(&str) -> bool,
    {
        let Ok(output) = Command::new("pactl").args(["list", kind]).output() else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }

        let text = String::from_utf8_lossy(&output.stdout);
        let mut devices = Vec::new();
        let mut current_name: Option<String> = None;
        let mut current_desc: Option<String> = None;

        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.starts_with("Source #") || line.starts_with("Sink #") {
                push_device(&mut devices, current_name.take(), current_desc.take(), &keep);
            } else if let Some(name) = line.strip_prefix("Name:") {
                current_name = Some(name.trim().to_string());
            } else if let Some(desc) = line.strip_prefix("Description:") {
                current_desc = Some(desc.trim().to_string());
            }
        }
        push_device(&mut devices, current_name, current_desc, &keep);

        devices
    }

    fn push_device<F>(
        devices: &mut Vec<AudioDevice>,
        name: Option<String>,
        description: Option<String>,
        keep: &F,
    ) where
        F: Fn(&str) -> bool,
    {
        let Some(dev_name) = name else {
            return;
        };
        if !keep(&dev_name) {
            return;
        }
        let label = description.unwrap_or_else(|| dev_name.clone());
        devices.push(AudioDevice {
            name: dev_name,
            label,
        });
    }

    pub struct AudioEngine {
        stop_flag: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
        pub input_device: Option<String>,
        pub monitor_device: Option<String>,
        pub error_message: Arc<std::sync::Mutex<Option<String>>>,
    }

    impl AudioEngine {
        pub fn start(
            input_device: Option<String>,
            monitor_device: Option<String>,
            virtual_sink_enabled: bool,
            params: Arc<SharedParams>,
        ) -> Self {
            let stop_flag = Arc::new(AtomicBool::new(false));
            let stop_clone = Arc::clone(&stop_flag);
            let error_message = Arc::new(std::sync::Mutex::new(None));
            let error_clone = Arc::clone(&error_message);
            let input_clone = input_device.clone();
            let monitor_clone = monitor_device.clone();

            let handle = thread::Builder::new()
                .name("mogdop-audio-dsp".to_string())
                .spawn(move || {
                    let mut record_stream = match PulseStream::new_record(
                        "MogDop's Voice Changer",
                        "Mic Input",
                        input_clone.as_deref(),
                        SAMPLE_RATE,
                        1,
                        CHUNK_FRAMES,
                    ) {
                        Ok(stream) => stream,
                        Err(err) => {
                            set_error(&error_clone, format!("Ошибка входа: {err}"));
                            return;
                        }
                    };

                    let virtual_tx = if virtual_sink_enabled {
                        Some(spawn_playback_worker(
                            "mogdop-virtual-out".to_string(),
                            "Virtual Mic Output".to_string(),
                            Some(VIRTUAL_SINK_NAME.to_string()),
                            Arc::clone(&stop_clone),
                            Arc::clone(&error_clone),
                        ))
                    } else {
                        None
                    };

                    let mut monitor_tx: Option<SyncSender<Vec<f32>>> = None;
                    let mut dsp = VoiceDsp::new(SAMPLE_RATE as f32);
                    let mut mono_buf = vec![0.0f32; CHUNK_FRAMES];

                    while !stop_clone.load(Ordering::Relaxed) {
                        if let Err(err) = record_stream.read_f32(&mut mono_buf) {
                            set_error(&error_clone, format!("Сбой чтения микрофона: {err}"));
                            break;
                        }

                        let settings = params.snapshot();
                        let bypass = params.bypass.load(Ordering::Relaxed);
                        let mute = params.mute.load(Ordering::Relaxed);
                        let monitor_on = params.monitor_enabled.load(Ordering::Relaxed);

                        let (in_peak, out_peak) =
                            dsp.process_block(&mut mono_buf, &settings, bypass, mute);
                        params.set_meters(in_peak, out_peak, dsp.gate_is_open());
                        params
                            .processed_frames
                            .fetch_add(CHUNK_FRAMES as u64, Ordering::Relaxed);

                        if let Some(tx) = virtual_tx.as_ref() {
                            match tx.try_send(mono_buf.clone()) {
                                Ok(()) | Err(TrySendError::Full(_)) => {}
                                Err(TrySendError::Disconnected(_)) => {}
                            }
                        }

                        if monitor_on {
                            if monitor_tx.is_none() {
                                monitor_tx = Some(spawn_playback_worker(
                                    "mogdop-monitor-out".to_string(),
                                    "Headphone Monitor".to_string(),
                                    monitor_clone.clone(),
                                    Arc::clone(&stop_clone),
                                    Arc::clone(&error_clone),
                                ));
                            }
                            if let Some(tx) = monitor_tx.as_ref() {
                                match tx.try_send(mono_buf.clone()) {
                                    Ok(()) | Err(TrySendError::Full(_)) => {}
                                    Err(TrySendError::Disconnected(_)) => {
                                        monitor_tx = None;
                                        params.monitor_enabled.store(false, Ordering::Relaxed);
                                    }
                                }
                            }
                        } else if monitor_tx.is_some() {
                            monitor_tx = None;
                        }
                    }
                })
                .ok();

            Self {
                stop_flag,
                handle,
                input_device,
                monitor_device,
                error_message,
            }
        }

        pub fn take_error(&self) -> Option<String> {
            self.error_message
                .lock()
                .ok()
                .and_then(|mut guard| guard.take())
        }

        pub fn stop(&mut self) {
            self.stop_flag.store(true, Ordering::Relaxed);
            if let Some(handle) = self.handle.take() {
                let _ = handle.join();
            }
        }
    }

    impl Drop for AudioEngine {
        fn drop(&mut self) {
            self.stop();
        }
    }

    fn set_error(slot: &Arc<std::sync::Mutex<Option<String>>>, message: String) {
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(message);
        }
    }

    fn spawn_playback_worker(
        thread_name: String,
        stream_name: String,
        device_name: Option<String>,
        stop_flag: Arc<AtomicBool>,
        error_slot: Arc<std::sync::Mutex<Option<String>>>,
    ) -> SyncSender<Vec<f32>> {
        let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(4);
        let _ = thread::Builder::new()
            .name(thread_name)
            .spawn(move || {
                let mut stream = match PulseStream::new_playback(
                    "MogDop's Voice Changer",
                    &stream_name,
                    device_name.as_deref(),
                    SAMPLE_RATE,
                    1,
                    CHUNK_FRAMES,
                ) {
                    Ok(s) => s,
                    Err(err) => {
                        set_error(&error_slot, format!("Ошибка выхода ({stream_name}): {err}"));
                        return;
                    }
                };

                while !stop_flag.load(Ordering::Relaxed) {
                    match rx.recv_timeout(std::time::Duration::from_millis(200)) {
                        Ok(samples) => {
                            if let Err(err) = stream.write_f32(&samples) {
                                set_error(&error_slot, format!("Сбой вывода ({stream_name}): {err}"));
                                break;
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => continue,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            });
        tx
    }
}

#[cfg(not(target_os = "linux"))]
mod fallback {
    use super::*;

    pub struct VirtualMicGuard {
        pub active: bool,
        pub status_message: String,
    }

    impl VirtualMicGuard {
        pub fn inactive() -> Self {
            Self {
                active: false,
                status_message:
                    "Live virtual mic requires Linux PipeWire/PulseAudio (file filter works via bundled ffmpeg)"
                        .to_string(),
            }
        }

        pub fn ensure_created() -> Self {
            Self::inactive()
        }

        pub fn teardown(&mut self) {
            self.active = false;
        }
    }

    pub fn list_input_devices() -> Vec<AudioDevice> {
        Vec::new()
    }

    pub fn list_output_devices() -> Vec<AudioDevice> {
        Vec::new()
    }

    pub struct AudioEngine;

    impl AudioEngine {
        pub fn start(
            _input_device: Option<String>,
            _monitor_device: Option<String>,
            _virtual_sink_enabled: bool,
            _params: Arc<SharedParams>,
        ) -> Self {
            Self
        }

        pub fn take_error(&self) -> Option<String> {
            None
        }

        pub fn stop(&mut self) {}
    }
}

#[cfg(target_os = "linux")]
pub use linux::{list_input_devices, list_output_devices, AudioEngine, VirtualMicGuard};

#[cfg(not(target_os = "linux"))]
pub use fallback::{list_input_devices, list_output_devices, AudioEngine, VirtualMicGuard};
