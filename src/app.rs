use crate::audio::{
    list_input_devices, list_output_devices, AudioDevice, AudioEngine, VirtualMicGuard,
    CHUNK_FRAMES, SAMPLE_RATE,
};
use crate::file_processor::{
    open_containing_folder, pick_input_audio_file, pick_output_audio_file, preview_audio_file,
    process_audio_file, suggest_output_path, ProcessSummary,
};
use crate::i18n::{preset_display_name, tr, Language};
use crate::params::{SharedParams, VoiceSettings};
use crate::presets::{builtin_presets, AppConfig, VoicePreset};
use crate::tray::{start_tray_icon, TrayAction};
use eframe::egui::{
    self, Color32, CornerRadius, Margin, RichText, Stroke, StrokeKind, Vec2,
};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const BG_MAIN: Color32 = Color32::from_rgb(24, 26, 31);
const BG_PANEL: Color32 = Color32::from_rgb(32, 35, 42);
const BG_CARD: Color32 = Color32::from_rgb(37, 41, 49);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(50, 55, 66);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(232, 236, 242);
const TEXT_MUTED: Color32 = Color32::from_rgb(148, 156, 171);
const ACCENT: Color32 = Color32::from_rgb(56, 178, 92);
const COLOR_OK: Color32 = Color32::from_rgb(63, 185, 80);
const COLOR_WARN: Color32 = Color32::from_rgb(227, 179, 65);
const COLOR_DANGER: Color32 = Color32::from_rgb(229, 83, 75);

pub struct VoiceChangerApp {
    config: AppConfig,
    settings: VoiceSettings,
    params: Arc<SharedParams>,
    builtin_presets: Vec<VoicePreset>,
    new_preset_name: String,

    input_devices: Vec<AudioDevice>,
    output_devices: Vec<AudioDevice>,
    virtual_mic: VirtualMicGuard,
    audio_engine: Option<AudioEngine>,

    status_text: String,
    last_error: Option<String>,
    config_dirty: bool,

    // Обработка аудиофайла
    file_input_path: String,
    file_output_path: String,
    file_status: String,
    file_error: Option<String>,
    file_processing: bool,
    file_last_output: Option<PathBuf>,
    pick_input_rx: Option<Receiver<Option<PathBuf>>>,
    pick_output_rx: Option<Receiver<Option<PathBuf>>>,
    file_result_rx: Option<Receiver<Result<ProcessSummary, String>>>,
    tray_rx: Receiver<TrayAction>,

    screenshot_path: Option<String>,
    screenshot_requested: bool,
    frame_count: u32,
}

