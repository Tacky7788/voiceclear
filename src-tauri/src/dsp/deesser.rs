use super::biquad::BiquadState;

#[derive(Debug, Clone)]
pub struct DeesserState {
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_coeff: f32,
    pub release_coeff: f32,
    pub envelope: f32,
    pub crossover_freq: f32,
    pub sidechain_eq: BiquadState,
    pub split_lpf: BiquadState,
    pub split_hpf: BiquadState,
}

fn ms_to_coeff(ms: f32, sample_rate: f32) -> f32 {
    if ms <= 0.0 {
        return 0.0;
    }
    (-1.0 / (sample_rate * ms * 0.001)).exp()
}

fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

fn lin_to_db(x: f32) -> f32 {
    let clamped = if x > 1e-10 { x } else { 1e-10 };
    20.0 * clamped.log10()
}

impl DeesserState {
    pub fn new(freq: f32, threshold_db: f32, ratio: f32, sample_rate: f32) -> Self {
        let crossover_freq = freq * 0.7;
        let mut sidechain_eq = BiquadState::default();
        let mut split_lpf = BiquadState::default();
        let mut split_hpf = BiquadState::default();

        sidechain_eq.set_peaking(freq as f64, 12.0, 1.0, sample_rate as f64);
        split_lpf.set_lowpass(crossover_freq as f64, 0.707, sample_rate as f64);
        split_hpf.set_highpass(crossover_freq as f64, 0.707, sample_rate as f64);

        Self {
            threshold_db,
            ratio,
            attack_coeff: ms_to_coeff(1.0, sample_rate),
            release_coeff: ms_to_coeff(30.0, sample_rate),
            envelope: 0.0,
            crossover_freq,
            sidechain_eq,
            split_lpf,
            split_hpf,
        }
    }

    pub fn update_params(&mut self, freq: f32, threshold_db: f32, ratio: f32, sample_rate: f32) {
        self.threshold_db = threshold_db;
        self.ratio = ratio;
        self.attack_coeff = ms_to_coeff(1.0, sample_rate);
        self.release_coeff = ms_to_coeff(30.0, sample_rate);
        self.crossover_freq = freq * 0.7;

        self.sidechain_eq.update_peaking(freq as f64, 12.0, 1.0, sample_rate as f64);
        self.split_lpf.update_lowpass(self.crossover_freq as f64, 0.707, sample_rate as f64);
        self.split_hpf.update_highpass(self.crossover_freq as f64, 0.707, sample_rate as f64);
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let low = self.split_lpf.process(input);
        let high = self.split_hpf.process(input);

        let sc = self.sidechain_eq.process(input);
        let abs_sc = sc.abs();

        let coeff = if abs_sc > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = coeff * self.envelope + (1.0 - coeff) * abs_sc;

        let mut gain = 1.0f32;
        let env_db = lin_to_db(self.envelope);
        if env_db > self.threshold_db {
            let over = env_db - self.threshold_db;
            let reduction = over * (1.0 - 1.0 / self.ratio);
            gain = db_to_lin(-reduction);
        }

        low + high * gain
    }
}
