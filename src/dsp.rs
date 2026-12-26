use crate::params::VoiceSettings;
use std::f32::consts::PI;

#[inline]
fn db_to_linear(db: f32) -> f32 {
    10.0f32.powf(db / 20.0)
}

/// Универсальный биквадратный фильтр (Direct Form I).
#[derive(Debug, Clone)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn set_highpass(&mut self, sample_rate: f32, freq_hz: f32, q: f32) {
        let clamped_freq = freq_hz.clamp(20.0, sample_rate * 0.45);
        let omega = 2.0 * PI * clamped_freq / sample_rate;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;

        self.b0 = ((1.0 + cos_w) * 0.5) / a0;
        self.b1 = -(1.0 + cos_w) / a0;
        self.b2 = ((1.0 + cos_w) * 0.5) / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_lowpass(&mut self, sample_rate: f32, freq_hz: f32, q: f32) {
        let clamped_freq = freq_hz.clamp(40.0, sample_rate * 0.45);
        let omega = 2.0 * PI * clamped_freq / sample_rate;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;

        self.b0 = ((1.0 - cos_w) * 0.5) / a0;
        self.b1 = (1.0 - cos_w) / a0;
        self.b2 = ((1.0 - cos_w) * 0.5) / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_low_shelf(&mut self, sample_rate: f32, freq_hz: f32, gain_db: f32) {
        let clamped_freq = freq_hz.clamp(40.0, sample_rate * 0.45);
        let a = 10.0f32.powf(gain_db / 40.0);
        let omega = 2.0 * PI * clamped_freq / sample_rate;
        let cos_w = omega.cos();
        let alpha = omega.sin() * 0.5 * 2.0f32.sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha)) / a0;
        self.b1 = (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w)) / a0;
        self.b2 = (a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha)) / a0;
        self.a1 = (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w)) / a0;
        self.a2 = ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) / a0;
    }

    fn set_high_shelf(&mut self, sample_rate: f32, freq_hz: f32, gain_db: f32) {
        let clamped_freq = freq_hz.clamp(100.0, sample_rate * 0.45);
        let a = 10.0f32.powf(gain_db / 40.0);
        let omega = 2.0 * PI * clamped_freq / sample_rate;
        let cos_w = omega.cos();
        let alpha = omega.sin() * 0.5 * 2.0f32.sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha)) / a0;
        self.b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w)) / a0;
        self.b2 = (a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha)) / a0;
        self.a1 = (2.0 * ((a - 1.0) - (a + 1.0) * cos_w)) / a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) / a0;
    }

    fn set_peaking(&mut self, sample_rate: f32, freq_hz: f32, q: f32, gain_db: f32) {
        let clamped_freq = freq_hz.clamp(60.0, sample_rate * 0.45);
        let a = 10.0f32.powf(gain_db / 40.0);
        let omega = 2.0 * PI * clamped_freq / sample_rate;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q);

        let a0 = 1.0 + alpha / a;
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * cos_w) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;

        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = if output.is_finite() { output } else { 0.0 };
        self.y1
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

/// Двухголовый гранулярный питч-шифтер с окном Ханна.
/// Работает в реальном времени с низкой задержкой и без выделения памяти в цикле.
struct PitchShifter {
    buffer: Vec<f32>,
    write_pos: usize,
    phase: f32,
    sample_rate: f32,
}

impl PitchShifter {
    fn new(sample_rate: f32) -> Self {
        let max_samples = (sample_rate * 0.25).ceil() as usize;
        let buffer_size = max_samples.max(4096);
        Self {
            buffer: vec![0.0; buffer_size],
            write_pos: 0,
            phase: 0.0,
            sample_rate,
        }
    }

    #[inline]
    fn read_linear(&self, delay_samples: f32) -> f32 {
        let len = self.buffer.len() as f32;
        let mut read_pos = self.write_pos as f32 - delay_samples;
        while read_pos < 0.0 {
            read_pos += len;
        }
        while read_pos >= len {
            read_pos -= len;
        }

        let idx0 = read_pos.floor() as usize;
        let idx1 = (idx0 + 1) % self.buffer.len();
        let frac = read_pos - idx0 as f32;

        let s0 = self.buffer[idx0];
        let s1 = self.buffer[idx1];
        s0 + (s1 - s0) * frac
    }