impl VoiceChangerApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_visual_theme(&cc.egui_ctx);

        let mut config = AppConfig::load();
        if let Ok(lang_env) = std::env::var("MOGDOP_LANG") {
            if lang_env.eq_ignore_ascii_case("en") {
                config.language = Language::En;
            } else if lang_env.eq_ignore_ascii_case("ru") {
                config.language = Language::Ru;
            }
        }
        let lang = config.language;

        let settings = config.last_settings.clone();
        let params = Arc::new(SharedParams::from_settings(&settings));
        params
            .monitor_enabled
            .store(config.monitor_enabled, Ordering::Relaxed);

        let input_devices = list_input_devices();
        let output_devices = list_output_devices();

        if config.selected_input.is_none() {
            config.selected_input = input_devices.first().map(|dev| dev.name.clone());
        }
        if config.selected_monitor_output.is_none() {
            config.selected_monitor_output = output_devices.first().map(|dev| dev.name.clone());
        }

        let virtual_mic = VirtualMicGuard::ensure_created();
        let status_text = if virtual_mic.active {
            tr(
                lang,
                "Виртуальный микрофон готов (MogDop's Voice Changer Mic)",
                "Virtual microphone ready (MogDop's Voice Changer Mic)",
            )
            .to_string()
        } else {
            virtual_mic.status_message.clone()
        };

        let audio_engine = if !input_devices.is_empty() || config.selected_input.is_some() {
            Some(AudioEngine::start(
                config.selected_input.clone(),
                config.selected_monitor_output.clone(),
                virtual_mic.active,
                Arc::clone(&params),
            ))
        } else {
            None
        };

        let tray_rx = start_tray_icon(lang);

        Self {
            config,
            settings,
            params,
            builtin_presets: builtin_presets(),
            new_preset_name: String::new(),
            input_devices,
            output_devices,
            virtual_mic,
            audio_engine,
            status_text,
            last_error: None,
            config_dirty: false,

            file_input_path: String::new(),
            file_output_path: String::new(),
            file_status: tr(
                lang,
                "Любой формат через ffmpeg (wav, mp3, ogg, flac, m4a, mp4...)",
                "Any format via ffmpeg (wav, mp3, ogg, flac, m4a, mp4...)",
            )
            .to_string(),
            file_error: None,
            file_processing: false,
            file_last_output: None,
            pick_input_rx: None,
            pick_output_rx: None,
            file_result_rx: None,
            tray_rx,

            screenshot_path: std::env::var("MOGDOP_SCREENSHOT_PATH").ok(),
            screenshot_requested: false,
            frame_count: 0,
        }
    }

    fn lang(&self) -> Language {
        self.config.language
    }

    fn set_language(&mut self, language: Language) {
        if self.config.language == language {
            return;
        }
        self.config.language = language;
        self.status_text = if self.virtual_mic.active {
            tr(
                language,
                "Виртуальный микрофон готов (MogDop's Voice Changer Mic)",
                "Virtual microphone ready (MogDop's Voice Changer Mic)",
            )
            .to_string()
        } else {
            tr(
                language,
                "Виртуальный микрофон выключен",
                "Virtual microphone disabled",
            )
            .to_string()
        };
        if !self.file_processing && self.file_last_output.is_none() {
            self.file_status = tr(
                language,
                "Любой формат через ffmpeg (wav, mp3, ogg, flac, m4a, mp4...)",
                "Any format via ffmpeg (wav, mp3, ogg, flac, m4a, mp4...)",
            )
            .to_string();
        }
        self.config_dirty = true;
        self.save_config_now();
    }

    fn refresh_devices(&mut self) {
        let lang = self.lang();
        self.input_devices = list_input_devices();
        self.output_devices = list_output_devices();
        self.status_text = match lang {
            Language::Ru => format!(
                "Устройства обновлены: {} вх., {} вых.",
                self.input_devices.len(),
                self.output_devices.len()
            ),
            Language::En => format!(
                "Devices refreshed: {} in, {} out",
                self.input_devices.len(),
                self.output_devices.len()
            ),
        };
    }

    fn restart_audio_engine(&mut self) {
        if let Some(mut engine) = self.audio_engine.take() {
            engine.stop();
        }
        self.audio_engine = Some(AudioEngine::start(
            self.config.selected_input.clone(),
            self.config.selected_monitor_output.clone(),
            self.virtual_mic.active,
            Arc::clone(&self.params),
        ));
        self.last_error = None;
    }

    fn toggle_virtual_mic(&mut self) {
        let lang = self.lang();
        if self.virtual_mic.active {
            self.virtual_mic.teardown();
            self.status_text = tr(
                lang,
                "Виртуальный микрофон выключен",
                "Virtual microphone disabled",
            )
            .to_string();
            self.restart_audio_engine();
        } else {
            self.virtual_mic = VirtualMicGuard::ensure_created();
            self.status_text = if self.virtual_mic.active {
                tr(
                    lang,
                    "Виртуальный микрофон готов (MogDop's Voice Changer Mic)",
                    "Virtual microphone ready (MogDop's Voice Changer Mic)",
                )
                .to_string()
            } else {
                self.virtual_mic.status_message.clone()
            };
            self.restart_audio_engine();
        }
    }

    fn apply_preset(&mut self, preset: &VoicePreset) {
        let lang = self.lang();
        self.settings = preset.settings.clone();
        self.config.active_preset_name = preset.name.clone();
        self.config.last_settings = self.settings.clone();
        self.params.apply_settings(&self.settings);
        self.config_dirty = true;
        let display = preset_display_name(lang, &preset.name, preset.builtin);
        self.status_text = format!("{}: {}", tr(lang, "Пресет", "Preset"), display);
    }

    fn save_custom_preset(&mut self) {
        let lang = self.lang();
        let name = self.new_preset_name.trim().to_string();
        if name.is_empty() {
            self.status_text = tr(lang, "Введите название пресета", "Enter a preset name")
                .to_string();
            return;
        }

        if let Some(existing) = self
            .config
            .custom_presets
            .iter_mut()
            .find(|preset| preset.name.eq_ignore_ascii_case(&name))
        {
            existing.settings = self.settings.clone();
        } else {
            self.config.custom_presets.push(VoicePreset {
                name: name.clone(),
                builtin: false,
                settings: self.settings.clone(),
            });
        }

        self.config.active_preset_name = name.clone();
        self.config.last_settings = self.settings.clone();
        self.new_preset_name.clear();
        self.config_dirty = true;
        self.save_config_now();
        self.status_text = format!("{}: {}", tr(lang, "Сохранён пресет", "Saved preset"), name);
    }

    fn delete_active_custom_preset(&mut self) {
        let lang = self.lang();
        let active_name = self.config.active_preset_name.clone();
        let before = self.config.custom_presets.len();
        self.config
            .custom_presets
            .retain(|preset| preset.name != active_name);
        if self.config.custom_presets.len() < before {
            self.config.active_preset_name = "Чистый".to_string();
            self.config_dirty = true;
            self.save_config_now();
            self.status_text = format!(
                "{}: {}",
                tr(lang, "Удалён пресет", "Deleted preset"),
                active_name
            );
        }
    }

    fn is_active_preset_custom(&self) -> bool {
        self.config
            .custom_presets
            .iter()
            .any(|preset| preset.name == self.config.active_preset_name)
    }

    fn save_config_now(&mut self) {
        self.config.last_settings = self.settings.clone();
        if let Err(err) = self.config.save() {
            self.last_error = Some(err);
        } else {
            self.config_dirty = false;
        }
    }

    fn poll_file_jobs(&mut self) {
        let lang = self.lang();
        if let Some(rx) = &self.pick_input_rx {
            if let Ok(choice) = rx.try_recv() {
                self.pick_input_rx = None;
                if let Some(path) = choice {
                    let suggested = suggest_output_path(&path, &self.config.active_preset_name);
                    self.file_input_path = path.to_string_lossy().to_string();
                    self.file_output_path = suggested.to_string_lossy().to_string();
                    self.file_error = None;
                    self.file_status = tr(
                        lang,
                        "Файл выбран. Нажмите «Обработать».",
                        "File selected. Click Process.",
                    )
                    .to_string();
                }
            }
        }

        if let Some(rx) = &self.pick_output_rx {
            if let Ok(choice) = rx.try_recv() {
                self.pick_output_rx = None;
                if let Some(path) = choice {
                    self.file_output_path = path.to_string_lossy().to_string();
                    self.file_error = None;
                }
            }
        }

        if let Some(rx) = &self.file_result_rx {
            if let Ok(result) = rx.try_recv() {
                self.file_result_rx = None;
                self.file_processing = false;
                match result {
                    Ok(summary) => {
                        self.file_error = None;
                        let name = summary
                            .output_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("file");
                        self.file_status = match lang {
                            Language::Ru => {
                                format!("Готово ({:.1} сек): {name}", summary.duration_secs)
                            }
                            Language::En => {
                                format!("Done ({:.1} s): {name}", summary.duration_secs)
                            }
                        };
                        self.file_last_output = Some(summary.output_path);
                    }
                    Err(err) => {
                        self.file_error = Some(err);
                    }
                }
            }
        }
    }

    fn start_pick_input_file(&mut self) {
        if self.pick_input_rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pick_input_rx = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(pick_input_audio_file());
        });
    }

    fn start_pick_output_file(&mut self) {
        if self.pick_output_rx.is_some() {
            return;
        }
        let default_path = if !self.file_output_path.trim().is_empty() {
            PathBuf::from(self.file_output_path.trim())
        } else if !self.file_input_path.trim().is_empty() {
            suggest_output_path(
                &PathBuf::from(self.file_input_path.trim()),
                &self.config.active_preset_name,
            )
        } else {
            PathBuf::from("output.wav")
        };

        let (tx, rx) = mpsc::channel();
        self.pick_output_rx = Some(rx);
        thread::spawn(move || {
            let _ = tx.send(pick_output_audio_file(&default_path));
        });
    }

    fn start_file_processing(&mut self) {
        let lang = self.lang();
        if self.file_processing {
            return;
        }
        let input_str = self.file_input_path.trim().to_string();
        if input_str.is_empty() {
            self.file_error = Some(
                tr(
                    lang,
                    "Сначала выберите входной аудиофайл.",
                    "Select an input audio file first.",
                )
                .to_string(),
            );
            return;
        }
        let input_path = PathBuf::from(&input_str);

        let output_path = if self.file_output_path.trim().is_empty() {
            let suggested = suggest_output_path(&input_path, &self.config.active_preset_name);
            self.file_output_path = suggested.to_string_lossy().to_string();
            suggested
        } else {
            PathBuf::from(self.file_output_path.trim())
        };

        let settings = self.settings.clone();
        let is_custom = self.is_active_preset_custom();
        let display_preset =
            preset_display_name(lang, &self.config.active_preset_name, !is_custom);
        let (tx, rx) = mpsc::channel();
        self.file_result_rx = Some(rx);
        self.file_processing = true;
        self.file_error = None;
        self.file_status = match lang {
            Language::Ru => format!("Обработка фильтром «{display_preset}»..."),
            Language::En => format!("Processing with “{display_preset}”..."),
        };

        thread::spawn(move || {
            let result = process_audio_file(&input_path, &output_path, &settings);
            let _ = tx.send(result);
        });
    }

    fn render_top_bar(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .inner_margin(Margin::symmetric(14, 10))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("MogDop's Voice Changer")
                            .size(17.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );

                    ui.add_space(12.0);

                    let dot_color = if self.virtual_mic.active {
                        ACCENT
                    } else {
                        TEXT_MUTED
                    };
                    let mic_label = if self.virtual_mic.active {
                        tr(lang, "     Вирт. микрофон: Вкл", "     Virtual Mic: On")
                    } else {
                        tr(lang, "     Вирт. микрофон: Выкл", "     Virtual Mic: Off")
                    };

                    let toggle_btn = egui::Button::new(
                        RichText::new(mic_label)
                            .size(12.5)
                            .color(if self.virtual_mic.active {
                                TEXT_PRIMARY
                            } else {
                                TEXT_MUTED
                            }),
                    )
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, dot_color.linear_multiply(0.8)))
                    .corner_radius(CornerRadius::same(6));

                    let btn_resp = ui.add(toggle_btn);
                    let dot_center =
                        egui::pos2(btn_resp.rect.left() + 12.0, btn_resp.rect.center().y);
                    ui.painter().circle_filled(dot_center, 3.8, dot_color);
                    if btn_resp.clicked() {
                        self.toggle_virtual_mic();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut mute = self.params.mute.load(Ordering::Relaxed);
                        let mute_btn = egui::Button::new(
                            RichText::new(tr(lang, "Выкл звук", "Mute"))
                                .size(12.5)
                                .color(if mute { Color32::WHITE } else { TEXT_PRIMARY }),
                        )
                        .fill(if mute { COLOR_DANGER } else { BG_CARD })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if mute { COLOR_DANGER } else { BORDER_SUBTLE },
                        ))
                        .corner_radius(CornerRadius::same(6));

                        if ui.add(mute_btn).clicked() {
                            mute = !mute;
                            self.params.mute.store(mute, Ordering::Relaxed);
                        }

                        let mut bypass = self.params.bypass.load(Ordering::Relaxed);
                        let bypass_btn = egui::Button::new(
                            RichText::new(tr(lang, "Обход", "Bypass"))
                                .size(12.5)
                                .color(if bypass { Color32::WHITE } else { TEXT_PRIMARY }),
                        )
                        .fill(if bypass {
                            COLOR_WARN.linear_multiply(0.85)
                        } else {
                            BG_CARD
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if bypass { COLOR_WARN } else { BORDER_SUBTLE },
                        ))
                        .corner_radius(CornerRadius::same(6));

                        if ui.add(bypass_btn).clicked() {
                            bypass = !bypass;
                            self.params.bypass.store(bypass, Ordering::Relaxed);
                        }

                        ui.add_space(6.0);
                        // Компактный переключатель языка RU / EN
                        let en_selected = lang == Language::En;
                        if language_chip(ui, "EN", en_selected).clicked() {
                            self.set_language(Language::En);
                        }
                        let ru_selected = lang == Language::Ru;
                        if language_chip(ui, "RU", ru_selected).clicked() {
                            self.set_language(Language::Ru);
                        }
                    });
                });
            });
    }

    fn render_bottom_bar(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        egui::TopBottomPanel::bottom("bottom_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .inner_margin(Margin::symmetric(14, 7))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(error) = &self.last_error {
                        ui.label(RichText::new(error).size(12.0).color(COLOR_DANGER));
                    } else {
                        ui.label(
                            RichText::new(&self.status_text)
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let reset_btn = egui::Button::new(
                            RichText::new(tr(lang, "Сбросить", "Reset"))
                                .size(12.0)
                                .color(TEXT_PRIMARY),
                        )
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(5));

                        if ui.add(reset_btn).clicked() {
                            let clean = VoicePreset {
                                name: "Чистый".to_string(),
                                builtin: true,
                                settings: VoiceSettings::default(),
                            };
                            self.apply_preset(&clean);
                            self.save_config_now();
                        }

                        ui.add_space(10.0);
                        let latency_ms = (CHUNK_FRAMES as f32 / SAMPLE_RATE as f32) * 1000.0;
                        let info_text = match lang {
                            Language::Ru => format!(
                                "{SAMPLE_RATE} Гц · блок {CHUNK_FRAMES} сэмплов (~{latency_ms:.1} мс)"
                            ),
                            Language::En => format!(
                                "{SAMPLE_RATE} Hz · block {CHUNK_FRAMES} samples (~{latency_ms:.1} ms)"
                            ),
                        };
                        ui.label(RichText::new(info_text).size(11.5).color(TEXT_MUTED));
                    });
                });
            });
    }

    fn render_presets_panel(&mut self, ctx: &egui::Context) {
        let lang = self.lang();
        egui::SidePanel::left("presets_panel")
            .resizable(false)
            .exact_width(216.0)
            .frame(
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .inner_margin(Margin::symmetric(12, 12))
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(tr(lang, "ПРЕСЕТЫ", "PRESETS"))
                        .size(11.0)
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.add_space(8.0);

                egui::ScrollArea::vertical()
                    .id_salt("presets_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let builtins = self.builtin_presets.clone();
                        for preset in &builtins {
                            let selected = self.config.active_preset_name == preset.name;
                            let display = preset_display_name(lang, &preset.name, true);
                            if preset_button(ui, &display, selected).clicked() {
                                self.apply_preset(preset);
                            }
                            ui.add_space(3.0);
                        }

                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);

                        ui.label(
                            RichText::new(tr(lang, "ПОЛЬЗОВАТЕЛЬСКИЕ", "CUSTOM"))
                                .size(10.5)
                                .strong()
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);

                        if self.config.custom_presets.is_empty() {
                            ui.label(
                                RichText::new(tr(lang, "Пока нет сохранённых", "No saved presets yet"))
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                            );
                        } else {
                            let customs = self.config.custom_presets.clone();
                            for preset in &customs {
                                let selected = self.config.active_preset_name == preset.name;
                                if preset_button(ui, &preset.name, selected).clicked() {
                                    self.apply_preset(preset);
                                }
                                ui.add_space(3.0);
                            }
                        }

                        ui.add_space(10.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_preset_name)
                                .hint_text(tr(lang, "Имя нового пресета", "New preset name"))
                                .desired_width(f32::INFINITY),
                        );
                        ui.add_space(5.0);

                        ui.horizontal(|ui| {
                            let save_btn = egui::Button::new(
                                RichText::new(tr(lang, "Сохранить", "Save"))
                                    .size(12.0)
                                    .color(Color32::WHITE),
                            )
                            .fill(ACCENT)
                            .corner_radius(CornerRadius::same(5))
                            .min_size(Vec2::new(92.0, 26.0));
                            if ui.add(save_btn).clicked() {
                                self.save_custom_preset();
                            }

                            let can_delete = self.is_active_preset_custom();
                            let del_btn = egui::Button::new(
                                RichText::new(tr(lang, "Удалить", "Delete"))
                                    .size(12.0)
                                    .color(if can_delete {
                                        COLOR_DANGER
                                    } else {
                                        TEXT_MUTED
                                    }),
                            )
                            .fill(BG_CARD)
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(5))
                            .min_size(Vec2::new(82.0, 26.0));
                            if ui.add_enabled(can_delete, del_btn).clicked() {
                                self.delete_active_custom_preset();
                            }
                        });
                    });
            });
    }

    fn render_devices_and_meters(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        card_frame(ui, |ui| {
            ui.label(
                RichText::new(tr(lang, "УСТРОЙСТВА И УРОВНИ", "DEVICES & LEVELS"))
                    .size(11.0)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(lang, "Микрофон:", "Microphone:"))
                        .size(12.5)
                        .color(TEXT_MUTED),
                );
                let current_label =
                    device_label(lang, &self.input_devices, &self.config.selected_input);
                let mut changed_input = false;
                egui::ComboBox::from_id_salt("input_device_combo")
                    .width(260.0)
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        for device in &self.input_devices {
                            let is_sel =
                                self.config.selected_input.as_deref() == Some(&device.name);
                            if ui.selectable_label(is_sel, &device.label).clicked() {
                                self.config.selected_input = Some(device.name.clone());
                                changed_input = true;
                            }
                        }
                    });
                if changed_input {
                    self.config_dirty = true;
                    self.restart_audio_engine();
                }

                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(tr(lang, "Обновить", "Refresh")).size(12.0),
                        )
                        .fill(BG_PANEL)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(5)),
                    )
                    .clicked()
                {
                    self.refresh_devices();
                }
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(lang, "Монитор: ", "Monitor:   "))
                        .size(12.5)
                        .color(TEXT_MUTED),
                );
                let current_label = device_label(
                    lang,
                    &self.output_devices,
                    &self.config.selected_monitor_output,
                );
                let mut changed_output = false;
                egui::ComboBox::from_id_salt("output_device_combo")
                    .width(260.0)
                    .selected_text(current_label)
                    .show_ui(ui, |ui| {
                        for device in &self.output_devices {
                            let is_sel = self.config.selected_monitor_output.as_deref()
                                == Some(&device.name);
                            if ui.selectable_label(is_sel, &device.label).clicked() {
                                self.config.selected_monitor_output = Some(device.name.clone());
                                changed_output = true;
                            }
                        }
                    });
                if changed_output {
                    self.config_dirty = true;
                    self.restart_audio_engine();
                }

                let mut monitor = self.config.monitor_enabled;
                if ui
                    .checkbox(&mut monitor, tr(lang, "Слышать себя", "Hear myself"))
                    .changed()
                {
                    self.config.monitor_enabled = monitor;
                    self.params
                        .monitor_enabled
                        .store(monitor, Ordering::Relaxed);
                    self.config_dirty = true;
                }
            });

            ui.add_space(8.0);

            let input_peak = self.params.get_input_peak();
            let output_peak = self.params.get_output_peak();
            let gate_open = self.params.gate_open.load(Ordering::Relaxed);

            let gate_text = if self.settings.gate_enabled {
                if gate_open {
                    tr(lang, "Шумодав: открыт", "Gate: open")
                } else {
                    tr(lang, "Шумодав: закрыт", "Gate: closed")
                }
            } else {
                tr(lang, "Шумодав: выкл", "Gate: off")
            };
            let gate_color = if !self.settings.gate_enabled {
                TEXT_MUTED
            } else if gate_open {
                COLOR_OK
            } else {
                TEXT_MUTED
            };

            draw_level_meter(
                ui,
                tr(lang, "Вход", "Input"),
                input_peak,
                Some((gate_text, gate_color)),
            );
            ui.add_space(4.0);
            draw_level_meter(ui, tr(lang, "Выход", "Output"), output_peak, None);
        });
    }

    fn render_file_processor_card(&mut self, ui: &mut egui::Ui) {
        let lang = self.lang();
        card_frame(ui, |ui| {
            ui.label(
                RichText::new(tr(lang, "ОБРАБОТКА АУДИОФАЙЛА", "AUDIO FILE PROCESSING"))
                    .size(11.0)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(56.0, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(tr(lang, "Вход:", "Input:"))
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                    },
                );
                let text_width = (ui.available_width() - 110.0).max(160.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.file_input_path)
                        .hint_text(tr(lang, "/путь/к/файлу.mp3", "/path/to/audio.mp3"))
                        .desired_width(text_width),
                );
                let pick_btn =
                    egui::Button::new(RichText::new(tr(lang, "Выбрать...", "Browse...")).size(12.0))
                        .fill(BG_PANEL)
                        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                        .corner_radius(CornerRadius::same(5));
                if ui.add_enabled(!self.file_processing, pick_btn).clicked() {
                    self.start_pick_input_file();
                }
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(56.0, 22.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(tr(lang, "Выход:", "Output:"))
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                    },
                );
                let text_width = (ui.available_width() - 126.0).max(160.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.file_output_path)
                        .hint_text(tr(
                            lang,
                            "Автоматически рядом со входным",
                            "Auto-generated next to input",
                        ))
                        .desired_width(text_width),
                );
                let save_btn = egui::Button::new(
                    RichText::new(tr(lang, "Сохранить как...", "Save as...")).size(12.0),
                )
                .fill(BG_PANEL)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(5));
                if ui.add_enabled(!self.file_processing, save_btn).clicked() {
                    self.start_pick_output_file();
                }
            });

            ui.add_space(8.0);

            ui.horizontal(|ui| {
                let run_label = if self.file_processing {
                    tr(lang, "Обработка...", "Processing...")
                } else {
                    tr(
                        lang,
                        "Обработать текущим фильтром",
                        "Process with current filter",
                    )
                };
                let run_btn = egui::Button::new(
                    RichText::new(run_label)
                        .size(12.5)
                        .color(Color32::WHITE),
                )
                .fill(if self.file_processing {
                    ACCENT.linear_multiply(0.5)
                } else {
                    ACCENT
                })
                .corner_radius(CornerRadius::same(6))
                .min_size(Vec2::new(210.0, 27.0));

                if ui.add_enabled(!self.file_processing, run_btn).clicked() {
                    self.start_file_processing();
                }

                if let Some(out_path) = self.file_last_output.clone() {
                    let preview_btn = egui::Button::new(
                        RichText::new(tr(lang, "Прослушать", "Preview")).size(12.0),
                    )
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(5));
                    if ui.add(preview_btn).clicked() {
                        if let Err(err) = preview_audio_file(&out_path) {
                            self.file_error = Some(err);
                        }
                    }

                    let folder_btn = egui::Button::new(
                        RichText::new(tr(lang, "Открыть папку", "Open folder")).size(12.0),
                    )
                    .fill(BG_PANEL)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(5));
                    if ui.add(folder_btn).clicked() {
                        if let Err(err) = open_containing_folder(&out_path) {
                            self.file_error = Some(err);
                        }
                    }
                }
            });

            ui.add_space(4.0);
            if let Some(err) = &self.file_error {
                ui.label(RichText::new(err).size(11.5).color(COLOR_DANGER));
            } else {
                let status_color = if self.file_processing {
                    ACCENT
                } else if self.file_last_output.is_some() {
                    COLOR_OK
                } else {
                    TEXT_MUTED
                };
                ui.label(RichText::new(&self.file_status).size(11.5).color(status_color));
            }
        });
    }

    fn render_effects_grid(&mut self, ui: &mut egui::Ui) -> bool {
        let lang = self.lang();
        let db_sfx = tr(lang, " дБ", " dB");
        let hz_sfx = tr(lang, " Гц", " Hz");
        let ms_sfx = tr(lang, " мс", " ms");
        let st_sfx = tr(lang, " ст", " st");

        let mut changed = false;
        let spacing = 10.0_f32;
        let col_width = ((ui.available_width() - spacing) * 0.5).max(280.0);

        ui.columns(2, |columns| {
            // Левая колонка
            let left = &mut columns[0];
            left.set_min_width(col_width - 2.0);
            left.spacing_mut().item_spacing.y = spacing;

            card_frame(left, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(tr(lang, "Уровни и шумодав", "Levels & Noise Gate"))
                        .strong()
                        .size(13.0),
                );
                ui.add_space(4.0);
                changed |= labeled_slider(
                    ui,
                    tr(lang, "Вход (дБ)", "Input (dB)"),
                    &mut self.settings.input_gain_db,
                    -12.0..=18.0,
                    db_sfx,
                );
                changed |= labeled_slider(
                    ui,
                    tr(lang, "Выход (дБ)", "Output (dB)"),
                    &mut self.settings.output_gain_db,
                    -12.0..=12.0,
                    db_sfx,
                );
                changed |= ui
                    .checkbox(
                        &mut self.settings.gate_enabled,
                        tr(lang, "Включить шумодав", "Enable noise gate"),
                    )
                    .changed();
                ui.add_enabled_ui(self.settings.gate_enabled, |ui| {
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Порог (дБ)", "Threshold (dB)"),
                        &mut self.settings.gate_threshold_db,
                        -70.0..=-10.0,
                        db_sfx,
                    );
                });
            });

            card_frame(left, |ui| {
                ui.set_width(ui.available_width());
                changed |= ui
                    .checkbox(
                        &mut self.settings.robot_enabled,
                        RichText::new(tr(lang, "Робот (кольцевой)", "Robot (ring mod)"))
                            .strong()
                            .size(13.0),
                    )
                    .changed();
                ui.add_space(4.0);
                ui.add_enabled_ui(self.settings.robot_enabled, |ui| {
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Частота", "Frequency"),
                        &mut self.settings.robot_freq_hz,
                        30.0..=400.0,
                        hz_sfx,
                    );
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Микс", "Mix"),
                        &mut self.settings.robot_mix,
                        0.0..=1.0,
                        "",
                    );
                });
            });

            card_frame(left, |ui| {
                ui.set_width(ui.available_width());
                changed |= ui
                    .checkbox(
                        &mut self.settings.eq_enabled,
                        RichText::new(tr(lang, "Эквалайзер (3 полосы)", "Equalizer (3-band)"))
                            .strong()
                            .size(13.0),
                    )
                    .changed();
                ui.add_space(4.0);
                ui.add_enabled_ui(self.settings.eq_enabled, |ui| {
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Низкие", "Low"),
                        &mut self.settings.eq_low_db,
                        -12.0..=12.0,
                        db_sfx,
                    );
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Средние", "Mid"),
                        &mut self.settings.eq_mid_db,
                        -12.0..=12.0,
                        db_sfx,
                    );
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Высокие", "High"),
                        &mut self.settings.eq_high_db,
                        -12.0..=12.0,
                        db_sfx,
                    );
                });
            });

            card_frame(left, |ui| {
                ui.set_width(ui.available_width());
                changed |= ui
                    .checkbox(
                        &mut self.settings.echo_enabled,
                        RichText::new(tr(lang, "Эхо (дилей)", "Echo (delay)"))
                            .strong()
                            .size(13.0),
                    )
                    .changed();
                ui.add_space(4.0);
                ui.add_enabled_ui(self.settings.echo_enabled, |ui| {
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Задержка", "Delay"),
                        &mut self.settings.echo_delay_ms,
                        30.0..=900.0,
                        ms_sfx,
                    );
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Повторы", "Feedback"),
                        &mut self.settings.echo_feedback,
                        0.0..=0.82,
                        "",
                    );
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Микс", "Mix"),
                        &mut self.settings.echo_mix,
                        0.0..=1.0,
                        "",
                    );
                });
            });

            // Правая колонка
            let right = &mut columns[1];
            right.set_min_width(col_width - 2.0);
            right.spacing_mut().item_spacing.y = spacing;

            card_frame(right, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(tr(lang, "Высота тона (Pitch)", "Pitch Shift"))
                        .strong()
                        .size(13.0),
                );
                ui.add_space(4.0);
                changed |= labeled_slider(
                    ui,
                    tr(lang, "Полутона", "Semitones"),
                    &mut self.settings.pitch_semitones,
                    -12.0..=12.0,
                    st_sfx,
                );
                changed |= labeled_slider(
                    ui,
                    tr(lang, "Окно", "Window"),
                    &mut self.settings.pitch_window_ms,
                    20.0..=100.0,
                    ms_sfx,
                );
                changed |= labeled_slider(
                    ui,
                    tr(lang, "Подмешивание", "Mix"),
                    &mut self.settings.pitch_mix,
                    0.0..=1.0,
                    "",
                );
                ui.add_space(21.0);
            });

            card_frame(right, |ui| {
                ui.set_width(ui.available_width());
                changed |= ui
                    .checkbox(
                        &mut self.settings.filter_enabled,
                        RichText::new(tr(lang, "Фильтр / перегруз", "Filter / Drive"))
                            .strong()
                            .size(13.0),
                    )
                    .changed();
                ui.add_space(4.0);
                ui.add_enabled_ui(self.settings.filter_enabled, |ui| {
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Срез снизу", "Low cut"),
                        &mut self.settings.filter_low_cut_hz,
                        80.0..=1500.0,
                        hz_sfx,
                    );
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Срез сверху", "High cut"),
                        &mut self.settings.filter_high_cut_hz,
                        1200.0..=12000.0,
                        hz_sfx,
                    );
                });
                changed |= labeled_slider(
                    ui,
                    tr(lang, "Перегруз", "Drive"),
                    &mut self.settings.drive_amount,
                    0.0..=1.0,
                    "",
                );
            });

            card_frame(right, |ui| {
                ui.set_width(ui.available_width());
                changed |= ui
                    .checkbox(
                        &mut self.settings.chorus_enabled,
                        RichText::new(tr(lang, "Хорус / удвоитель", "Chorus / Doubler"))
                            .strong()
                            .size(13.0),
                    )
                    .changed();
                ui.add_space(4.0);
                ui.add_enabled_ui(self.settings.chorus_enabled, |ui| {
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Скорость", "Rate"),
                        &mut self.settings.chorus_rate_hz,
                        0.1..=6.0,
                        hz_sfx,
                    );
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Глубина", "Depth"),
                        &mut self.settings.chorus_depth_ms,
                        1.0..=18.0,
                        ms_sfx,
                    );
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Микс", "Mix"),
                        &mut self.settings.chorus_mix,
                        0.0..=1.0,
                        "",
                    );
                });
            });

            card_frame(right, |ui| {
                ui.set_width(ui.available_width());
                changed |= ui
                    .checkbox(
                        &mut self.settings.reverb_enabled,
                        RichText::new(tr(lang, "Реверберация", "Reverb"))
                            .strong()
                            .size(13.0),
                    )
                    .changed();
                ui.add_space(4.0);
                ui.add_enabled_ui(self.settings.reverb_enabled, |ui| {
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Размер зала", "Room size"),
                        &mut self.settings.reverb_room_size,
                        0.0..=1.0,
                        "",
                    );
                    changed |= labeled_slider(
                        ui,
                        tr(lang, "Микс", "Mix"),
                        &mut self.settings.reverb_mix,
                        0.0..=1.0,
                        "",
                    );
                });
                ui.add_space(21.0);
            });
        });

        changed
    }
}

