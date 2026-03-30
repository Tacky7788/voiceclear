use anyhow::{anyhow, Result};
use ort::session::Session;
use ort::value::Tensor;
use rustfft::{FftPlanner, num_complex::Complex};
use std::f32::consts::PI;
use std::sync::Arc;

const FFT_SIZE: usize = 512;
const HOP_SIZE: usize = 256;
const N_BINS: usize = FFT_SIZE / 2 + 1; // 257
const RESAMPLE_RATIO: usize = 3; // 48k / 16k

const CONV_CACHE_SIZE: usize = 2 * 1 * 16 * 16 * 33;
const TRA_CACHE_SIZE: usize = 2 * 3 * 1 * 1 * 16;
const INTER_CACHE_SIZE: usize = 2 * 1 * 33 * 16;

pub struct GtcrnDenoiser {
    session: Session,
    conv_cache: Vec<f32>,
    tra_cache: Vec<f32>,
    inter_cache: Vec<f32>,
    fft_forward: Arc<dyn rustfft::Fft<f32>>,
    fft_inverse: Arc<dyn rustfft::Fft<f32>>,
    window: Vec<f32>,
    // Overlap-add state
    prev_input: Vec<f32>,       // previous HOP_SIZE input samples for frame construction
    overlap_buf: Vec<f32>,      // overlap buffer from previous IFFT (FFT_SIZE)
    // Resampling
    input_buf_16k: Vec<f32>,
}

impl GtcrnDenoiser {
    pub fn new(model_path: &str) -> Result<Self> {
        let session = Session::builder()
            .map_err(|e| anyhow!("{}", e))?
            .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
            .map_err(|e| anyhow!("{}", e))?
            .with_intra_threads(1)
            .map_err(|e| anyhow!("{}", e))?
            .commit_from_file(model_path)
            .map_err(|e| anyhow!("{}", e))?;

        let mut planner: FftPlanner<f32> = FftPlanner::new();
        let fft_forward = planner.plan_fft_forward(FFT_SIZE);
        let fft_inverse = planner.plan_fft_inverse(FFT_SIZE);

        // sqrt(hann) window
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| (PI * i as f32 / FFT_SIZE as f32).sin().sqrt())
            .collect();

        let mut s = Self {
            session,
            conv_cache: vec![0.0f32; CONV_CACHE_SIZE],
            tra_cache: vec![0.0f32; TRA_CACHE_SIZE],
            inter_cache: vec![0.0f32; INTER_CACHE_SIZE],
            fft_forward,
            fft_inverse,
            window,
            prev_input: vec![0.0f32; HOP_SIZE],
            overlap_buf: vec![0.0f32; FFT_SIZE],
            input_buf_16k: Vec::with_capacity(FFT_SIZE * 2),
        };

        // Warmup: feed silence to stabilize internal state
        let warmup = vec![0.001f32; 768 * 10]; // ~160ms at 48kHz
        let _ = s.process(&warmup);

