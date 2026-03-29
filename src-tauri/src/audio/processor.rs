use std::sync::{
    atomic::{AtomicBool, AtomicI32, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::Instant;

use ringbuf::traits::{Consumer, Observer, Producer};

use crate::audio::ai_denoise::AiDenoiser;
use crate::audio::flashsr::FlashSR;
use crate::audio::gtcrn_denoise::GtcrnDenoiser;
use crate::dsp::{
    biquad::BiquadState,
    compressor::CompressorState,
    deesser::DeesserState,
    exciter::ExciterState,
    gate::GateState,
    transient_duck::TransientDucker,
    limiter::LimiterState,
};
use crate::preset::{Preset, PRESETS};

use super::ring_buffer::{RbConsumer, RbProducer};

const SAMPLE_RATE: f32 = 48000.0;

struct DspChain {
    hpf: BiquadState,
    eq_low: BiquadState,
    eq_mid: BiquadState,
    eq_high: BiquadState,
    gate: GateState,
    comp: CompressorState,
    deesser: DeesserState,
    transient_duck: TransientDucker,
    exciter: ExciterState,
    limiter: LimiterState,
    init_done: bool,
}

impl DspChain {
    fn new() -> Self {
        let p = &PRESETS[0];
        let sr = SAMPLE_RATE;

        let mut hpf = BiquadState::default();
        hpf.set_highpass(80.0, 0.707, sr as f64);

        let mut eq_low = BiquadState::default();
        eq_low.set_lowshelf(p.eq_low_freq as f64, p.eq_low_gain as f64, p.eq_low_q as f64, sr as f64);

        let mut eq_mid = BiquadState::default();
        eq_mid.set_peaking(p.eq_mid_freq as f64, p.eq_mid_gain as f64, p.eq_mid_q as f64, sr as f64);

        let mut eq_high = BiquadState::default();
        eq_high.set_highshelf(p.eq_high_freq as f64, p.eq_high_gain as f64, p.eq_high_q as f64, sr as f64);

        let gate = GateState::new(p.gate_threshold, p.gate_attack, p.gate_release, sr);
        let comp = CompressorState::new(
            p.comp_threshold, p.comp_ratio, p.comp_attack, p.comp_release, p.comp_makeup, sr,
        );
        let deesser = DeesserState::new(p.deesser_freq, p.deesser_threshold, p.deesser_ratio, sr);
        let limiter = LimiterState::new(p.limiter_threshold, sr);
        let transient_duck = TransientDucker::new(sr);
        let exciter = ExciterState::new(3000.0, 0.08, 0.05, sr);

        Self {
            hpf,
            eq_low,
            eq_mid,
            eq_high,
            gate,
            comp,
            deesser,
            transient_duck,
            exciter,
            limiter,
            init_done: true,
        }
    }

    fn apply_preset(&mut self, preset: &Preset, intensity: f32) {
        let sr = SAMPLE_RATE;
        let first = !self.init_done;

        let eq_low_gain = preset.eq_low_gain * intensity;
        let eq_mid_gain = preset.eq_mid_gain * intensity;
        let eq_high_gain = preset.eq_high_gain * intensity;

        if first {
            self.hpf.set_highpass(80.0, 0.707, sr as f64);
            self.eq_low.set_lowshelf(
                preset.eq_low_freq as f64, eq_low_gain as f64, preset.eq_low_q as f64, sr as f64,
            );
            self.eq_mid.set_peaking(
                preset.eq_mid_freq as f64, eq_mid_gain as f64, preset.eq_mid_q as f64, sr as f64,
            );
            self.eq_high.set_highshelf(
                preset.eq_high_freq as f64, eq_high_gain as f64, preset.eq_high_q as f64, sr as f64,
            );
        } else {
            self.hpf.update_highpass(80.0, 0.707, sr as f64);
            self.eq_low.update_lowshelf(
                preset.eq_low_freq as f64, eq_low_gain as f64, preset.eq_low_q as f64, sr as f64,
            );
            self.eq_mid.update_peaking(
                preset.eq_mid_freq as f64, eq_mid_gain as f64, preset.eq_mid_q as f64, sr as f64,
            );
            self.eq_high.update_highshelf(
                preset.eq_high_freq as f64, eq_high_gain as f64, preset.eq_high_q as f64, sr as f64,
            );
        }

        let comp_thresh = preset.comp_threshold * intensity;
        let comp_makeup = preset.comp_makeup * intensity;
        let deesser_thresh = preset.deesser_threshold
            + (0.0 - preset.deesser_threshold) * (1.0 - intensity);
        let gate_thresh = -96.0 + (preset.gate_threshold - (-96.0)) * intensity;

        if first {
            self.comp = CompressorState::new(
                comp_thresh, preset.comp_ratio, preset.comp_attack, preset.comp_release, comp_makeup, sr,
            );
            self.limiter = LimiterState::new(preset.limiter_threshold, sr);
            self.deesser = DeesserState::new(preset.deesser_freq, deesser_thresh, preset.deesser_ratio, sr);
            self.gate = GateState::new(gate_thresh, preset.gate_attack, preset.gate_release, sr);
        } else {
            self.comp.update_params(
                comp_thresh, preset.comp_ratio, preset.comp_attack, preset.comp_release, comp_makeup, sr,
            );
            self.limiter.update_params(preset.limiter_threshold, sr);
            self.deesser.update_params(preset.deesser_freq, deesser_thresh, preset.deesser_ratio, sr);
            self.gate.update_params(gate_thresh, preset.gate_attack, preset.gate_release, sr);
        }

        self.init_done = true;
    }

    fn process_dsp_chain(&mut self, sample: f32) -> f32 {
        let mut v = self.transient_duck.process_sample(sample);
        let gate_gain = self.gate.compute_gain(v.abs());
        v *= gate_gain;
        v *= 0.5; // -6dB headroom before EQ/processing
        v = self.eq_low.process(v);
        v = self.eq_mid.process(v);
        v = self.eq_high.process(v);
        v = self.deesser.process_sample(v);
        let comp_gain = self.comp.compute_gain(v.abs());
        v *= comp_gain;
        v = self.exciter.process_sample(v);
        v *= 2.0; // restore +6dB
        v = self.limiter.process_sample(v);
        v
    }

    fn process_sample(&mut self, input: f32) -> f32 {
        let hpf_out = self.hpf.process(input);
        self.process_dsp_chain(hpf_out)
    }
}

pub struct ProcessorControls {
    pub preset_index: Arc<AtomicI32>,
    pub intensity_fixed: Arc<AtomicI32>,
    pub bypass: Arc<AtomicBool>,
    pub running: Arc<AtomicBool>,
    pub ai_mode: Arc<AtomicI32>,
    pub processing_time_us: Arc<std::sync::atomic::AtomicU64>,
    pub input_rms_bits: Arc<std::sync::atomic::AtomicU32>,
    pub output_rms_bits: Arc<std::sync::atomic::AtomicU32>,
    pub atten_lim_x10: Arc<AtomicI32>,       // atten_lim * 10
    pub pf_beta_x100: Arc<AtomicI32>,       // post_filter_beta * 100
    pub min_db_thresh_x10: Arc<AtomicI32>,  // min_db_thresh * 10
    pub max_erb_thresh_x10: Arc<AtomicI32>, // max_db_erb_thresh * 10
    pub max_df_thresh_x10: Arc<AtomicI32>,  // max_db_df_thresh * 10
    pub enhance_enabled: Arc<AtomicBool>,
    pub monitor_enabled: Arc<AtomicBool>,
    pub monitor_producer: Arc<Mutex<Option<super::ring_buffer::RbProducer>>>,
}

pub fn start_processor(
    mut input: RbConsumer,
    mut output: RbProducer,
    controls: ProcessorControls,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut chain = DspChain::new();
        let mut current_preset = 0i32;
        let mut current_intensity = 1.0f32;


        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));

        let df3_path = exe_dir.as_ref().and_then(|d| {
            let candidates = vec![
                d.join("models").join("deepfilter3.tar.gz"),
                d.join("..").join("..").join("..").join("models").join("deepfilter3.tar.gz"),
            ];
            candidates.into_iter().find(|p| p.exists())
        });

        let gtcrn_path = exe_dir.as_ref().and_then(|d| {
            let candidates = vec![
                d.join("models").join("gtcrn_simple.onnx"),
                d.join("..").join("..").join("..").join("models").join("gtcrn_simple.onnx"),
            ];
            candidates.into_iter().find(|p| p.exists())
        });

        let mut df3_denoiser: Option<AiDenoiser> = match &df3_path {
            Some(p) => AiDenoiser::new(p.to_str().unwrap()).ok(),
            None => None,
        };

        let mut gtcrn_denoiser: Option<GtcrnDenoiser> = match &gtcrn_path {
            Some(p) => GtcrnDenoiser::new(p.to_str().unwrap()).ok(),
            None => None,
        };

        let flashsr_path = exe_dir.as_ref().and_then(|d| {
            let candidates = vec![
                d.join("models").join("flashsr.onnx"),
                d.join("..").join("..").join("..").join("models").join("flashsr.onnx"),
            ];
            candidates.into_iter().find(|p| p.exists())
        });

        let mut flashsr: Option<FlashSR> = match &flashsr_path {
            Some(p) => FlashSR::new(p.to_str().unwrap()).ok(),
            None => None,
        };

        let mut chunk_buf: Vec<f32> = Vec::with_capacity(480);

        while controls.running.load(Ordering::Relaxed) {
            let new_preset = controls.preset_index.load(Ordering::Relaxed);
            let new_intensity =
                controls.intensity_fixed.load(Ordering::Relaxed) as f32 / 100.0;
            let bypass = controls.bypass.load(Ordering::Relaxed);
            let ai_mode = controls.ai_mode.load(Ordering::Relaxed);
            let mon_on = controls.monitor_enabled.load(Ordering::Relaxed);
            let enhance_on = controls.enhance_enabled.load(Ordering::Relaxed) && flashsr.is_some();
            if let Some(ref mut d) = df3_denoiser {
                d.set_atten_lim(controls.atten_lim_x10.load(Ordering::Relaxed) as f32 / 10.0);
                d.set_post_filter_beta(controls.pf_beta_x100.load(Ordering::Relaxed) as f32 / 100.0);
                d.set_min_db_thresh(controls.min_db_thresh_x10.load(Ordering::Relaxed) as f32 / 10.0);
                d.set_max_db_erb_thresh(controls.max_erb_thresh_x10.load(Ordering::Relaxed) as f32 / 10.0);
                d.set_max_db_df_thresh(controls.max_df_thresh_x10.load(Ordering::Relaxed) as f32 / 10.0);
            }

            if new_preset != current_preset
                || (new_intensity - current_intensity).abs() > 0.001
            {
                current_preset = new_preset;
                current_intensity = new_intensity;
                let idx = (current_preset as usize).min(PRESETS.len() - 1);
                chain.apply_preset(&PRESETS[idx], current_intensity);
            }

            // Overrun: discard oldest samples to stay low-latency.
            let input_len = input.occupied_len();
            if input_len > 2400 {
                let discard = input_len - 2400;
                for _ in 0..discard {
                    let _ = input.try_pop();
                }
            }

            let start = Instant::now();
            let mut processed = 0;
            let mut in_sum_sq = 0.0f32;
            let mut out_sum_sq = 0.0f32;

            match ai_mode {
                1 if df3_denoiser.is_some() => {
                    while let Some(sample) = input.try_pop() {
                        in_sum_sq += sample * sample;
                        if bypass {
                            out_sum_sq += sample * sample;
                            let _ = output.try_push(sample);
                            if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(sample); } } }
                        } else {
                            let hpf_out = chain.hpf.process(sample);
                            chunk_buf.push(hpf_out);

                            if chunk_buf.len() >= 480 {
                                match df3_denoiser.as_mut().unwrap().process(&chunk_buf) {
                                    Ok(denoised) => {
                                        for s in denoised {
                                            let out = chain.process_dsp_chain(s);
                                            out_sum_sq += out * out;
                                            let _ = output.try_push(out);
                        if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(out); } } }
                                            if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(out); } } }
                                        }
                                    }
                                    Err(_) => {
                                        for s in &chunk_buf {
                                            let out = chain.process_dsp_chain(*s);
                                            out_sum_sq += out * out;
                                            let _ = output.try_push(out);
                        if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(out); } } }
                                            if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(out); } } }
                                        }
                                    }
                                }
                                chunk_buf.clear();
                            }
                        }
                        processed += 1;
                        if processed >= 960 { break; }
                    }
                }
                2 if gtcrn_denoiser.is_some() => {
                    while let Some(sample) = input.try_pop() {
                        in_sum_sq += sample * sample;
                        if bypass {
                            out_sum_sq += sample * sample;
                            let _ = output.try_push(sample);
                            if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(sample); } } }
                        } else {
                            let hpf_out = chain.hpf.process(sample);
                            chunk_buf.push(hpf_out);

                            if chunk_buf.len() >= 768 {
                                match gtcrn_denoiser.as_mut().unwrap().process(&chunk_buf) {
                                    Ok(denoised) => {
                                        for s in denoised {
                                            let out = chain.process_dsp_chain(s);
                                            out_sum_sq += out * out;
                                            let _ = output.try_push(out);
                        if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(out); } } }
                                            if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(out); } } }
                                        }
                                    }
                                    Err(_) => {
                                        for s in &chunk_buf {
                                            let out = chain.process_dsp_chain(*s);
                                            out_sum_sq += out * out;
                                            let _ = output.try_push(out);
                        if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(out); } } }
                                            if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(out); } } }
                                        }
                                    }
                                }
                                chunk_buf.clear();
                            }
                        }
                        processed += 1;
                        if processed >= 960 { break;
                        }
                    }
                }
                _ => {
                    while let Some(sample) = input.try_pop() {
                        in_sum_sq += sample * sample;
                        let out = if bypass { sample } else { chain.process_sample(sample) };
                        out_sum_sq += out * out;
                        let _ = output.try_push(out);
                        if mon_on { if let Ok(mut m) = controls.monitor_producer.lock() { if let Some(ref mut mp) = *m { let _ = mp.try_push(out); } } }
                        processed += 1;
                        if processed >= 512 { break; }
                    }
                }
            }

            controls.processing_time_us.store(start.elapsed().as_micros() as u64, Ordering::Relaxed);

            if processed > 0 {
                let in_rms = (in_sum_sq / processed as f32).sqrt();
                let out_rms = (out_sum_sq / processed as f32).sqrt();
                controls.input_rms_bits.store(in_rms.to_bits(), Ordering::Relaxed);
                controls.output_rms_bits.store(out_rms.to_bits(), Ordering::Relaxed);
            }

            if processed == 0 {
                thread::sleep(std::time::Duration::from_micros(100));
            }
        }
    })
}
