use anyhow::Result;
use std::path::PathBuf;

pub struct AiDenoiser {
    model: df::tract::DfTract,
    hop_size: usize,
    input_buf: Vec<f32>,
}

impl AiDenoiser {
    pub fn new(model_path: &str) -> Result<Self> {
        let df_params = df::tract::DfParams::new(PathBuf::from(model_path))?;
        let r_params = df::tract::RuntimeParams::new(
            1,     // mono
            0.02,  // post_filter_beta (enables post-filter for cleaner output)
            25.0,  // atten_lim_db: 25dB max
            -10.0, // min_db_thresh
            30.0,  // max_db_erb_thresh
            20.0,  // max_db_df_thresh
            df::tract::ReduceMask::MEAN,
        );
        let mut model = df::tract::DfTract::new(df_params, &r_params)?;
        let hop_size = model.hop_size;

        // Warmup: feed noise at speech-like level to stabilize normalization
        let mut rng: u32 = 42;
        for _ in 0..200 {
            let noise: Vec<f32> = (0..hop_size).map(|_| {
                rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5;
                (rng as f32 / u32::MAX as f32) * 0.1 - 0.05 // ~-26dBFS noise
            }).collect();
            let input = ndarray::Array2::from_shape_vec((1, hop_size), noise).unwrap();
            let mut output = ndarray::Array2::<f32>::zeros((1, hop_size));
            let _ = model.process(input.view(), output.view_mut());
        }

        Ok(Self {
            model,
            hop_size,
            input_buf: Vec::with_capacity(hop_size * 4),
        })
    }

    pub fn hop_size(&self) -> usize {
        self.hop_size
    }

    pub fn process(&mut self, samples: &[f32]) -> Result<Vec<f32>> {
        self.input_buf.extend_from_slice(samples);
        let mut output = Vec::new();
        let hop = self.hop_size;

        while self.input_buf.len() >= hop {
            let frame: Vec<f32> = self.input_buf.drain(..hop).collect();
            let input = ndarray::Array2::from_shape_vec((1, hop), frame)?;
            let mut enhanced = ndarray::Array2::<f32>::zeros((1, hop));
            self.model.process(input.view(), enhanced.view_mut())?;
            output.extend_from_slice(enhanced.row(0).as_slice().unwrap());
        }

        Ok(output)
    }

    pub fn set_atten_lim(&mut self, db: f32) {
        self.model.set_atten_lim(db);
    }

    pub fn set_post_filter_beta(&mut self, beta: f32) {
        self.model.set_pf_beta(beta);
        self.model.post_filter = beta > 0.0;
    }

    pub fn set_min_db_thresh(&mut self, db: f32) {
        self.model.min_db_thresh = db;
    }

    pub fn set_max_db_erb_thresh(&mut self, db: f32) {
        self.model.max_db_erb_thresh = db;
    }

    pub fn set_max_db_df_thresh(&mut self, db: f32) {
        self.model.max_db_df_thresh = db;
    }

    pub fn reset(&mut self) {
        self.input_buf.clear();
    }
}
