use std::sync::{
    atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
    Arc, Mutex,
};
use std::thread::JoinHandle;

use anyhow::Result;
use tauri::State;

use cpal::traits::HostTrait;
use crate::audio::{
    capture::{self, CaptureStream},
    playback::{self, PlaybackStream},
    processor::{self, ProcessorControls},
    ring_buffer::{make_ring_buffer, RbProducer},
};

const RING_BUFFER_SIZE: usize = 48000; // 1 second buffer at 48kHz

pub(crate) struct ActivePipeline {
    _capture: CaptureStream,
    _playback: PlaybackStream,
    _monitor: Option<PlaybackStream>,
    processor_handle: Option<JoinHandle<()>>,
    controls: ProcessorControls,
}

pub struct AudioPipelineState(pub Mutex<Option<ActivePipeline>>);

impl Default for AudioPipelineState {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

// cpal::Stream contains raw pointers internally but is safe to use across threads
// when properly synchronized (which Mutex provides)
unsafe impl Send for AudioPipelineState {}
unsafe impl Sync for AudioPipelineState {}
unsafe impl Send for ActivePipeline {}

#[tauri::command]
pub fn list_input_devices() -> Result<Vec<String>, String> {
    capture::list_input_devices().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_output_devices() -> Result<Vec<String>, String> {
    playback::list_output_devices().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn start_processing(
    state: State<AudioPipelineState>,
    input_device: Option<String>,
    output_device: Option<String>,
) -> Result<(), String> {
    let mut guard = state.0.lock().unwrap();
    if guard.is_some() {
        return Err("Already running".into());
    }

    let preset_index = Arc::new(AtomicI32::new(0));
    let intensity_fixed = Arc::new(AtomicI32::new(100));
    let bypass = Arc::new(AtomicBool::new(false));
    let running = Arc::new(AtomicBool::new(true));
    let ai_mode = Arc::new(AtomicI32::new(0));
    let processing_time_us = Arc::new(AtomicU64::new(0));
    let input_rms_bits = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let output_rms_bits = Arc::new(std::sync::atomic::AtomicU32::new(0));
    let atten_lim_x10 = Arc::new(AtomicI32::new(250));
    let pf_beta_x100 = Arc::new(AtomicI32::new(2));       // 0.02
    let min_db_thresh_x10 = Arc::new(AtomicI32::new(-100)); // -10.0
    let max_erb_thresh_x10 = Arc::new(AtomicI32::new(300)); // 30.0
    let max_df_thresh_x10 = Arc::new(AtomicI32::new(200));  // 20.0
    let enhance_enabled = Arc::new(AtomicBool::new(false));
    let comfort_noise_enabled = Arc::new(AtomicBool::new(false));
    let output_gain_x10 = Arc::new(AtomicI32::new(10));
    let calibration: Arc<std::sync::Mutex<Option<crate::audio::calibration::CalibrationProfile>>> = Arc::new(std::sync::Mutex::new(None));
    let monitor_enabled = Arc::new(AtomicBool::new(false));
    let monitor_producer: Arc<std::sync::Mutex<Option<RbProducer>>> = Arc::new(std::sync::Mutex::new(None));

    let controls = ProcessorControls {
        preset_index: Arc::clone(&preset_index),
        intensity_fixed: Arc::clone(&intensity_fixed),
        bypass: Arc::clone(&bypass),
        running: Arc::clone(&running),
        ai_mode: Arc::clone(&ai_mode),
        processing_time_us: Arc::clone(&processing_time_us),
        input_rms_bits: Arc::clone(&input_rms_bits),
        output_rms_bits: Arc::clone(&output_rms_bits),
        atten_lim_x10: Arc::clone(&atten_lim_x10),
        pf_beta_x100: Arc::clone(&pf_beta_x100),
        min_db_thresh_x10: Arc::clone(&min_db_thresh_x10),
        max_erb_thresh_x10: Arc::clone(&max_erb_thresh_x10),
        max_df_thresh_x10: Arc::clone(&max_df_thresh_x10),
        enhance_enabled: Arc::clone(&enhance_enabled),
        comfort_noise_enabled: Arc::clone(&comfort_noise_enabled),
        output_gain_x10: Arc::clone(&output_gain_x10),
        calibration: Arc::clone(&calibration),
        monitor_enabled: Arc::clone(&monitor_enabled),
        monitor_producer: Arc::clone(&monitor_producer),
    };

    let (cap_prod, proc_cons) = make_ring_buffer(RING_BUFFER_SIZE);
    let (proc_prod, play_cons) = make_ring_buffer(RING_BUFFER_SIZE);

    let capture = capture::start_capture(input_device.as_deref(), cap_prod)
        .map_err(|e| e.to_string())?;

    let out_device = if let Some(name) = output_device.as_deref() {
        playback::find_device_by_name(name).map_err(|e| e.to_string())?
    } else {
        playback::find_cable_device().map_err(|e| e.to_string())?
    };
    let pb = playback::start_playback(out_device, play_cons).map_err(|e| e.to_string())?;


    let handle = processor::start_processor(proc_cons, proc_prod, controls);

    *guard = Some(ActivePipeline {
        _capture: capture,
        _playback: pb,
        _monitor: None,
        processor_handle: Some(handle),
        controls: ProcessorControls {
            preset_index,
            intensity_fixed,
            bypass,
            running,
            ai_mode,
            processing_time_us,
            input_rms_bits,
            output_rms_bits,
            atten_lim_x10,
            pf_beta_x100,
            min_db_thresh_x10,
            max_erb_thresh_x10,
            max_df_thresh_x10,
            enhance_enabled,
            comfort_noise_enabled,
            output_gain_x10,
            calibration,
            monitor_enabled,
            monitor_producer,
        },
    });

    Ok(())
}

#[tauri::command]
pub fn stop_processing(state: State<AudioPipelineState>) -> Result<(), String> {
    let mut guard = state.0.lock().unwrap();
    if let Some(pipeline) = guard.take() {
        pipeline.controls.running.store(false, Ordering::Relaxed);
        if let Some(handle) = pipeline.processor_handle {
            let _ = handle.join();
        }
    }
    Ok(())
}

#[tauri::command]
pub fn set_preset(state: State<AudioPipelineState>, index: i32) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        pipeline.controls.preset_index.store(index, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn set_intensity(state: State<AudioPipelineState>, intensity: i32) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        pipeline.controls.intensity_fixed.store(intensity, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn set_ai_mode(state: State<AudioPipelineState>, mode: i32) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        pipeline.controls.ai_mode.store(mode, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn set_bypass(state: State<AudioPipelineState>, bypass: bool) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        pipeline.controls.bypass.store(bypass, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn set_df3_params(
    state: State<AudioPipelineState>,
    atten_lim: i32,
    pf_beta: i32,
    min_thresh: i32,
    max_erb: i32,
    max_df: i32,
) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        pipeline.controls.atten_lim_x10.store(atten_lim, Ordering::Relaxed);
        pipeline.controls.pf_beta_x100.store(pf_beta, Ordering::Relaxed);
        pipeline.controls.min_db_thresh_x10.store(min_thresh, Ordering::Relaxed);
        pipeline.controls.max_erb_thresh_x10.store(max_erb, Ordering::Relaxed);
        pipeline.controls.max_df_thresh_x10.store(max_df, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn set_output_gain(state: State<AudioPipelineState>, value: i32) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        pipeline.controls.output_gain_x10.store(value, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn set_comfort_noise(state: State<AudioPipelineState>, enabled: bool) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        pipeline.controls.comfort_noise_enabled.store(enabled, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn set_enhance(state: State<AudioPipelineState>, enabled: bool) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        pipeline.controls.enhance_enabled.store(enabled, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn set_monitor(state: State<AudioPipelineState>, enabled: bool) -> Result<(), String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        pipeline.controls.monitor_enabled.store(enabled, Ordering::Relaxed);
        if enabled {
            // Create monitor ring buffer + playback on default output
            let (mon_prod, mon_cons) = make_ring_buffer(RING_BUFFER_SIZE);
            let host = cpal::default_host();
            if let Some(device) = host.default_output_device() {
                if let Ok(pb) = playback::start_playback(device, mon_cons) {
                    *pipeline.controls.monitor_producer.lock().unwrap() = Some(mon_prod);
                    // Store playback handle... for now just leak it (stays alive)
                    std::mem::forget(pb);
                }
            }
        } else {
            *pipeline.controls.monitor_producer.lock().unwrap() = None;
        }
    }
    Ok(())
}

/// Calibrate voice: record for `duration_secs`, analyze, return profile
#[tauri::command]
pub fn calibrate_voice(state: State<AudioPipelineState>, duration_secs: u32) -> Result<crate::audio::calibration::CalibrationProfile, String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::sync::{Arc, Mutex as StdMutex};

    let host = cpal::default_host();
    let device = host.default_input_device().ok_or("No input device")?;
    let config = device.default_input_config().map_err(|e| e.to_string())?;
    let channels = config.channels() as usize;

    let samples: Arc<StdMutex<Vec<f32>>> = Arc::new(StdMutex::new(Vec::new()));
    let samples_clone = Arc::clone(&samples);

    let stream = device.build_input_stream(
        &config.config(),
        move |data: &[f32], _: &_| {
            if let Ok(mut s) = samples_clone.lock() {
                if channels == 1 {
                    s.extend_from_slice(data);
                } else {
                    for chunk in data.chunks(channels) {
                        s.push(chunk.iter().sum::<f32>() / channels as f32);
                    }
                }
            }
        },
        |_| {},
        None,
    ).map_err(|e| e.to_string())?;

    stream.play().map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_secs(duration_secs as u64));
    drop(stream);

    let data = samples.lock().unwrap().clone();
    let profile = crate::audio::calibration::analyze_voice(&data).map_err(|e| e.to_string())?;

    // Apply calibration to processor
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        *pipeline.controls.calibration.lock().unwrap() = Some(profile.clone());
    }

    Ok(profile)
}

#[derive(serde::Serialize)]
pub struct AudioStats {
    pub processing_time_us: u64,
    pub input_rms: f32,
    pub output_rms: f32,
}

#[tauri::command]
pub fn get_stats(state: State<AudioPipelineState>) -> Result<AudioStats, String> {
    let guard = state.0.lock().unwrap();
    if let Some(pipeline) = &*guard {
        Ok(AudioStats {
            processing_time_us: pipeline.controls.processing_time_us.load(Ordering::Relaxed),
            input_rms: f32::from_bits(pipeline.controls.input_rms_bits.load(Ordering::Relaxed)),
            output_rms: f32::from_bits(pipeline.controls.output_rms_bits.load(Ordering::Relaxed)),
        })
    } else {
        Ok(AudioStats { processing_time_us: 0, input_rms: 0.0, output_rms: 0.0 })
    }
}
