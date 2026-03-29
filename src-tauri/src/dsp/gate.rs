/// Downward Expander / Gate with RMS detection and hysteresis.
/// Codex/OBS recommended: 4:1 ratio, RMS 10ms window, 6dB hysteresis.
#[derive(Debug, Clone)]
pub struct GateState {
    pub open_threshold_db: f32,
    pub close_threshold_db: f32,
    pub range_db: f32,
    pub ratio: f32,          // 4:1 = expander, infinity = hard gate
    pub attack_coeff: f32,
    pub release_coeff: f32,
    pub hold_time: f32,
    pub hold_counter: f32,
    // RMS detection (10ms window)
    pub rms_sum: f32,
    pub rms_count: u32,
    pub rms_window: u32,     // samples per RMS window
    pub rms_db: f32,
    // State
    pub gain: f32,
    pub is_open: bool,
}

fn ms_to_coeff(ms: f32, sample_rate: f32) -> f32 {
    if ms <= 0.0 { return 0.0; }
    (-1.0 / (sample_rate * ms * 0.001)).exp()
}

fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn lin_to_db(x: f32) -> f32 {
    if x > 1e-10 { 20.0 * x.log10() } else { -120.0 }
}

#[allow(dead_code)]
impl GateState {
    pub fn new(threshold_db: f32, attack_ms: f32, release_ms: f32, sample_rate: f32) -> Self {
        let rms_window = (sample_rate * 0.010) as u32; // 10ms RMS window
        Self {
            open_threshold_db: threshold_db,
            close_threshold_db: threshold_db - 6.0, // 6dB hysteresis
            range_db: -12.0,                         // 12dB max reduction (not hard mute)
            ratio: 4.0,                              // 4:1 expander
            attack_coeff: ms_to_coeff(attack_ms, sample_rate),
            release_coeff: ms_to_coeff(release_ms, sample_rate),
            hold_time: sample_rate * 0.200,          // 200ms hold
            hold_counter: 0.0,
            rms_sum: 0.0,
            rms_count: 0,
            rms_window,
            rms_db: -120.0,
            gain: 1.0,
            is_open: false,
        }
    }

    pub fn update_params(&mut self, threshold_db: f32, attack_ms: f32, release_ms: f32, sample_rate: f32) {
        self.open_threshold_db = threshold_db;
        self.close_threshold_db = threshold_db - 6.0;
        self.attack_coeff = ms_to_coeff(attack_ms, sample_rate);
        self.release_coeff = ms_to_coeff(release_ms, sample_rate);
        self.hold_time = sample_rate * 0.200;
        self.rms_window = (sample_rate * 0.010) as u32;
    }

    pub fn compute_gain(&mut self, input_level: f32) -> f32 {
        // RMS detection: accumulate squared samples
        self.rms_sum += input_level * input_level;
        self.rms_count += 1;

        if self.rms_count >= self.rms_window {
            let rms = (self.rms_sum / self.rms_count as f32).sqrt();
            self.rms_db = lin_to_db(rms);
            self.rms_sum = 0.0;
            self.rms_count = 0;
        }

        let env_db = self.rms_db;

        // Hysteresis gate logic
        let target_gain = if env_db > self.open_threshold_db {
            // Above open threshold: fully open
            self.is_open = true;
            self.hold_counter = self.hold_time;
            1.0
        } else if self.hold_counter > 0.0 {
            // In hold period: stay open
            self.hold_counter -= 1.0;
            1.0
        } else if env_db < self.close_threshold_db {
            // Below close threshold: expand/gate
            self.is_open = false;
            let below = self.close_threshold_db - env_db;
            // Expander: reduce by (below * (1 - 1/ratio))
            let reduction = below * (1.0 - 1.0 / self.ratio);
            let clamped = reduction.min(-self.range_db);
            db_to_lin(-clamped)
        } else {
            // Between close and open: maintain current state
            self.gain
        };

        // Smooth gain transitions
        let smooth = if target_gain < self.gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gain = smooth * self.gain + (1.0 - smooth) * target_gain;

        self.gain
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let gain = self.compute_gain(input.abs());
        input * gain
    }
}
