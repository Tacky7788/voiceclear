use anyhow::{anyhow, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Stream, StreamConfig,
};
use ringbuf::traits::Producer;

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
    Ok(devices.filter_map(|d| d.name().ok()).collect())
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

    // Check if preferred config works
    let preferred_config = StreamConfig {
        channels: 1,
        sample_rate: cpal::SampleRate(48000),
        buffer_size: cpal::BufferSize::Fixed(480),
    };

    let use_preferred = device.build_input_stream(
        &preferred_config,
        |_: &[f32], _: &_| {},
        |_| {},
        None,
    ).is_ok();

    if use_preferred {
        let mut prod = producer;
        let stream = device.build_input_stream(
            &preferred_config,
            move |data: &[f32], _: &_| {
                for &sample in data {
                    let _ = prod.try_push(sample.clamp(-1.0, 1.0));
                }
            },
            |err| eprintln!("[capture] error: {}", err),
            None,
        )?;
        stream.play()?;
        Ok(CaptureStream { _stream: SendStream(stream) })
    } else {
        let default_config = device.default_input_config()?;
        let channels = default_config.channels() as usize;
        let mut prod = producer;
        let stream = device.build_input_stream(
            &default_config.config(),
            move |data: &[f32], _: &_| {
                if channels == 1 {
                    for &sample in data {
                        let _ = prod.try_push(sample.clamp(-1.0, 1.0));
                    }
                } else {
                    for chunk in data.chunks(channels) {
                        let mono = (chunk.iter().sum::<f32>() / channels as f32).clamp(-1.0, 1.0);
                        let _ = prod.try_push(mono);
                    }
                }
            },
            |err| eprintln!("[capture] fallback error: {}", err),
            None,
        )?;
        stream.play()?;
        Ok(CaptureStream { _stream: SendStream(stream) })
    }
}
