use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// Полный набор параметров обработки голоса.
/// Используется для пресетов, сохранения конфига и передачи в аудиопоток.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoiceSettings {
    /// Входное усиление в децибелах (-12.0 .. +18.0).
    pub input_gain_db: f32,
    /// Выходное усиление в децибелах (-12.0 .. +12.0).
    pub output_gain_db: f32,

    /// Включён ли шумодав (noise gate).
    pub gate_enabled: bool,
    /// Порог срабатывания шумодава в децибелах (-70.0 .. -10.0).
    pub gate_threshold_db: f32,

    /// Сдвиг высоты тона в полутонах (-12.0 .. +12.0).
    pub pitch_semitones: f32,
    /// Размер окна гранулярного питч-шифтера в миллисекундах (20.0 .. 100.0).
    pub pitch_window_ms: f32,
    /// Подмешивание обработанного тона к оригиналу (0.0 .. 1.0).
    pub pitch_mix: f32,

    /// Трёхполосный эквалайзер (усиление в дБ, -12.0 .. +12.0).
    pub eq_enabled: bool,
    pub eq_low_db: f32,
    pub eq_mid_db: f32,
    pub eq_high_db: f32,

    /// Эффект робота (кольцевой модулятор).
    pub robot_enabled: bool,
    /// Несущая частота модулятора в Гц (30.0 .. 400.0).
    pub robot_freq_hz: f32,
    /// Доля эффекта робота (0.0 .. 1.0).
    pub robot_mix: f32,

    /// Полосовой фильтр (радио / телефон / мегафон).
    pub filter_enabled: bool,
    /// Нижняя частота среза в Гц (80.0 .. 1500.0).
    pub filter_low_cut_hz: f32,
    /// Верхняя частота среза в Гц (1200.0 .. 12000.0).
    pub filter_high_cut_hz: f32,
    /// Мягкий перегруз (драйв) для эффекта мегафона/рации (0.0 .. 1.0).
    pub drive_amount: f32,

    /// Хорус / удвоитель голоса.
    pub chorus_enabled: bool,
    pub chorus_rate_hz: f32,
    pub chorus_depth_ms: f32,
    pub chorus_mix: f32,

    /// Эхо (дилей с обратной связью).
    pub echo_enabled: bool,
    pub echo_delay_ms: f32,
    pub echo_feedback: f32,
    pub echo_mix: f32,

    /// Реверберация (помещение / пещера).
    pub reverb_enabled: bool,
    pub reverb_room_size: f32,
    pub reverb_mix: f32,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            input_gain_db: 0.0,
            output_gain_db: 0.0,
            gate_enabled: true,
            gate_threshold_db: -48.0,
            pitch_semitones: 0.0,
            pitch_window_ms: 48.0,
            pitch_mix: 1.0,
            eq_enabled: false,
            eq_low_db: 0.0,
            eq_mid_db: 0.0,
            eq_high_db: 0.0,
            robot_enabled: false,
            robot_freq_hz: 110.0,
            robot_mix: 0.8,
            filter_enabled: false,
            filter_low_cut_hz: 300.0,
            filter_high_cut_hz: 3400.0,
            drive_amount: 0.0,
            chorus_enabled: false,
            chorus_rate_hz: 1.2,
            chorus_depth_ms: 6.0,
            chorus_mix: 0.45,
            echo_enabled: false,
            echo_delay_ms: 260.0,
            echo_feedback: 0.4,
            echo_mix: 0.35,
            reverb_enabled: false,
            reverb_room_size: 0.65,
            reverb_mix: 0.25,
        }
    }
}

/// Атомарное хранилище параметров для lock-free обмена между UI и аудиопотоком.
/// Float хранится как битовое представление `u32` (f32::to_bits / f32::from_bits).
pub struct SharedParams {
    pub bypass: AtomicBool,
    pub mute: AtomicBool,
    pub monitor_enabled: AtomicBool,

    pub input_gain_db: AtomicU32,
    pub output_gain_db: AtomicU32,

    pub gate_enabled: AtomicBool,
    pub gate_threshold_db: AtomicU32,

    pub pitch_semitones: AtomicU32,
    pub pitch_window_ms: AtomicU32,
    pub pitch_mix: AtomicU32,

    pub eq_enabled: AtomicBool,
    pub eq_low_db: AtomicU32,
    pub eq_mid_db: AtomicU32,
    pub eq_high_db: AtomicU32,

    pub robot_enabled: AtomicBool,
    pub robot_freq_hz: AtomicU32,
    pub robot_mix: AtomicU32,

    pub filter_enabled: AtomicBool,
    pub filter_low_cut_hz: AtomicU32,
    pub filter_high_cut_hz: AtomicU32,
    pub drive_amount: AtomicU32,