impl eframe::App for VoiceChangerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(engine) = &self.audio_engine {
            if let Some(err) = engine.take_error() {
                self.last_error = Some(err);
            }
        }
        self.poll_file_jobs();
        while let Ok(action) = self.tray_rx.try_recv() {
            match action {
                TrayAction::Show => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::ToggleBypass => {
                    let prev = self.params.bypass.load(Ordering::Relaxed);
                    self.params.bypass.store(!prev, Ordering::Relaxed);
                }
                TrayAction::ToggleMute => {
                    let prev = self.params.mute.load(Ordering::Relaxed);
                    self.params.mute.store(!prev, Ordering::Relaxed);
                }
                TrayAction::Quit => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        self.render_top_bar(ctx);
        self.render_bottom_bar(ctx);
        self.render_presets_panel(ctx);

        let lang = self.lang();
        let mut settings_changed = false;
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG_MAIN)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("main_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        self.render_devices_and_meters(ui);
                        ui.add_space(10.0);
                        self.render_file_processor_card(ui);
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(tr(lang, "ЭФФЕКТЫ", "EFFECTS"))
                                .size(11.0)
                                .strong()
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);
                        settings_changed = self.render_effects_grid(ui);
                    });
            });

        if settings_changed {
            self.params.apply_settings(&self.settings);
            self.config_dirty = true;
        }

        if let Some(path) = self.screenshot_path.clone() {
            self.frame_count = self.frame_count.saturating_add(1);
            if self.frame_count == 6 && !self.screenshot_requested {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            let captured = ctx.input(|input| {
                input.events.iter().find_map(|event| match event {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(image) = captured {
                if save_color_image_as_ppm(&path, &image).is_ok() {
                    self.screenshot_path = None;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        ctx.request_repaint_after(Duration::from_millis(33));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.config_dirty {
            self.save_config_now();
        }
        if let Some(mut engine) = self.audio_engine.take() {
            engine.stop();
        }
        self.virtual_mic.teardown();
    }
}

fn apply_visual_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_MAIN;
    visuals.panel_fill = BG_PANEL;
    visuals.extreme_bg_color = Color32::from_rgb(18, 20, 25);
    visuals.slider_trailing_fill = true;
    visuals.selection.bg_fill = ACCENT.linear_multiply(0.55);
    visuals.selection.stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(22, 25, 31);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(46, 51, 61);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(46, 51, 61);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    ctx.set_visuals(visuals);
}

fn language_chip(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let button = egui::Button::new(
        RichText::new(label)
            .size(11.5)
            .strong()
            .color(if selected { Color32::WHITE } else { TEXT_MUTED }),
    )
    .fill(if selected { ACCENT } else { BG_CARD })
    .stroke(Stroke::new(
        1.0_f32,
        if selected { ACCENT } else { BORDER_SUBTLE },
    ))
    .corner_radius(CornerRadius::same(5))
    .min_size(Vec2::new(34.0, 24.0));
    ui.add(button)
}

fn card_frame<R>(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui) -> R) {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(add_contents);
        });
}

fn preset_button(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let fill = if selected {
        ACCENT.linear_multiply(0.24)
    } else {
        Color32::TRANSPARENT
    };
    let stroke = if selected {
        Stroke::new(1.0_f32, ACCENT)
    } else {
        Stroke::new(1.0_f32, Color32::TRANSPARENT)
    };
    let text_color = if selected { TEXT_PRIMARY } else { TEXT_MUTED };

    let button = egui::Button::new(RichText::new(label).size(13.0).color(text_color))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(6))
        .min_size(Vec2::new(ui.available_width(), 28.0));

    ui.add(button)
}

fn labeled_slider(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(98.0, 20.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(TEXT_MUTED));
            },
        );
        let slider_width = (ui.available_width() - 68.0).clamp(90.0, 210.0);
        ui.spacing_mut().slider_width = slider_width;
        let slider = egui::Slider::new(value, range)
            .suffix(suffix)
            .max_decimals(1);
        changed = ui.add(slider).changed();
    });
    changed
}

