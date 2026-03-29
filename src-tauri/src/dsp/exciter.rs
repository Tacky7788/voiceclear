use super::biquad::BiquadState;

/// Aural Exciter — generates subtle harmonics above a crossover frequency.
/// Based on the technique used in RØDECaster Pro II / Aphex Aural Exciter.
/// Splits signal at crossover, applies soft saturation to highs, blends back.
#[derive(Debug, Clone)]
pub struct ExciterState {
    pub crossover_freq: f32,
    pub drive: f32,       // 0.0 = off, 1.0 = full (typical: 0.1-0.3)
    pub mix: f32,         // wet/dry blend (typical: 0.05-0.15)
    pub hpf: BiquadState, // extract highs for harmonic generation
}

impl ExciterState {
    pub fn new(crossover_freq: f32, drive: f32, mix: f32, sample_rate: f32) -> Self {
        let mut hpf = BiquadState::default();
        hpf.set_highpass(crossover_freq as f64, 0.707, sample_rate as f64);
        Self { crossover_freq, drive, mix, hpf }
    }

    pub fn update_params(&mut self, crossover_freq: f32, drive: f32, mix: f32, sample_rate: f32) {
        self.crossover_freq = crossover_freq;
        self.drive = drive;
        self.mix = mix;
        self.hpf.update_highpass(crossover_freq as f64, 0.707, sample_rate as f64);
    }

    /// Soft saturation — generates odd harmonics with a tanh curve
    fn saturate(x: f32, drive: f32) -> f32 {
        let driven = x * (1.0 + drive * 10.0);
        driven.tanh()
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        // Extract high frequency content
        let highs = self.hpf.process(input);

        // Generate harmonics via soft saturation
        let harmonics = Self::saturate(highs, self.drive);

        // Blend: original + excited highs
        input + (harmonics - highs) * self.mix
    }
}