    pub chorus_enabled: AtomicBool,
    pub chorus_rate_hz: AtomicU32,
    pub chorus_depth_ms: AtomicU32,
    pub chorus_mix: AtomicU32,

    pub echo_enabled: AtomicBool,
    pub echo_delay_ms: AtomicU32,
    pub echo_feedback: AtomicU32,
    pub echo_mix: AtomicU32,

    pub reverb_enabled: AtomicBool,
    pub reverb_room_size: AtomicU32,
    pub reverb_mix: AtomicU32,

    // Телеметрия от аудиопотока к интерфейсу
    pub input_peak: AtomicU32,
    pub output_peak: AtomicU32,
    pub gate_open: AtomicBool,
    pub processed_frames: AtomicU64,
}

impl SharedParams {
    pub fn from_settings(settings: &VoiceSettings) -> Self {
        let params = Self {
            bypass: AtomicBool::new(false),
            mute: AtomicBool::new(false),
            monitor_enabled: AtomicBool::new(false),

            input_gain_db: AtomicU32::new(settings.input_gain_db.to_bits()),
            output_gain_db: AtomicU32::new(settings.output_gain_db.to_bits()),

            gate_enabled: AtomicBool::new(settings.gate_enabled),
            gate_threshold_db: AtomicU32::new(settings.gate_threshold_db.to_bits()),

            pitch_semitones: AtomicU32::new(settings.pitch_semitones.to_bits()),
            pitch_window_ms: AtomicU32::new(settings.pitch_window_ms.to_bits()),
            pitch_mix: AtomicU32::new(settings.pitch_mix.to_bits()),

            eq_enabled: AtomicBool::new(settings.eq_enabled),
            eq_low_db: AtomicU32::new(settings.eq_low_db.to_bits()),
            eq_mid_db: AtomicU32::new(settings.eq_mid_db.to_bits()),
            eq_high_db: AtomicU32::new(settings.eq_high_db.to_bits()),

            robot_enabled: AtomicBool::new(settings.robot_enabled),
            robot_freq_hz: AtomicU32::new(settings.robot_freq_hz.to_bits()),
            robot_mix: AtomicU32::new(settings.robot_mix.to_bits()),

            filter_enabled: AtomicBool::new(settings.filter_enabled),
            filter_low_cut_hz: AtomicU32::new(settings.filter_low_cut_hz.to_bits()),
            filter_high_cut_hz: AtomicU32::new(settings.filter_high_cut_hz.to_bits()),
            drive_amount: AtomicU32::new(settings.drive_amount.to_bits()),

            chorus_enabled: AtomicBool::new(settings.chorus_enabled),
            chorus_rate_hz: AtomicU32::new(settings.chorus_rate_hz.to_bits()),
            chorus_depth_ms: AtomicU32::new(settings.chorus_depth_ms.to_bits()),
            chorus_mix: AtomicU32::new(settings.chorus_mix.to_bits()),

            echo_enabled: AtomicBool::new(settings.echo_enabled),
            echo_delay_ms: AtomicU32::new(settings.echo_delay_ms.to_bits()),
            echo_feedback: AtomicU32::new(settings.echo_feedback.to_bits()),
            echo_mix: AtomicU32::new(settings.echo_mix.to_bits()),

            reverb_enabled: AtomicBool::new(settings.reverb_enabled),
            reverb_room_size: AtomicU32::new(settings.reverb_room_size.to_bits()),
            reverb_mix: AtomicU32::new(settings.reverb_mix.to_bits()),

            input_peak: AtomicU32::new(0.0f32.to_bits()),
            output_peak: AtomicU32::new(0.0f32.to_bits()),
            gate_open: AtomicBool::new(false),
            processed_frames: AtomicU64::new(0),
        };
        params
    }

