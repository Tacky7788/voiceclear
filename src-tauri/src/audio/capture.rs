use anyhow::{anyhow, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Stream, StreamConfig,
};
use ringbuf::traits::Producer;
use std::sync::{Arc, Mutex};

use super::ring_buffer::RbProducer;

#[allow(dead_code)]
struct SendStream(Stream);
unsafe impl Send for SendStream {}
unsafe impl Sync for SendStream {}

pub struct CaptureStream {
    _stream: SendStream,
}

pub fn list_input_devices() -> Result<Vec<String>> {
    let host = cpal::default_host();
    let devices = host.input_devices()?;
    Ok(devices
        .filter_map(|d| d.name().ok())
        .collect())
}

pub fn start_capture(device_name: Option<&str>, producer: RbProducer) -> Result<CaptureStream> {
    let host = cpal::default_host();

    let device = if let Some(name) = device_name {
        host.input_devices()?
            .find(|d| d.name().map(|n| n == name).unwrap_or(false))
            .ok_or_else(|| anyhow!("Input device not found: {}", name))?
    } else {
        host.default_input_device()
            .ok_or_else(|| anyhow!("No default input device"))?
    };

    // Wrap producer in Arc<Mutex> so it can be shared across both stream build attempts.
    let producer = Arc::new(Mutex::new(producer));

    let preferred_config = StreamConfig {
        channels: 1,
        sample_rate: cpal::SampleRate(48000),
        buffer_size: cpal::BufferSize::Fixed(480),
    };

    let prod_clone = Arc::clone(&producer);
    let stream_result = device.build_input_stream(
        &preferred_config,
        move |data: &[f32], _: &_| {
            if let Ok(mut p) = prod_clone.lock() {
                for &sample in data {
                    let _ = p.try_push(sample.clamp(-1.0, 1.0));
                }
            }
        },
        |err| eprintln!("[capture] stream error: {}", err),
        None,
    );

    let log_path = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("voiceclear.log")))
        .unwrap_or_else(|| std::path::PathBuf::from("voiceclear.log"));
    let log = |msg: &str| {
        let _ = std::fs::OpenOptions::new()
            .create(true).append(true)
            .open(&log_path)
            .and_then(|mut f| { use std::io::Write; writeln!(f, "{}", msg) });
    };

    let stream = match stream_result {
        Ok(s) => {
            log("[capture] OK: 48kHz/mono/480");
            s
        }
        Err(e) => {
            let default_config = device.default_input_config()?;
            log(&format!("[capture] 48kHz failed: {}. Fallback: sr={}, ch={}", e, default_config.sample_rate().0, default_config.channels()));
            let prod_clone2 = Arc::clone(&producer);
            let channels = default_config.channels() as usize;
            device.build_input_stream(
                &default_config.config(),
                move |data: &[f32], _: &_| {
                    if let Ok(mut p) = prod_clone2.lock() {
                        if channels == 1 {
                            for &sample in data {
                                let sample = sample.clamp(-1.0, 1.0); // prevent input clipping
                                let _ = p.try_push(sample);
                            }
                        } else {
                            // Stereo -> Mono: average L and R channels
                            for chunk in data.chunks(channels) {
                                let mono = (chunk.iter().sum::<f32>() / channels as f32).clamp(-1.0, 1.0);
                                let _ = p.try_push(mono);
                            }
                        }
                    }
                },
                |err| eprintln!("[capture] stream error (fallback): {}", err),
                None,
            )?
        }
    };

    stream.play()?;

    Ok(CaptureStream { _stream: SendStream(stream) })
}
