#[derive(Debug, Clone)]
pub struct CompressorState {
    pub threshold_db: f32,
    pub ratio: f32,
    pub attack_coeff: f32,
    pub release_coeff: f32,
    pub makeup_db: f32,
    pub makeup_lin: f32,
    pub envelope: f32,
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

#[allow(dead_code)]
impl CompressorState {
    pub fn new(
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        makeup_db: f32,
        sample_rate: f32,
    ) -> Self {
        Self {
            threshold_db,
            ratio,
            attack_coeff: ms_to_coeff(attack_ms, sample_rate),
            release_coeff: ms_to_coeff(release_ms, sample_rate),
            makeup_db,
            makeup_lin: db_to_lin(makeup_db),
            envelope: 0.0,
        }
    }

    pub fn update_params(
        &mut self,
        threshold_db: f32,
        ratio: f32,
        attack_ms: f32,
        release_ms: f32,
        makeup_db: f32,
        sample_rate: f32,
    ) {
        self.threshold_db = threshold_db;
        self.ratio = ratio;
        self.attack_coeff = ms_to_coeff(attack_ms, sample_rate);
        self.release_coeff = ms_to_coeff(release_ms, sample_rate);
        self.makeup_db = makeup_db;
        self.makeup_lin = db_to_lin(makeup_db);
    }

    pub fn compute_gain(&mut self, input_level: f32) -> f32 {
        let coeff = if input_level > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = coeff * self.envelope + (1.0 - coeff) * input_level;

        let env_db = if self.envelope > 1e-9 {
            20.0 * self.envelope.log10()
        } else {
            -120.0
        };

        let mut gain_db = 0.0f32;
        if env_db > self.threshold_db {
            let over = env_db - self.threshold_db;
            gain_db = over * (1.0 / self.ratio - 1.0);
        }
        gain_db += self.makeup_db;

        10f32.powf(gain_db / 20.0)
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let gain = self.compute_gain(input.abs());
        input * gain
    }
}