    pub fn apply_settings(&self, settings: &VoiceSettings) {
        self.input_gain_db
            .store(settings.input_gain_db.to_bits(), Ordering::Relaxed);
        self.output_gain_db
            .store(settings.output_gain_db.to_bits(), Ordering::Relaxed);

        self.gate_enabled
            .store(settings.gate_enabled, Ordering::Relaxed);
        self.gate_threshold_db
            .store(settings.gate_threshold_db.to_bits(), Ordering::Relaxed);

        self.pitch_semitones
            .store(settings.pitch_semitones.to_bits(), Ordering::Relaxed);
        self.pitch_window_ms
            .store(settings.pitch_window_ms.to_bits(), Ordering::Relaxed);
        self.pitch_mix
            .store(settings.pitch_mix.to_bits(), Ordering::Relaxed);

        self.eq_enabled
            .store(settings.eq_enabled, Ordering::Relaxed);
        self.eq_low_db
            .store(settings.eq_low_db.to_bits(), Ordering::Relaxed);
        self.eq_mid_db
            .store(settings.eq_mid_db.to_bits(), Ordering::Relaxed);
        self.eq_high_db
            .store(settings.eq_high_db.to_bits(), Ordering::Relaxed);

        self.robot_enabled
            .store(settings.robot_enabled, Ordering::Relaxed);
        self.robot_freq_hz
            .store(settings.robot_freq_hz.to_bits(), Ordering::Relaxed);
        self.robot_mix
            .store(settings.robot_mix.to_bits(), Ordering::Relaxed);

        self.filter_enabled
            .store(settings.filter_enabled, Ordering::Relaxed);
        self.filter_low_cut_hz
            .store(settings.filter_low_cut_hz.to_bits(), Ordering::Relaxed);
        self.filter_high_cut_hz
            .store(settings.filter_high_cut_hz.to_bits(), Ordering::Relaxed);
        self.drive_amount
            .store(settings.drive_amount.to_bits(), Ordering::Relaxed);

        self.chorus_enabled
            .store(settings.chorus_enabled, Ordering::Relaxed);
        self.chorus_rate_hz
            .store(settings.chorus_rate_hz.to_bits(), Ordering::Relaxed);
        self.chorus_depth_ms
            .store(settings.chorus_depth_ms.to_bits(), Ordering::Relaxed);
        self.chorus_mix
            .store(settings.chorus_mix.to_bits(), Ordering::Relaxed);

        self.echo_enabled
            .store(settings.echo_enabled, Ordering::Relaxed);
        self.echo_delay_ms
            .store(settings.echo_delay_ms.to_bits(), Ordering::Relaxed);
        self.echo_feedback
            .store(settings.echo_feedback.to_bits(), Ordering::Relaxed);
        self.echo_mix
            .store(settings.echo_mix.to_bits(), Ordering::Relaxed);

        self.reverb_enabled
            .store(settings.reverb_enabled, Ordering::Relaxed);
        self.reverb_room_size
            .store(settings.reverb_room_size.to_bits(), Ordering::Relaxed);
        self.reverb_mix
            .store(settings.reverb_mix.to_bits(), Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> VoiceSettings {
        VoiceSettings {
            input_gain_db: load_f32(&self.input_gain_db),
            output_gain_db: load_f32(&self.output_gain_db),
            gate_enabled: self.gate_enabled.load(Ordering::Relaxed),
            gate_threshold_db: load_f32(&self.gate_threshold_db),
            pitch_semitones: load_f32(&self.pitch_semitones),
            pitch_window_ms: load_f32(&self.pitch_window_ms),
            pitch_mix: load_f32(&self.pitch_mix),
            eq_enabled: self.eq_enabled.load(Ordering::Relaxed),
            eq_low_db: load_f32(&self.eq_low_db),
            eq_mid_db: load_f32(&self.eq_mid_db),
            eq_high_db: load_f32(&self.eq_high_db),
            robot_enabled: self.robot_enabled.load(Ordering::Relaxed),
            robot_freq_hz: load_f32(&self.robot_freq_hz),
            robot_mix: load_f32(&self.robot_mix),
            filter_enabled: self.filter_enabled.load(Ordering::Relaxed),
            filter_low_cut_hz: load_f32(&self.filter_low_cut_hz),
            filter_high_cut_hz: load_f32(&self.filter_high_cut_hz),
            drive_amount: load_f32(&self.drive_amount),
            chorus_enabled: self.chorus_enabled.load(Ordering::Relaxed),
            chorus_rate_hz: load_f32(&self.chorus_rate_hz),
            chorus_depth_ms: load_f32(&self.chorus_depth_ms),
            chorus_mix: load_f32(&self.chorus_mix),
            echo_enabled: self.echo_enabled.load(Ordering::Relaxed),
            echo_delay_ms: load_f32(&self.echo_delay_ms),
            echo_feedback: load_f32(&self.echo_feedback),
            echo_mix: load_f32(&self.echo_mix),
            reverb_enabled: self.reverb_enabled.load(Ordering::Relaxed),
            reverb_room_size: load_f32(&self.reverb_room_size),
            reverb_mix: load_f32(&self.reverb_mix),
        }
    }

    pub fn set_meters(&self, input_peak: f32, output_peak: f32, gate_open: bool) {
        self.input_peak
            .store(input_peak.to_bits(), Ordering::Relaxed);
        self.output_peak
            .store(output_peak.to_bits(), Ordering::Relaxed);
        self.gate_open.store(gate_open, Ordering::Relaxed);
    }

    pub fn get_input_peak(&self) -> f32 {
        load_f32(&self.input_peak)
    }

    pub fn get_output_peak(&self) -> f32 {
        load_f32(&self.output_peak)
    }
}

pub fn load_f32(atom: &AtomicU32) -> f32 {
    f32::from_bits(atom.load(Ordering::Relaxed))
}
