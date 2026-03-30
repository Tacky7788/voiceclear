use anyhow::{anyhow, Result};
use ort::session::Session;
use ort::value::Tensor;

const VAD_SR: usize = 16000;
const VAD_CHUNK: usize = 512; // 32ms at 16kHz
const RESAMPLE_RATIO: usize = 3; // 48kHz / 16kHz

/// Silero VAD — Voice Activity Detection
/// Returns probability (0.0-1.0) that current audio contains speech
pub struct SileroVad {
    session: Session,
    // Internal state tensors (Silero VAD is stateful)
    h: Vec<f32>,  // hidden state [2, 1, 64]
    c: Vec<f32>,  // cell state [2, 1, 64]
    // Accumulator for 48kHz → 16kHz downsampling
    input_buf: Vec<f32>,
    // Latest probability
    pub speech_prob: f32,
    pub threshold: f32,
}

impl SileroVad {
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
            h: vec![0.0f32; 2 * 1 * 64],
            c: vec![0.0f32; 2 * 1 * 64],
            input_buf: Vec::with_capacity(VAD_CHUNK * 2),
            speech_prob: 0.0,
            threshold: 0.15,
        })
    }

    /// Feed 48kHz samples, returns true if speech detected
    pub fn is_speech(&mut self, samples_48k: &[f32]) -> bool {
        // Downsample 48k → 16k
        let samples_16k: Vec<f32> = samples_48k.iter().step_by(RESAMPLE_RATIO).copied().collect();
        self.input_buf.extend_from_slice(&samples_16k);

        // Process when we have enough
        while self.input_buf.len() >= VAD_CHUNK {
            let chunk: Vec<f32> = self.input_buf.drain(..VAD_CHUNK).collect();
            if let Ok(prob) = self.run_vad(&chunk) {
                self.speech_prob = prob;
            }
        }

        self.speech_prob >= self.threshold
    }

    fn run_vad(&mut self, chunk: &[f32]) -> Result<f32> {
        let input_shape: Vec<i64> = vec![1, VAD_CHUNK as i64];
        let h_shape: Vec<i64> = vec![2, 1, 64];
        let c_shape: Vec<i64> = vec![2, 1, 64];
        let sr_shape: Vec<i64> = vec![1];

        let input_tensor = Tensor::from_array((input_shape, chunk.to_vec().into_boxed_slice()))
            .map_err(|e| anyhow!("{}", e))?.into_dyn();
        let h_tensor = Tensor::from_array((h_shape, self.h.clone().into_boxed_slice()))
            .map_err(|e| anyhow!("{}", e))?.into_dyn();
        let c_tensor = Tensor::from_array((c_shape, self.c.clone().into_boxed_slice()))
            .map_err(|e| anyhow!("{}", e))?.into_dyn();
        let sr_tensor = Tensor::from_array((sr_shape, vec![VAD_SR as i64].into_boxed_slice()))
            .map_err(|e| anyhow!("{}", e))?.into_dyn();

        let inputs = ort::inputs![
            "input" => input_tensor,
            "h" => h_tensor,
            "c" => c_tensor,
            "sr" => sr_tensor,
        ];

        let outputs = self.session.run(inputs)
            .map_err(|e| anyhow!("{}", e))?;

        // Extract probability
        let (_, prob_data) = outputs["output"].try_extract_tensor::<f32>()
            .map_err(|e| anyhow!("{}", e))?;
        let prob = prob_data[0];

        // Update states
        let (_, h_out) = outputs["hn"].try_extract_tensor::<f32>()
            .map_err(|e| anyhow!("{}", e))?;
        self.h.copy_from_slice(h_out);

        let (_, c_out) = outputs["cn"].try_extract_tensor::<f32>()
            .map_err(|e| anyhow!("{}", e))?;
        self.c.copy_from_slice(c_out);

        Ok(prob)
    }

    pub fn reset(&mut self) {
        self.h.fill(0.0);
        self.c.fill(0.0);
        self.input_buf.clear();
        self.speech_prob = 0.0;
    }
}
