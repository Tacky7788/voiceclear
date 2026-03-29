use super::biquad::BiquadState;

/// Band-limited transient ducker for keyboard/click noise.
/// Detects short transients in 2.2-7.5kHz band and ducks them.
/// Codex-recommended: 0ms attack, 15ms hold, 30ms release, -12dB duck.
#[derive(Debug, Clone)]
pub struct TransientDucker {
    // Band isolation filters
    hpf: BiquadState,  // 2.2kHz highpass
    lpf: BiquadState,  // 7.5kHz lowpass
    // Detection state
    fast_env: f32,     // fast envelope (attack ~0.5ms)
    slow_env: f32,     // slow baseline (EMA ~25ms)
    fast_coeff: f32,
    slow_coeff: f32,
    // Threshold
    threshold_db: f32, // trigger when fast-slow > threshold
    // Duck state
    duck_gain: f32,
    duck_depth_lin: f32,
    hold_samples: u32,
    hold_counter: u32,
    release_coeff: f32,
}

fn ms_to_coeff(ms: f32, sr: f32) -> f32 {
    if ms <= 0.0 { return 0.0; }
    (-1.0 / (sr * ms * 0.001)).exp()
}

fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn lin_to_db(x: f32) -> f32 {
    if x > 1e-10 { 20.0 * x.log10() } else { -120.0 }
}

impl TransientDucker {
    pub fn new(sample_rate: f32) -> Self {
        let mut hpf = BiquadState::default();
        hpf.set_highpass(2200.0, 0.707, sample_rate as f64);
        let mut lpf = BiquadState::default();
        lpf.set_lowpass(7500.0, 0.707, sample_rate as f64);

        Self {
            hpf,
            lpf,
            fast_env: 0.0,
            slow_env: 0.0,
            fast_coeff: ms_to_coeff(0.5, sample_rate),   // ~0.5ms attack
            slow_coeff: ms_to_coeff(25.0, sample_rate),   // ~25ms baseline
            threshold_db: 4.0,                              // trigger at 4dB above baseline (more sensitive)
            duck_gain: 1.0,
            duck_depth_lin: db_to_lin(-20.0),               // -20dB duck (deeper)
            hold_samples: (sample_rate * 0.025) as u32,     // 25ms hold (longer)
            hold_counter: 0,
            release_coeff: ms_to_coeff(30.0, sample_rate),  // 30ms release
        }
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        // Extract 2.2-7.5kHz band for detection
        let band = self.lpf.process(self.hpf.process(input));
        let band_abs = band.abs();

        // Fast envelope (tracks transients)
        if band_abs > self.fast_env {
            self.fast_env = band_abs; // instant attack
        } else {
            self.fast_env = self.fast_coeff * self.fast_env + (1.0 - self.fast_coeff) * band_abs;
        }

        // Slow envelope (baseline)
        self.slow_env = self.slow_coeff * self.slow_env + (1.0 - self.slow_coeff) * band_abs;

        // Detect transient
        let fast_db = lin_to_db(self.fast_env);
        let slow_db = lin_to_db(self.slow_env);
        let is_transient = (fast_db - slow_db) > self.threshold_db;

        // Duck control
        let target = if is_transient {
            self.hold_counter = self.hold_samples;
            self.duck_depth_lin
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
            self.duck_depth_lin
        } else {
            1.0
        };

        // Smooth gain
        if target < self.duck_gain {
            self.duck_gain = target; // instant duck
        } else {
            self.duck_gain = self.release_coeff * self.duck_gain
                + (1.0 - self.release_coeff) * target;
        }

        // Apply: duck only the high band, keep low band intact
        let low = input - band; // everything below 2.2kHz + above 7.5kHz
        low + band * self.duck_gain
    }
}
