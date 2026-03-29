use anyhow::{anyhow, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, Stream, StreamConfig,
};
use ringbuf::traits::Consumer;
use std::sync::{Arc, Mutex};

use super::ring_buffer::RbConsumer;

pub struct PlaybackStream {
    _stream: Stream,
}

pub fn list_output_devices() -> Result<Vec<String>> {
    let host = cpal::default_host();
    let devices = host.output_devices()?;
    Ok(devices
        .filter_map(|d| d.name().ok())
        .collect())
}

pub fn find_device_by_name(name: &str) -> Result<Device> {
    let host = cpal::default_host();
    let device = host
        .output_devices()?
        .find(|d| d.name().map(|n| n == name).unwrap_or(false))
        .ok_or_else(|| anyhow!("Output device not found: {}", name))?;
    Ok(device)
}

pub fn find_cable_device() -> Result<Device> {
    let host = cpal::default_host();
    let device = host
        .output_devices()?
        .find(|d| {
            d.name()
                .map(|n| n.contains("CABLE Input"))
                .unwrap_or(false)
        })
        .ok_or_else(|| anyhow!("VB-CABLE not found. Install VB-Audio Virtual Cable."))?;
    Ok(device)
}

pub fn start_playback(device: Device, consumer: RbConsumer) -> Result<PlaybackStream> {
    let consumer = Arc::new(Mutex::new(consumer));

    let preferred_config = StreamConfig {
        channels: 1,
        sample_rate: cpal::SampleRate(48000),
        buffer_size: cpal::BufferSize::Fixed(480),
    };

    let cons_clone = Arc::clone(&consumer);
    let stream_result = device.build_output_stream(
        &preferred_config,
        move |data: &mut [f32], _: &_| {
            if let Ok(mut c) = cons_clone.lock() {
                for sample in data.iter_mut() {
                    *sample = c.try_pop().unwrap_or(0.0);
                }
            }
        },
        |err| eprintln!("[playback] stream error: {}", err),
        None,
    );

    let stream = match stream_result {
        Ok(s) => s,
        Err(_) => {
            let default_config = device.default_output_config()?;
            let channels = default_config.channels() as usize;
            let cons_clone2 = Arc::clone(&consumer);
            device.build_output_stream(
                &default_config.config(),
                move |data: &mut [f32], _: &_| {
                    if let Ok(mut c) = cons_clone2.lock() {
                        if channels == 1 {
                            for sample in data.iter_mut() {
                                *sample = c.try_pop().unwrap_or(0.0);
                            }
                        } else {
                            // Mono -> Stereo: duplicate each sample to all channels
                            for chunk in data.chunks_mut(channels) {
                                let mono = c.try_pop().unwrap_or(0.0);
                                for ch in chunk.iter_mut() {
                                    *ch = mono;
                                }
                            }
                        }
                    }
                },
                |err| eprintln!("[playback] stream error (fallback): {}", err),
                None,
            )?
        }
    };

    stream.play()?;

    Ok(PlaybackStream { _stream: stream })
}
