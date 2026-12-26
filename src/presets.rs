use crate::i18n::Language;
use crate::params::VoiceSettings;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoicePreset {
    pub name: String,
    pub builtin: bool,
    pub settings: VoiceSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppConfig {
    pub selected_input: Option<String>,
    pub selected_monitor_output: Option<String>,
    pub monitor_enabled: bool,
    pub language: Language,
    pub active_preset_name: String,
    pub custom_presets: Vec<VoicePreset>,
    pub last_settings: VoiceSettings,
}

impl AppConfig {
    pub fn config_path() -> Option<PathBuf> {
        let base_dir = dirs::config_dir()?;
        let app_dir = base_dir.join("mogdops-voice-changer");
        let path = app_dir.join("config.json");
        Some(path)
    }

    pub fn load() -> Self {
        let Some(path) = Self::config_path() else {
            return Self {
                active_preset_name: "Чистый".to_string(),
                ..Self::default()
            };
        };

        let Ok(content) = fs::read_to_string(&path) else {
            return Self {
                active_preset_name: "Чистый".to_string(),
                ..Self::default()
            };
        };

        let parsed = serde_json::from_str::<AppConfig>(&content);
        match parsed {
            Ok(mut config) => {
                if config.active_preset_name.is_empty() {
                    config.active_preset_name = "Чистый".to_string();
                }
                config
            }
            Err(_) => Self {
                active_preset_name: "Чистый".to_string(),
                ..Self::default()
            },
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path()
            .ok_or_else(|| "Не удалось определить папку конфигурации.".to_string())?;

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Ошибка создания папки конфига: {err}"))?;
        }

        let json = serde_json::to_string_pretty(self)
            .map_err(|err| format!("Ошибка сериализации конфига: {err}"))?;

        fs::write(&path, json).map_err(|err| format!("Ошибка записи конфига: {err}"))?;
        Ok(())
    }
}

pub fn builtin_presets() -> Vec<VoicePreset> {
    vec![
        VoicePreset {
            name: "Чистый".to_string(),
            builtin: true,
            settings: VoiceSettings::default(),
        },
        VoicePreset {
            name: "Низкий / Бас".to_string(),
            builtin: true,
            settings: VoiceSettings {
                pitch_semitones: -4.5,
                pitch_window_ms: 56.0,
                pitch_mix: 1.0,
                eq_enabled: true,
                eq_low_db: 4.5,
                eq_mid_db: -1.0,
                eq_high_db: -2.0,
                ..VoiceSettings::default()
            },
        },
        VoicePreset {
            name: "Демон".to_string(),
            builtin: true,
            settings: VoiceSettings {
                pitch_semitones: -7.5,
                pitch_window_ms: 62.0,
                pitch_mix: 1.0,
                eq_enabled: true,
                eq_low_db: 6.0,
                eq_mid_db: 1.0,
                eq_high_db: -4.0,
                chorus_enabled: true,
                chorus_rate_hz: 0.9,
                chorus_depth_ms: 8.5,
                chorus_mix: 0.45,
                reverb_enabled: true,
                reverb_room_size: 0.72,
                reverb_mix: 0.28,
                drive_amount: 0.18,
                ..VoiceSettings::default()
            },
        },
        VoicePreset {
            name: "Бурундук".to_string(),
            builtin: true,
            settings: VoiceSettings {
                pitch_semitones: 7.0,
                pitch_window_ms: 36.0,
                pitch_mix: 1.0,
                eq_enabled: true,
                eq_low_db: -3.0,
                eq_mid_db: 1.5,
                eq_high_db: 3.5,
                output_gain_db: 2.5,
                ..VoiceSettings::default()
            },
        },
        VoicePreset {
            name: "Робот".to_string(),
            builtin: true,
            settings: VoiceSettings {
                pitch_semitones: -1.0,
                pitch_window_ms: 42.0,
                pitch_mix: 1.0,
                robot_enabled: true,
                robot_freq_hz: 95.0,
                robot_mix: 0.85,
                filter_enabled: true,
                filter_low_cut_hz: 220.0,
                filter_high_cut_hz: 4500.0,
                drive_amount: 0.12,
                output_gain_db: 5.5,
                ..VoiceSettings::default()
            },
        },
        VoicePreset {
            name: "Рация".to_string(),
            builtin: true,
            settings: VoiceSettings {
                filter_enabled: true,
                filter_low_cut_hz: 520.0,
                filter_high_cut_hz: 2700.0,
                drive_amount: 0.45,
                eq_enabled: true,
                eq_low_db: -6.0,
                eq_mid_db: 5.0,
                eq_high_db: -5.0,
                output_gain_db: 1.5,
                ..VoiceSettings::default()
            },
        },
        VoicePreset {
            name: "Мегафон".to_string(),
            builtin: true,
            settings: VoiceSettings {
                filter_enabled: true,
                filter_low_cut_hz: 600.0,
                filter_high_cut_hz: 3200.0,
                drive_amount: 0.7,
                eq_enabled: true,
                eq_low_db: -8.0,
                eq_mid_db: 6.5,
                eq_high_db: -2.0,
                echo_enabled: true,
                echo_delay_ms: 140.0,
                echo_feedback: 0.25,
                echo_mix: 0.18,
                output_gain_db: -1.0,
                ..VoiceSettings::default()
            },
        },
        VoicePreset {
            name: "Телефон".to_string(),
            builtin: true,
            settings: VoiceSettings {
                filter_enabled: true,
                filter_low_cut_hz: 400.0,
                filter_high_cut_hz: 3000.0,
                drive_amount: 0.1,
                output_gain_db: 5.0,
                ..VoiceSettings::default()
            },
        },
        VoicePreset {
            name: "Пещера".to_string(),
            builtin: true,
            settings: VoiceSettings {
                echo_enabled: true,
                echo_delay_ms: 340.0,
                echo_feedback: 0.52,
                echo_mix: 0.42,
                reverb_enabled: true,
                reverb_room_size: 0.88,
                reverb_mix: 0.48,
                output_gain_db: 3.0,
                ..VoiceSettings::default()
            },
        },
        VoicePreset {
            name: "Киборг".to_string(),
            builtin: true,
            settings: VoiceSettings {
                pitch_semitones: -2.5,
                pitch_window_ms: 48.0,
                pitch_mix: 1.0,
                robot_enabled: true,
                robot_freq_hz: 58.0,
                robot_mix: 0.42,
                chorus_enabled: true,
                chorus_rate_hz: 1.6,
                chorus_depth_ms: 6.5,
                chorus_mix: 0.5,
                filter_enabled: true,
                filter_low_cut_hz: 180.0,
                filter_high_cut_hz: 6000.0,
                drive_amount: 0.08,
                output_gain_db: 8.5,
                ..VoiceSettings::default()
            },
        },
    ]
}
