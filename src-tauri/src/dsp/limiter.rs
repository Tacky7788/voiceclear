const LOOKAHEAD_MS: f32 = 1.5;
const MAX_LOOKAHEAD: usize = 256;

#[derive(Debug, Clone)]
pub struct LimiterState {
    pub threshold_db: f32,
    pub threshold_lin: f32,
    pub attack_coeff: f32,
    pub release_coeff: f32,
    pub envelope: f32,
    pub gain: f32,
    pub delay_buf: [f32; MAX_LOOKAHEAD],
    pub delay_len: usize,
    pub write_pos: usize,
}

fn ms_to_coeff(ms: f32, sr: f32) -> f32 {
    if ms <= 0.0 {
        return 0.0;
    }
    (-1.0 / (sr * ms / 1000.0)).exp()
}

fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl LimiterState {
    pub fn new(threshold_db: f32, sample_rate: f32) -> Self {
        let threshold_lin = db_to_lin(threshold_db);
        let delay_len = ((LOOKAHEAD_MS * sample_rate / 1000.0) as usize)
            .clamp(1, MAX_LOOKAHEAD);

        Self {
            threshold_db,
            threshold_lin,
            attack_coeff: ms_to_coeff(0.05, sample_rate),
            release_coeff: ms_to_coeff(50.0, sample_rate),
            envelope: 0.0,
            gain: 1.0,
            delay_buf: [0.0; MAX_LOOKAHEAD],
            delay_len,
            write_pos: 0,
        }
    }

    pub fn update_params(&mut self, threshold_db: f32, sample_rate: f32) {
        self.threshold_db = threshold_db;
        self.threshold_lin = db_to_lin(threshold_db);
        self.attack_coeff = ms_to_coeff(0.05, sample_rate);
        self.release_coeff = ms_to_coeff(50.0, sample_rate);

        let new_delay_len = ((LOOKAHEAD_MS * sample_rate / 1000.0) as usize)
            .clamp(1, MAX_LOOKAHEAD);
        self.delay_len = new_delay_len;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let abs_in = input.abs();

        let coeff = if abs_in > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = coeff * self.envelope + (1.0 - coeff) * abs_in;

        let target_gain = if self.envelope > self.threshold_lin {
            self.threshold_lin / self.envelope
        } else {
            1.0
        };

        if target_gain < self.gain {
            self.gain = target_gain;
        } else {
            self.gain = self.release_coeff * self.gain + (1.0 - self.release_coeff) * target_gain;
        }

        let read_pos = (self.write_pos + MAX_LOOKAHEAD - self.delay_len) % MAX_LOOKAHEAD;
        let delayed = self.delay_buf[read_pos];

        self.delay_buf[self.write_pos] = input;
        self.write_pos = (self.write_pos + 1) % MAX_LOOKAHEAD;

        let out = delayed * self.gain;
        out.clamp(-self.threshold_lin, self.threshold_lin)
    }
}
