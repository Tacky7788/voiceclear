/// Automatic Gain Control — matches output level to input level.
/// Slow-acting gain rider that keeps voice at a consistent volume.
pub struct Agc {
    target_rms: f32,    // target RMS level (set from input)
    current_rms: f32,   // current output RMS
    gain: f32,          // current gain multiplier
    attack: f32,        // how fast gain increases (slow)
    release: f32,       // how fast gain decreases (slow)
    input_tracker: f32, // EMA of input RMS
    output_tracker: f32,// EMA of output RMS
    max_gain: f32,      // max gain to prevent feedback
}

impl Agc {
    pub fn new(sample_rate: f32) -> Self {
        // Very slow attack/release (~500ms) to avoid pumping
        let time_constant = 0.5; // 500ms
        let coeff = (-1.0 / (sample_rate * time_constant)).exp();
        Self {
            target_rms: 0.0,
            current_rms: 0.0,
            gain: 1.0,
            attack: coeff,
            release: coeff,
            input_tracker: 0.0,
            output_tracker: 0.0,
            max_gain: 4.0, // max +12dB
        }
    }

    /// Track input level (call with raw input samples)
    pub fn track_input(&mut self, sample: f32) {
        let abs = sample.abs();
        self.input_tracker = self.attack * self.input_tracker + (1.0 - self.attack) * abs;
    }

    /// Apply AGC to output sample
    pub fn process(&mut self, sample: f32) -> f32 {
        let abs = sample.abs();
        self.output_tracker = self.release * self.output_tracker + (1.0 - self.release) * abs;

        // Compute target gain: match output level to input level
        if self.output_tracker > 1e-6 && self.input_tracker > 1e-6 {
            let target_gain = self.input_tracker / self.output_tracker;
            let clamped = target_gain.clamp(0.25, self.max_gain); // -12dB to +12dB
            // Smooth gain changes
            self.gain = self.gain * 0.999 + clamped * 0.001;
        }

        sample * self.gain
    }
}