    #[inline]
    fn process(&mut self, input: f32, semitones: f32, window_ms: f32) -> f32 {
        self.buffer[self.write_pos] = input;

        let ratio = 2.0f32.powf(semitones / 12.0);
        let window_samples = ((window_ms.clamp(20.0, 100.0) * 0.001) * self.sample_rate)
            .clamp(256.0, (self.buffer.len() / 2) as f32);

        // Две сдвинутые по фазе головки чтения (0.0 и 0.5)
        let phase_a = self.phase;
        let mut phase_b = self.phase + 0.5;
        if phase_b >= 1.0 {
            phase_b -= 1.0;
        }

        let delay_a = 1.0 + phase_a * window_samples;
        let delay_b = 1.0 + phase_b * window_samples;

        // Окно Ханна с суммой весов 1.0 при сдвиге на 0.5 периода
        let weight_a = 0.5 - 0.5 * (2.0 * PI * phase_a).cos();
        let weight_b = 0.5 - 0.5 * (2.0 * PI * phase_b).cos();

        let sample_a = self.read_linear(delay_a);
        let sample_b = self.read_linear(delay_b);

        // Скорость движения фазы определяет изменение высоты тона
        let delta = (1.0 - ratio) / window_samples;
        self.phase += delta;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        } else if self.phase < 0.0 {
            self.phase += 1.0;
        }

        self.write_pos = (self.write_pos + 1) % self.buffer.len();
        sample_a * weight_a + sample_b * weight_b
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.phase = 0.0;
    }
}

/// Кольцевой гребенчатый фильтр (часть ревербератора Шрёдера/Freeverb).
struct CombFilter {
    buffer: Vec<f32>,
    index: usize,
    filter_store: f32,
}

impl CombFilter {
    fn new(size: usize) -> Self {
        Self {
            buffer: vec![0.0; size.max(16)],
            index: 0,
            filter_store: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let output = self.buffer[self.index];
        self.filter_store = output * (1.0 - damp) + self.filter_store * damp;
        self.buffer[self.index] = input + self.filter_store * feedback;
        self.index = (self.index + 1) % self.buffer.len();
        output
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
        self.filter_store = 0.0;
    }
}

/// Всепропускающий фильтр (allpass) для диффузии ревербератора.
struct AllpassFilter {
    buffer: Vec<f32>,
    index: usize,
}

impl AllpassFilter {
    fn new(size: usize) -> Self {
        Self {
            buffer: vec![0.0; size.max(16)],
            index: 0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let buffered = self.buffer[self.index];
        let output = -input + buffered;
        self.buffer[self.index] = input + buffered * 0.5;
        self.index = (self.index + 1) % self.buffer.len();
        output
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.index = 0;
    }
}

/// Компактный ревербератор на базе параллельных comb и последовательных allpass фильтров.
struct Reverb {
    combs: [CombFilter; 4],
    allpasses: [AllpassFilter; 2],
}

impl Reverb {
    fn new(sample_rate: f32) -> Self {
        let scale = sample_rate / 48000.0;
        let comb_sizes = [1213, 1489, 1741, 2003];
        let allpass_sizes = [241, 587];

        Self {
            combs: [
                CombFilter::new((comb_sizes[0] as f32 * scale) as usize),
                CombFilter::new((comb_sizes[1] as f32 * scale) as usize),
                CombFilter::new((comb_sizes[2] as f32 * scale) as usize),
                CombFilter::new((comb_sizes[3] as f32 * scale) as usize),
            ],
            allpasses: [
                AllpassFilter::new((allpass_sizes[0] as f32 * scale) as usize),
                AllpassFilter::new((allpass_sizes[1] as f32 * scale) as usize),
            ],
        }
    }