        Ok(s)
    }

    fn downsample(samples_48k: &[f32]) -> Vec<f32> {
        samples_48k.iter().step_by(RESAMPLE_RATIO).copied().collect()
    }

    fn upsample(samples_16k: &[f32]) -> Vec<f32> {
        let mut out = Vec::with_capacity(samples_16k.len() * RESAMPLE_RATIO);
        for i in 0..samples_16k.len() {
            let s0 = samples_16k[i];
            let s1 = if i + 1 < samples_16k.len() { samples_16k[i + 1] } else { s0 };
            out.push(s0);
            out.push(s0 + (s1 - s0) / 3.0);
            out.push(s0 + (s1 - s0) * 2.0 / 3.0);
        }
        out
    }

    fn process_frame(&mut self, hop: &[f32]) -> Result<Vec<f32>> {
        // Build frame: [prev_input | hop] = 512 samples
        let mut frame = vec![0.0f32; FFT_SIZE];
        frame[..HOP_SIZE].copy_from_slice(&self.prev_input);
        frame[HOP_SIZE..].copy_from_slice(hop);
        self.prev_input.copy_from_slice(hop);

        // Window + FFT
        let mut buf: Vec<Complex<f32>> = frame.iter()
            .zip(self.window.iter())
            .map(|(s, w)| Complex::new(s * w, 0.0))
            .collect();
        self.fft_forward.process(&mut buf);
        let spectrum = &buf[..N_BINS];

        // Run ONNX model
        let enh_spectrum = self.run_model(spectrum)?;

        // IFFT
        let mut full = vec![Complex::new(0.0f32, 0.0f32); FFT_SIZE];
        full[..N_BINS].copy_from_slice(&enh_spectrum);
        for i in 1..N_BINS - 1 {
            full[FFT_SIZE - i] = Complex::new(full[i].re, -full[i].im);
        }
        self.fft_inverse.process(&mut full);
        let scale = 1.0 / FFT_SIZE as f32;

        // Window the IFFT output
        let windowed: Vec<f32> = full.iter()
            .zip(self.window.iter())
            .map(|(c, w)| c.re * scale * w)
            .collect();

        // Overlap-add: output = overlap_buf[0..HOP_SIZE] + windowed[0..HOP_SIZE]
        let mut output = vec![0.0f32; HOP_SIZE];
        for i in 0..HOP_SIZE {
            output[i] = (self.overlap_buf[i] + windowed[i]).clamp(-1.0, 1.0);
        }

        // Save windowed[HOP_SIZE..] as new overlap
        self.overlap_buf[..HOP_SIZE].copy_from_slice(&windowed[HOP_SIZE..]);
        // Zero the rest (not needed for 50% overlap but clean)
        self.overlap_buf[HOP_SIZE..].fill(0.0);

        Ok(output)
    }

    fn run_model(&mut self, spectrum: &[Complex<f32>]) -> Result<Vec<Complex<f32>>> {
        let mut mix_data = vec![0.0f32; N_BINS * 2];
        for (i, c) in spectrum.iter().enumerate() {
            mix_data[i * 2] = c.re;
            mix_data[i * 2 + 1] = c.im;
        }

        let mix_shape: Vec<i64> = vec![1, N_BINS as i64, 1, 2];
        let conv_shape: Vec<i64> = vec![2, 1, 16, 16, 33];
        let tra_shape: Vec<i64> = vec![2, 3, 1, 1, 16];
        let inter_shape: Vec<i64> = vec![2, 1, 33, 16];

        let mix_tensor = Tensor::from_array((mix_shape, mix_data.into_boxed_slice()))
            .map_err(|e| anyhow!("{}", e))?.into_dyn();
        let conv_tensor = Tensor::from_array((conv_shape, self.conv_cache.clone().into_boxed_slice()))
            .map_err(|e| anyhow!("{}", e))?.into_dyn();
        let tra_tensor = Tensor::from_array((tra_shape, self.tra_cache.clone().into_boxed_slice()))
            .map_err(|e| anyhow!("{}", e))?.into_dyn();
        let inter_tensor = Tensor::from_array((inter_shape, self.inter_cache.clone().into_boxed_slice()))
            .map_err(|e| anyhow!("{}", e))?.into_dyn();

        let inputs = ort::inputs![
            "mix" => mix_tensor,
            "conv_cache" => conv_tensor,
            "tra_cache" => tra_tensor,
            "inter_cache" => inter_tensor,
        ];
        let outputs = self.session.run(inputs)
            .map_err(|e| anyhow!("{}", e))?;

        let (_, enh_data) = outputs["enh"].try_extract_tensor::<f32>()
            .map_err(|e| anyhow!("{}", e))?;
        let enh_vec: Vec<f32> = enh_data.to_vec();

        let (_, conv_data) = outputs["conv_cache_out"].try_extract_tensor::<f32>()
            .map_err(|e| anyhow!("{}", e))?;
        self.conv_cache.copy_from_slice(conv_data);

        let (_, tra_data) = outputs["tra_cache_out"].try_extract_tensor::<f32>()
            .map_err(|e| anyhow!("{}", e))?;
        self.tra_cache.copy_from_slice(tra_data);

        let (_, inter_data) = outputs["inter_cache_out"].try_extract_tensor::<f32>()
            .map_err(|e| anyhow!("{}", e))?;
        self.inter_cache.copy_from_slice(inter_data);

        let mut result = vec![Complex::new(0.0f32, 0.0f32); N_BINS];
        for i in 0..N_BINS {
            result[i] = Complex::new(enh_vec[i * 2], enh_vec[i * 2 + 1]);
        }
        Ok(result)
    }

    pub fn process(&mut self, samples_48k: &[f32]) -> Result<Vec<f32>> {
        let samples_16k = Self::downsample(samples_48k);
        self.input_buf_16k.extend_from_slice(&samples_16k);

        let mut output_16k = Vec::new();

        while self.input_buf_16k.len() >= HOP_SIZE {
            let hop: Vec<f32> = self.input_buf_16k.drain(..HOP_SIZE).collect();
            let frame_out = self.process_frame(&hop)?;
            output_16k.extend_from_slice(&frame_out);
        }

        if output_16k.is_empty() {
            return Ok(Vec::new());
        }

        Ok(Self::upsample(&output_16k))
    }

    pub fn reset(&mut self) {
        self.conv_cache.fill(0.0);
        self.tra_cache.fill(0.0);
        self.inter_cache.fill(0.0);
        self.prev_input.fill(0.0);
        self.overlap_buf.fill(0.0);
        self.input_buf_16k.clear();
    }
}
