use anyhow::{anyhow, Result};
use ort::session::Session;
use ort::value::Tensor;

const RESAMPLE_RATIO: usize = 3; // 48k → 16k → 48k
const CHUNK_16K: usize = 4000;   // FlashSR streaming chunk (250ms @ 16kHz)

/// FlashSR — speech super-resolution (16kHz → 48kHz)
/// Enhances audio quality by upscaling bandwidth.
pub struct FlashSR {
    session: Session,
    input_buf_16k: Vec<f32>,
}

impl FlashSR {
    pub fn new(model_path: &str) -> Result<Self> {
        let session = Session::builder()
            .map_err(|e| anyhow!("{}", e))?
            .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
            .map_err(|e| anyhow!("{}", e))?
            .with_intra_threads(1)
            .map_err(|e| anyhow!("{}", e))?
            .commit_from_file(model_path)
            .map_err(|e| anyhow!("{}", e))?;

        Ok(Self {
            session,
            input_buf_16k: Vec::with_capacity(CHUNK_16K * 2),
        })
    }

    /// Process 48kHz audio: downsample → FlashSR → return 48kHz enhanced
    pub fn process(&mut self, samples_48k: &[f32]) -> Result<Vec<f32>> {
        // Downsample 48k → 16k (simple decimation)
        let samples_16k: Vec<f32> = samples_48k.iter().step_by(RESAMPLE_RATIO).copied().collect();
        self.input_buf_16k.extend_from_slice(&samples_16k);

        let mut output_48k = Vec::new();

        while self.input_buf_16k.len() >= CHUNK_16K {
            let chunk: Vec<f32> = self.input_buf_16k.drain(..CHUNK_16K).collect();

            // Run FlashSR: [1, chunk_len] → [1, chunk_len * 3]
            let shape: Vec<i64> = vec![1, chunk.len() as i64];
            let tensor = Tensor::from_array((shape, chunk.into_boxed_slice()))
                .map_err(|e| anyhow!("{}", e))?
                .into_dyn();

            let inputs = ort::inputs!["audio_values" => tensor];
            let outputs = self.session.run(inputs)
                .map_err(|e| anyhow!("{}", e))?;

            let (_, out_data) = outputs["reconstruction"].try_extract_tensor::<f32>()
                .map_err(|e| anyhow!("{}", e))?;

            // Clamp output to prevent clipping
            let enhanced: Vec<f32> = out_data.iter().map(|s| s.clamp(-1.0, 1.0)).collect();
            output_48k.extend_from_slice(&enhanced);
        }

        Ok(output_48k)
    }

    pub fn reset(&mut self) {
        self.input_buf_16k.clear();
    }
}
