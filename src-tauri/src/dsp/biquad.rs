use std::f64::consts::PI;

#[derive(Debug, Clone, Default)]
pub struct BiquadState {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    pub z1: f64,
    pub z2: f64,
}

#[allow(dead_code)]
impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_coeffs(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn update_coeffs(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    pub fn set_peaking(&mut self, freq: f64, gain_db: f64, q: f64, sample_rate: f64) {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let alpha = w0.sin() / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * w0.cos();
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * w0.cos();
        let a2 = 1.0 - alpha / a;

        self.set_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn update_peaking(&mut self, freq: f64, gain_db: f64, q: f64, sample_rate: f64) {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let alpha = w0.sin() / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * w0.cos();
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * w0.cos();
        let a2 = 1.0 - alpha / a;

        self.update_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_lowshelf(&mut self, freq: f64, gain_db: f64, q: f64, sample_rate: f64) {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cosw0 = w0.cos();
        let alpha = w0.sin() / 2.0 * ((a + 1.0 / a) * (1.0 / q - 1.0) + 2.0).sqrt();
        let sqa = a.sqrt();

        let b0 = a * ((a + 1.0) - (a - 1.0) * cosw0 + 2.0 * sqa * alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cosw0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cosw0 - 2.0 * sqa * alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cosw0 + 2.0 * sqa * alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cosw0);
        let a2 = (a + 1.0) + (a - 1.0) * cosw0 - 2.0 * sqa * alpha;

        self.set_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn update_lowshelf(&mut self, freq: f64, gain_db: f64, q: f64, sample_rate: f64) {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cosw0 = w0.cos();
        let alpha = w0.sin() / 2.0 * ((a + 1.0 / a) * (1.0 / q - 1.0) + 2.0).sqrt();
        let sqa = a.sqrt();

        let b0 = a * ((a + 1.0) - (a - 1.0) * cosw0 + 2.0 * sqa * alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cosw0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cosw0 - 2.0 * sqa * alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cosw0 + 2.0 * sqa * alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cosw0);
        let a2 = (a + 1.0) + (a - 1.0) * cosw0 - 2.0 * sqa * alpha;

        self.update_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_highshelf(&mut self, freq: f64, gain_db: f64, q: f64, sample_rate: f64) {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cosw0 = w0.cos();
        let alpha = w0.sin() / 2.0 * ((a + 1.0 / a) * (1.0 / q - 1.0) + 2.0).sqrt();
        let sqa = a.sqrt();

        let b0 = a * ((a + 1.0) + (a - 1.0) * cosw0 + 2.0 * sqa * alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cosw0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cosw0 - 2.0 * sqa * alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cosw0 + 2.0 * sqa * alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cosw0);
        let a2 = (a + 1.0) - (a - 1.0) * cosw0 - 2.0 * sqa * alpha;

        self.set_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn update_highshelf(&mut self, freq: f64, gain_db: f64, q: f64, sample_rate: f64) {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cosw0 = w0.cos();
        let alpha = w0.sin() / 2.0 * ((a + 1.0 / a) * (1.0 / q - 1.0) + 2.0).sqrt();
        let sqa = a.sqrt();

        let b0 = a * ((a + 1.0) + (a - 1.0) * cosw0 + 2.0 * sqa * alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cosw0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cosw0 - 2.0 * sqa * alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cosw0 + 2.0 * sqa * alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cosw0);
        let a2 = (a + 1.0) - (a - 1.0) * cosw0 - 2.0 * sqa * alpha;

        self.update_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_highpass(&mut self, freq: f64, q: f64, sample_rate: f64) {
        let w0 = 2.0 * PI * freq / sample_rate;
        let alpha = w0.sin() / (2.0 * q);
        let cosw0 = w0.cos();

        let b0 = (1.0 + cosw0) / 2.0;
        let b1 = -(1.0 + cosw0);
        let b2 = (1.0 + cosw0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cosw0;
        let a2 = 1.0 - alpha;

        self.set_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn update_highpass(&mut self, freq: f64, q: f64, sample_rate: f64) {
        let w0 = 2.0 * PI * freq / sample_rate;
        let alpha = w0.sin() / (2.0 * q);
        let cosw0 = w0.cos();

        let b0 = (1.0 + cosw0) / 2.0;
        let b1 = -(1.0 + cosw0);
        let b2 = (1.0 + cosw0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cosw0;
        let a2 = 1.0 - alpha;

        self.update_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_lowpass(&mut self, freq: f64, q: f64, sample_rate: f64) {
        let w0 = 2.0 * PI * freq / sample_rate;
        let alpha = w0.sin() / (2.0 * q);
        let cosw0 = w0.cos();

        let b0 = (1.0 - cosw0) / 2.0;
        let b1 = 1.0 - cosw0;
        let b2 = (1.0 - cosw0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cosw0;
        let a2 = 1.0 - alpha;

        self.set_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn update_lowpass(&mut self, freq: f64, q: f64, sample_rate: f64) {
        let w0 = 2.0 * PI * freq / sample_rate;
        let alpha = w0.sin() / (2.0 * q);
        let cosw0 = w0.cos();

        let b0 = (1.0 - cosw0) / 2.0;
        let b1 = 1.0 - cosw0;
        let b2 = (1.0 - cosw0) / 2.0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cosw0;
        let a2 = 1.0 - alpha;

        self.update_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn process(&mut self, input: f32) -> f32 {
        let in_f64 = input as f64;
        let out = self.b0 * in_f64 + self.z1;
        self.z1 = self.b1 * in_f64 - self.a1 * out + self.z2;
        self.z2 = self.b2 * in_f64 - self.a2 * out;
        out as f32
    }
}