    #[inline]
    fn process(&mut self, input: f32, room_size: f32) -> f32 {
        let feedback = 0.55 + room_size.clamp(0.0, 1.0) * 0.36;
        let damp = 0.25;

        let mut sum = 0.0;
        for comb in &mut self.combs {
            sum += comb.process(input * 0.25, feedback, damp);
        }

        let mut diffused = sum;
        for allpass in &mut self.allpasses {
            diffused = allpass.process(diffused);
        }
        diffused
    }

    fn reset(&mut self) {
        for comb in &mut self.combs {
            comb.reset();
        }
        for allpass in &mut self.allpasses {
            allpass.reset();
        }
    }
}

/// Основной DSP-процессор. Обрабатывает моно-поток с фиксированной частотой дискретизации.
pub struct VoiceDsp {
    sample_rate: f32,

    // Состояние шумодава
    gate_env: f32,
    gate_gain: f32,
    gate_is_open: bool,

    // Питч-шифтер
    pitch_shifter: PitchShifter,

    // Эквалайзер (3 полосы)
    eq_low: Biquad,
    eq_mid: Biquad,
    eq_high: Biquad,
    cached_eq: (f32, f32, f32),

    // Полосовой фильтр (рация / мегафон / телефон)
    filter_hp: Biquad,
    filter_lp: Biquad,
    cached_filter: (f32, f32),

    // Кольцевой модулятор (робот)
    robot_phase: f32,

    // Хорус / удвоитель
    chorus_buffer: Vec<f32>,
    chorus_write_pos: usize,
    chorus_lfo_phase: f32,

    // Эхо (дилей)
    echo_buffer: Vec<f32>,
    echo_write_pos: usize,

    // Реверберация
    reverb: Reverb,
}

impl VoiceDsp {
    pub fn new(sample_rate: f32) -> Self {
        let chorus_max = (sample_rate * 0.08).ceil() as usize;
        let echo_max = (sample_rate * 1.2).ceil() as usize;

        Self {
            sample_rate,
            gate_env: 0.0,
            gate_gain: 0.0,
            gate_is_open: false,
            pitch_shifter: PitchShifter::new(sample_rate),
            eq_low: Biquad::identity(),
            eq_mid: Biquad::identity(),
            eq_high: Biquad::identity(),
            cached_eq: (f32::NAN, f32::NAN, f32::NAN),
            filter_hp: Biquad::identity(),
            filter_lp: Biquad::identity(),
            cached_filter: (f32::NAN, f32::NAN),
            robot_phase: 0.0,
            chorus_buffer: vec![0.0; chorus_max.max(512)],
            chorus_write_pos: 0,
            chorus_lfo_phase: 0.0,
            echo_buffer: vec![0.0; echo_max.max(4096)],
            echo_write_pos: 0,
            reverb: Reverb::new(sample_rate),
        }
    }

    pub fn gate_is_open(&self) -> bool {
        self.gate_is_open
    }

    pub fn reset(&mut self) {
        self.gate_env = 0.0;
        self.gate_gain = 0.0;
        self.gate_is_open = false;
        self.pitch_shifter.reset();
        self.eq_low.reset();
        self.eq_mid.reset();
        self.eq_high.reset();
        self.filter_hp.reset();
        self.filter_lp.reset();
        self.robot_phase = 0.0;
        self.chorus_buffer.fill(0.0);
        self.chorus_write_pos = 0;
        self.chorus_lfo_phase = 0.0;
        self.echo_buffer.fill(0.0);
        self.echo_write_pos = 0;
        self.reverb.reset();
    }

    fn update_eq_coeffs(&mut self, low_db: f32, mid_db: f32, high_db: f32) {
        let next = (low_db, mid_db, high_db);
        if self.cached_eq != next {
            self.eq_low.set_low_shelf(self.sample_rate, 220.0, low_db);
            self.eq_mid
                .set_peaking(self.sample_rate, 1100.0, 0.9, mid_db);
            self.eq_high
                .set_high_shelf(self.sample_rate, 3800.0, high_db);
            self.cached_eq = next;
        }
    }

