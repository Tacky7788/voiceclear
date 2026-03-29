/// Comfort Noise Generator — replaces dead silence with natural room tone.
/// Uses simple filtered noise matched to a captured noise floor level.
#[derive(Debug, Clone)]
pub struct ComfortNoise {
    pub enabled: bool,
    pub level: f32,         // noise floor level (linear, measured from gate-closed frames)
    rng_state: u32,         // simple xorshift RNG
    lp_z1: f32,             // 1-pole lowpass state for shaping
    lp_coeff: f32,          // lowpass coefficient (~3kHz cutoff at 48kHz)
}

impl ComfortNoise {
    pub fn new(sample_rate: f32) -> Self {
        // Lowpass at ~3kHz for natural room tone character
        let cutoff = 3000.0;
        let rc = 1.0 / (2.0 * std::f32::consts::PI * cutoff);
        let dt = 1.0 / sample_rate;
        let lp_coeff = dt / (rc + dt);

        Self {
            enabled: false,
            level: 0.001, // default very quiet (-60dBFS)
            rng_state: 12345,
            lp_z1: 0.0,
            lp_coeff,
        }
    }

    /// Set noise level from measured noise floor RMS
    pub fn set_level(&mut self, rms: f32) {
        self.level = rms.clamp(0.0001, 0.01); // clamp to -80dB to -40dB range
    }

    /// Generate one sample of comfort noise
    pub fn process_sample(&mut self, input: f32, gate_is_open: bool) -> f32 {
        if !self.enabled || gate_is_open {
            return input;
        }

        // Generate white noise via xorshift
        self.rng_state ^= self.rng_state << 13;
        self.rng_state ^= self.rng_state >> 17;
        self.rng_state ^= self.rng_state << 5;
        let white = (self.rng_state as f32 / u32::MAX as f32) * 2.0 - 1.0;

        // Shape with lowpass (natural room tone is mostly low frequency)
        self.lp_z1 = self.lp_z1 + self.lp_coeff * (white - self.lp_z1);
        let shaped = self.lp_z1 * self.level;

        // Mix: mostly comfort noise when gate is closed
        input + shaped
    }
}