fn draw_level_meter(
    ui: &mut egui::Ui,
    label: &str,
    peak_linear: f32,
    extra: Option<(&str, Color32)>,
) {
    let db = if peak_linear > 0.0001 {
        (20.0 * peak_linear.log10()).clamp(-60.0, 0.0)
    } else {
        -60.0
    };
    let normalized = ((db + 60.0) / 60.0).clamp(0.0, 1.0);

    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            Vec2::new(48.0, 16.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(label).size(12.0).color(TEXT_MUTED));
            },
        );

        let bar_width = (ui.available_width() - 185.0).clamp(120.0, 420.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(bar_width, 10.0), egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(4), BG_PANEL);
        painter.rect_stroke(
            rect,
            CornerRadius::same(4),
            Stroke::new(1.0_f32, BORDER_SUBTLE),
            StrokeKind::Inside,
        );

        if normalized > 0.01 {
            let mut fill_rect = rect;
            fill_rect.max.x = rect.min.x + rect.width() * normalized;
            let bar_color = if db > -4.0 {
                COLOR_DANGER
            } else if db > -14.0 {
                COLOR_WARN
            } else {
                COLOR_OK
            };
            painter.rect_filled(fill_rect, CornerRadius::same(4), bar_color);
        }

        ui.label(
            RichText::new(if db <= -59.5 {
                "-∞ dB".to_string()
            } else {
                format!("{db:.0} dB")
            })
            .size(11.5)
            .color(TEXT_MUTED),
        );

        if let Some((text, color)) = extra {
            ui.add_space(6.0);
            ui.label(RichText::new(text).size(11.5).color(color));
        }
    });
}

fn device_label(lang: Language, devices: &[AudioDevice], selected: &Option<String>) -> String {
    if let Some(name) = selected {
        if let Some(dev) = devices.iter().find(|d| &d.name == name) {
            return dev.label.clone();
        }
        return name.clone();
    }
    tr(lang, "Не выбрано", "Not selected").to_string()
}

fn save_color_image_as_ppm(path: &str, image: &egui::ColorImage) -> std::io::Result<()> {
    use std::io::Write;
    let [width, height] = image.size;
    let header = format!("P6\n{width} {height}\n255\n");
    let mut bytes = Vec::with_capacity(header.len() + width * height * 3);
    bytes.extend_from_slice(header.as_bytes());
    for pixel in &image.pixels {
        bytes.push(pixel.r());
        bytes.push(pixel.g());
        bytes.push(pixel.b());
    }
    let mut file = std::fs::File::create(path)?;
    file.write_all(&bytes)
}