    fn update_filter_coeffs(&mut self, low_cut_hz: f32, high_cut_hz: f32) {
        let safe_low = low_cut_hz.clamp(80.0, 2000.0);
        let safe_high = high_cut_hz.clamp(safe_low + 250.0, 12000.0);
        let next = (safe_low, safe_high);
        if self.cached_filter != next {
            self.filter_hp
                .set_highpass(self.sample_rate, safe_low, 0.707);
            self.filter_lp
                .set_lowpass(self.sample_rate, safe_high, 0.707);
            self.cached_filter = next;
        }
    }

    /// Обрабатывает буфер сэмплов `input -> output` на месте и возвращает `(input_peak, output_peak)`.
    pub fn process_block(
        &mut self,
        buffer: &mut [f32],
        settings: &VoiceSettings,
        bypass: bool,
        mute: bool,
    ) -> (f32, f32) {
        let input_gain = db_to_linear(settings.input_gain_db.clamp(-12.0, 18.0));
        let output_gain = db_to_linear(settings.output_gain_db.clamp(-12.0, 12.0));
        let gate_threshold = db_to_linear(settings.gate_threshold_db.clamp(-70.0, -10.0));

        if settings.eq_enabled {
            self.update_eq_coeffs(settings.eq_low_db, settings.eq_mid_db, settings.eq_high_db);
        }
        if settings.filter_enabled {
            self.update_filter_coeffs(settings.filter_low_cut_hz, settings.filter_high_cut_hz);
        }

        // Коэффициенты сглаживания шумодава
        let env_attack = (-1.0 / (0.005 * self.sample_rate)).exp();
        let env_release = (-1.0 / (0.080 * self.sample_rate)).exp();
        let gate_attack = 0.015;
        let gate_release = 0.0007;

        let echo_delay_samples = ((settings.echo_delay_ms.clamp(20.0, 1000.0) * 0.001)
            * self.sample_rate) as usize;
        let echo_delay_clamped = echo_delay_samples.clamp(16, self.echo_buffer.len() - 1);

        let mut input_peak = 0.0f32;
        let mut output_peak = 0.0f32;

        let pitch_active = settings.pitch_semitones.abs() > 0.05 && settings.pitch_mix > 0.001;
        let drive_active = settings.drive_amount > 0.005;

        for sample_ref in buffer.iter_mut() {
            let raw = *sample_ref * input_gain;
            let raw_abs = raw.abs();
            if raw_abs > input_peak {
                input_peak = raw_abs;
            }

            if mute {
                *sample_ref = 0.0;
                self.gate_is_open = false;
                continue;
            }

            if bypass {
                let limited = soft_limit(raw);
                *sample_ref = limited;
                let out_abs = limited.abs();
                if out_abs > output_peak {
                    output_peak = out_abs;
                }
                self.gate_is_open = raw_abs >= gate_threshold;
                continue;
            }

            // 1. Шумодав (Noise Gate)
            let mut signal = raw;
            if settings.gate_enabled {
                let coeff = if raw_abs > self.gate_env {
                    env_attack
                } else {
                    env_release
                };
                self.gate_env = coeff * self.gate_env + (1.0 - coeff) * raw_abs;

                let open_target = if self.gate_env >= gate_threshold {
                    self.gate_is_open = true;
                    1.0
                } else {
                    self.gate_is_open = false;
                    0.0
                };

                let step = if open_target > self.gate_gain {
                    gate_attack
                } else {
                    gate_release
                };
                self.gate_gain += (open_target - self.gate_gain) * step;
                signal *= self.gate_gain;
            } else {
                self.gate_is_open = true;
                self.gate_gain = 1.0;
            }

            // 2. Сдвиг высоты тона (Pitch Shift)
            if pitch_active {
                let shifted = self.pitch_shifter.process(
                    signal,
                    settings.pitch_semitones.clamp(-12.0, 12.0),
                    settings.pitch_window_ms,
                );
                let mix = settings.pitch_mix.clamp(0.0, 1.0);
                signal = signal * (1.0 - mix) + shifted * mix;
            }

            // 3. Кольцевой модулятор (Робот)
            if settings.robot_enabled && settings.robot_mix > 0.001 {
                let carrier = (2.0 * PI * self.robot_phase).sin();
                self.robot_phase += settings.robot_freq_hz.clamp(25.0, 500.0) / self.sample_rate;
                if self.robot_phase >= 1.0 {
                    self.robot_phase -= 1.0;
                }
                let robot_sig = signal * carrier;
                let mix = settings.robot_mix.clamp(0.0, 1.0);
                signal = signal * (1.0 - mix) + robot_sig * mix;
            }

            // 4. Полосовой фильтр (Рация / Мегафон / Телефон)
            if settings.filter_enabled {
                signal = self.filter_hp.process(signal);
                signal = self.filter_lp.process(signal);
            }

            // 5. Мягкий перегруз (Drive)
            if drive_active {
                let drive_gain = 1.0 + settings.drive_amount.clamp(0.0, 1.0) * 9.0;
                signal = (signal * drive_gain).tanh() / drive_gain.sqrt().max(1.0);
            }

            // 6. Трёхполосный эквалайзер
            if settings.eq_enabled {
                signal = self.eq_low.process(signal);
                signal = self.eq_mid.process(signal);
                signal = self.eq_high.process(signal);
            }

            // 7. Хорус / удвоитель
            if settings.chorus_enabled && settings.chorus_mix > 0.001 {
                self.chorus_buffer[self.chorus_write_pos] = signal;
                let lfo = 0.5 + 0.5 * (2.0 * PI * self.chorus_lfo_phase).sin();
                self.chorus_lfo_phase +=
                    settings.chorus_rate_hz.clamp(0.1, 8.0) / self.sample_rate;
                if self.chorus_lfo_phase >= 1.0 {
                    self.chorus_lfo_phase -= 1.0;
                }

                let base_delay_ms = 12.0;
                let depth_ms = settings.chorus_depth_ms.clamp(1.0, 20.0);
                let delay_samples = ((base_delay_ms + lfo * depth_ms) * 0.001) * self.sample_rate;
                let wet = read_delay_linear(&self.chorus_buffer, self.chorus_write_pos, delay_samples);
                let mix = settings.chorus_mix.clamp(0.0, 1.0);
                signal = signal * (1.0 - mix * 0.5) + wet * mix * 0.7;

                self.chorus_write_pos = (self.chorus_write_pos + 1) % self.chorus_buffer.len();
            }

            // 8. Эхо (Delay)
            if settings.echo_enabled && settings.echo_mix > 0.001 {
                let len = self.echo_buffer.len();
                let read_pos = (self.echo_write_pos + len - echo_delay_clamped) % len;
                let delayed = self.echo_buffer[read_pos];
                let feedback = settings.echo_feedback.clamp(0.0, 0.85);
                self.echo_buffer[self.echo_write_pos] = signal + delayed * feedback;
                self.echo_write_pos = (self.echo_write_pos + 1) % len;

                let mix = settings.echo_mix.clamp(0.0, 1.0);
                signal += delayed * mix;
            }

            // 9. Реверберация
            if settings.reverb_enabled && settings.reverb_mix > 0.001 {
                let wet = self.reverb.process(signal, settings.reverb_room_size);
                let mix = settings.reverb_mix.clamp(0.0, 1.0);
                signal = signal * (1.0 - mix * 0.45) + wet * mix * 0.9;
            }

            // 10. Выходное усиление и мягкий лимитер
            let out_sample = soft_limit(signal * output_gain);
            *sample_ref = out_sample;

            let out_abs = out_sample.abs();
            if out_abs > output_peak {
                output_peak = out_abs;
            }
        }

        (input_peak, output_peak)
    }
}

#[inline]
fn read_delay_linear(buffer: &[f32], write_pos: usize, delay_samples: f32) -> f32 {
    let len = buffer.len() as f32;
    let mut read_pos = write_pos as f32 - delay_samples;
    while read_pos < 0.0 {
        read_pos += len;
    }
    while read_pos >= len {
        read_pos -= len;
    }

    let idx0 = read_pos.floor() as usize;
    let idx1 = (idx0 + 1) % buffer.len();
    let frac = read_pos - idx0 as f32;

    let s0 = buffer[idx0];
    let s1 = buffer[idx1];
    s0 + (s1 - s0) * frac
}

#[inline]
fn soft_limit(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    if sample > 0.95 {
        0.95 + (sample - 0.95).tanh() * 0.05
    } else if sample < -0.95 {
        -0.95 + (sample + 0.95).tanh() * 0.05
    } else {
        sample
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::builtin_presets;

    fn sine_wave(freq_hz: f32, sample_rate: f32, frames: usize) -> Vec<f32> {
        let mut samples = Vec::with_capacity(frames);
        for index in 0..frames {
            let t = index as f32 / sample_rate;
            samples.push((2.0 * PI * freq_hz * t).sin() * 0.5);
        }
        samples
    }

    #[test]
    fn all_builtin_presets_produce_finite_bounded_audio() {
        let sample_rate = 48_000.0;
        let presets = builtin_presets();

        for preset in presets {
            let mut dsp = VoiceDsp::new(sample_rate);
            let mut buf = sine_wave(220.0, sample_rate, 4096);
            let (in_peak, out_peak) = dsp.process_block(&mut buf, &preset.settings, false, false);

            assert!(in_peak > 0.4, "preset {} expected non-zero input", preset.name);
            assert!(
                out_peak.is_finite() && out_peak <= 1.01,
                "preset {} produced invalid peak: {}",
                preset.name,
                out_peak
            );
            for &sample in &buf {
                assert!(sample.is_finite(), "preset {} produced NaN/Inf", preset.name);
                assert!(sample.abs() <= 1.01, "preset {} clipped past limiter", preset.name);
            }
        }
    }

    #[test]
    fn mute_outputs_silence() {
        let mut dsp = VoiceDsp::new(48_000.0);
        let settings = VoiceSettings::default();
        let mut buf = sine_wave(440.0, 48_000.0, 512);
        let (_, out_peak) = dsp.process_block(&mut buf, &settings, false, true);

        assert_eq!(out_peak, 0.0);
        assert!(buf.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn bypass_preserves_signal_without_effects() {
        let mut dsp = VoiceDsp::new(48_000.0);
        let mut settings = VoiceSettings::default();
        settings.pitch_semitones = 7.0;
        settings.robot_enabled = true;
        settings.filter_enabled = true;

        let original = sine_wave(330.0, 48_000.0, 256);
        let mut buf = original.clone();
        dsp.process_block(&mut buf, &settings, true, false);

        for (a, b) in original.iter().zip(buf.iter()) {
            assert!((a - b).abs() < 1e-5);
        }
    }

    #[test]
    fn all_presets_stay_audible_on_speech_like_signal() {
        let sr = 48_000.0;
        for preset in builtin_presets() {
            let mut dsp = VoiceDsp::new(sr);
            let mut total_sq = 0.0f64;
            let mut max_peak = 0.0f32;
            let mut total_samples = 0usize;

            for block in 0..80 {
                let mut buf = Vec::with_capacity(512);
                for i in 0..512 {
                    let t = (block * 512 + i) as f32 / sr;
                    let voice = 0.08 * (2.0 * PI * 140.0 * t).sin()
                        + 0.05 * (2.0 * PI * 280.0 * t).sin()
                        + 0.03 * (2.0 * PI * 700.0 * t).sin()
                        + 0.02 * (2.0 * PI * 1400.0 * t).sin();
                    buf.push(voice);
                }
                let (_, out_peak) = dsp.process_block(&mut buf, &preset.settings, false, false);
                if out_peak > max_peak {
                    max_peak = out_peak;
                }
                if block >= 10 {
                    for &s in &buf {
                        total_sq += (s as f64) * (s as f64);
                        total_samples += 1;
                    }
                }
            }
            let rms = (total_sq / total_samples as f64).sqrt();
            let rms_db = 20.0 * rms.max(1e-9).log10();
            println!(
                "PRESET {:15} -> rms={:.4} ({:6.1} dB) peak={:.4} gate_open={}",
                preset.name,
                rms,
                rms_db,
                max_peak,
                dsp.gate_is_open()
            );
            assert!(
                rms > 0.005,
                "preset {} is too quiet: rms={} ({} dB)",
                preset.name,
                rms,
                rms_db
            );
        }
    }
}
