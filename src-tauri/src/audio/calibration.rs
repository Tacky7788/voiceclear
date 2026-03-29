use anyhow::Result;
use rustfft::{FftPlanner, num_complex::Complex};
use std::f32::consts::PI;

const SAMPLE_RATE: f32 = 48000.0;
const FRAME_SIZE: usize = 2048;
const HOP_SIZE: usize = 1024;

/// Voice calibration profile — detected from user's voice recording
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CalibrationProfile {
    pub f0_median: f32,        // median fundamental frequency (Hz)
    pub noise_floor_db: f32,   // noise floor RMS (dB)
    pub speech_rms_db: f32,    // average speech RMS (dB)
    pub spectral_tilt: f32,    // low/high energy ratio (positive = dark voice)
    pub sibilance_energy: f32, // 4-8kHz relative energy
    // Derived DSP params
    pub hpf_cutoff: f32,
    pub gate_threshold: f32,
    pub comp_threshold: f32,
    pub deesser_freq: f32,
    pub deesser_threshold: f32,
    pub eq_low_gain: f32,
    pub eq_high_gain: f32,
}

impl Default for CalibrationProfile {
    fn default() -> Self {
        Self {
            f0_median: 150.0, noise_floor_db: -50.0, speech_rms_db: -20.0,
            spectral_tilt: 0.0, sibilance_energy: 0.0,
            hpf_cutoff: 80.0, gate_threshold: -32.0, comp_threshold: -18.0,
            deesser_freq: 6500.0, deesser_threshold: -22.0,
            eq_low_gain: -2.5, eq_high_gain: 1.5,
        }
    }
}

/// Analyze recorded voice samples and produce a calibration profile
pub fn analyze_voice(samples: &[f32]) -> Result<CalibrationProfile> {
    let mut profile = CalibrationProfile::default();

    if samples.len() < SAMPLE_RATE as usize * 3 {
        return Ok(profile); // not enough data
    }

    // Setup FFT
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FRAME_SIZE);
    let n_bins = FRAME_SIZE / 2 + 1;

    // Collect per-frame stats
    let mut rms_values: Vec<f32> = Vec::new();
    let mut f0_values: Vec<f32> = Vec::new();
    let mut low_energy_sum = 0.0f32;
    let mut high_energy_sum = 0.0f32;
    let mut sib_energy_sum = 0.0f32;
    let mut total_energy_sum = 0.0f32;
    let mut n_frames = 0;

    let window: Vec<f32> = (0..FRAME_SIZE)
        .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / FRAME_SIZE as f32).cos()))
        .collect();

    let mut pos = 0;
    while pos + FRAME_SIZE <= samples.len() {
        let frame = &samples[pos..pos + FRAME_SIZE];

        // RMS
        let rms = (frame.iter().map(|s| s * s).sum::<f32>() / FRAME_SIZE as f32).sqrt();
        rms_values.push(rms);

        // FFT
        let mut buf: Vec<Complex<f32>> = frame.iter()
            .zip(window.iter())
            .map(|(s, w)| Complex::new(s * w, 0.0))
            .collect();
        fft.process(&mut buf);

        // Band energies
        let bin_hz = SAMPLE_RATE / FRAME_SIZE as f32;
        let mut low_e = 0.0f32;  // 80-500 Hz
        let mut high_e = 0.0f32; // 2-8 kHz
        let mut sib_e = 0.0f32;  // 4-8 kHz
        let mut total_e = 0.0f32;

        for k in 0..n_bins {
            let freq = k as f32 * bin_hz;
            let mag_sq = buf[k].re * buf[k].re + buf[k].im * buf[k].im;
            total_e += mag_sq;
            if freq >= 80.0 && freq <= 500.0 { low_e += mag_sq; }
            if freq >= 2000.0 && freq <= 8000.0 { high_e += mag_sq; }
            if freq >= 4000.0 && freq <= 8000.0 { sib_e += mag_sq; }
        }

        low_energy_sum += low_e;
        high_energy_sum += high_e;
        sib_energy_sum += sib_e;
        total_energy_sum += total_e;
        n_frames += 1;

        // F0 detection (autocorrelation on voiced frames)
        if rms > 0.01 { // only voiced frames
            if let Some(f0) = detect_f0(frame) {
                if f0 > 50.0 && f0 < 500.0 {
                    f0_values.push(f0);
                }
            }
        }

        pos += HOP_SIZE;
    }

    if n_frames == 0 || rms_values.is_empty() {
        return Ok(profile);
    }

    // Sort RMS for percentiles
    rms_values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let noise_rms = rms_values[rms_values.len() / 10]; // 10th percentile = noise floor
    let speech_rms = rms_values[rms_values.len() * 7 / 10]; // 70th percentile = speech level

    profile.noise_floor_db = if noise_rms > 1e-10 { 20.0 * noise_rms.log10() } else { -60.0 };
    profile.speech_rms_db = if speech_rms > 1e-10 { 20.0 * speech_rms.log10() } else { -20.0 };

    // F0 median
    if !f0_values.is_empty() {
        f0_values.sort_by(|a, b| a.partial_cmp(b).unwrap());
        profile.f0_median = f0_values[f0_values.len() / 2];
    }

    // Spectral tilt
    if high_energy_sum > 0.0 {
        profile.spectral_tilt = (low_energy_sum / high_energy_sum).log10() * 10.0;
    }

    // Sibilance
    if total_energy_sum > 0.0 {
        profile.sibilance_energy = sib_energy_sum / total_energy_sum;
    }

    // === Derive DSP params (conservative) ===

    // HPF: based on F0 (keep fundamentals, cut below)
    profile.hpf_cutoff = (profile.f0_median * 0.5).clamp(50.0, 120.0);

    // Gate: noise floor + 8dB
    profile.gate_threshold = (profile.noise_floor_db + 8.0).clamp(-50.0, -20.0);

    // Comp threshold: based on speech level
    profile.comp_threshold = (profile.speech_rms_db - 4.0).clamp(-30.0, -10.0);

    // De-esser: sibilance level determines threshold
    profile.deesser_threshold = if profile.sibilance_energy > 0.05 {
        -18.0 // strong sibilance, lower threshold
    } else {
        -24.0 // mild sibilance
    };

    // EQ: spectral tilt compensation (conservative ±3dB)
    if profile.spectral_tilt > 5.0 {
        // Dark voice: boost highs slightly
        profile.eq_high_gain = 2.5;
        profile.eq_low_gain = -3.0;
    } else if profile.spectral_tilt < -2.0 {
        // Bright voice: reduce highs slightly
        profile.eq_high_gain = 0.5;
        profile.eq_low_gain = -1.5;
    }

    Ok(profile)
}

/// Simple autocorrelation-based F0 detection
fn detect_f0(frame: &[f32]) -> Option<f32> {
    let min_lag = (SAMPLE_RATE / 500.0) as usize; // 500Hz max
    let max_lag = (SAMPLE_RATE / 50.0) as usize;  // 50Hz min
    let n = frame.len().min(max_lag + 1);

    let mut best_lag = 0;
    let mut best_corr = -1.0f32;

    // Energy normalization
    let energy: f32 = frame[..n].iter().map(|s| s * s).sum();
    if energy < 1e-8 { return None; }

    for lag in min_lag..max_lag.min(n) {
        let mut corr = 0.0f32;
        for i in 0..n - lag {
            corr += frame[i] * frame[i + lag];
        }
        corr /= energy;

        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }

    if best_corr > 0.3 && best_lag > 0 {
        Some(SAMPLE_RATE / best_lag as f32)
    } else {
        None
    }
}
