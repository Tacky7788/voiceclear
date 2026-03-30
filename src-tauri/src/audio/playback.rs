use anyhow::{anyhow, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, Stream, StreamConfig,
};
use ringbuf::traits::Consumer;

use super::ring_buffer::RbConsumer;

pub struct PlaybackStream {
    _stream: Stream,
}

pub fn list_output_devices() -> Result<Vec<String>> {
    let host = cpal::default_host();
    let devices = host.output_devices()?;
    Ok(devices.filter_map(|d| d.name().ok()).collect())
}

pub fn find_device_by_name(name: &str) -> Result<Device> {
    let host = cpal::default_host();
    host.output_devices()?
        .find(|d| d.name().map(|n| n == name).unwrap_or(false))
        .ok_or_else(|| anyhow!("Output device not found: {}", name))
}

pub fn find_cable_device() -> Result<Device> {
    let host = cpal::default_host();
    host.output_devices()?
        .find(|d| d.name().map(|n| n.contains("CABLE Input")).unwrap_or(false))
        .ok_or_else(|| anyhow!("VB-CABLE not found"))
}

pub fn start_playback(device: Device, consumer: RbConsumer) -> Result<PlaybackStream> {
    let preferred_config = StreamConfig {
        channels: 1,
        sample_rate: cpal::SampleRate(48000),
        buffer_size: cpal::BufferSize::Fixed(480),
    };

    // Check preferred
    let use_preferred = device.build_output_stream(
        &preferred_config,
        |_: &mut [f32], _: &_| {},
        |_| {},
        None,
    ).is_ok();

    if use_preferred {
        let mut cons = consumer;
        let stream = device.build_output_stream(
            &preferred_config,
            move |data: &mut [f32], _: &_| {
                for sample in data.iter_mut() {
                    *sample = cons.try_pop().unwrap_or(0.0);
                }
            },
            |err| eprintln!("[playback] error: {}", err),
            None,
        )?;
        stream.play()?;
        Ok(PlaybackStream { _stream: stream })
    } else {
        let default_config = device.default_output_config()?;
        let channels = default_config.channels() as usize;
        let mut cons = consumer;
        let stream = device.build_output_stream(
            &default_config.config(),
            move |data: &mut [f32], _: &_| {
                if channels == 1 {
                    for sample in data.iter_mut() {
                        *sample = cons.try_pop().unwrap_or(0.0);
                    }
                } else {
                    for chunk in data.chunks_mut(channels) {
                        let mono = cons.try_pop().unwrap_or(0.0);
                        for ch in chunk.iter_mut() {
                            *ch = mono;
                        }
                    }
                }
            },
            |err| eprintln!("[playback] fallback error: {}", err),
            None,
        )?;
        stream.play()?;
        Ok(PlaybackStream { _stream: stream })
    }
}
