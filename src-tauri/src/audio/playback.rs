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
    let default_config = device.default_output_config()?;
    let default_sr = default_config.sample_rate().0;
    let default_ch = default_config.channels() as usize;

    // Use device default format — but handle high channel counts properly
    let sr = default_sr;
    let channels = default_ch;

    let config = StreamConfig {
        channels: channels as u16,
        sample_rate: cpal::SampleRate(sr),
        buffer_size: cpal::BufferSize::Default,
    };

    eprintln!("[playback] Using: sr={}, ch={} (device default: sr={}, ch={})", sr, channels, default_sr, default_ch);

    // If device runs at 96kHz but our data is 48kHz, duplicate each sample
    let upsample = if sr == 96000 { 2 } else { 1 };

    let mut cons = consumer;
    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _: &_| {
            // frames = total_samples / channels
            // each frame, pop 1 mono sample (every `upsample` frames)
            let mut frame_count = 0;
            let mut current_sample = 0.0f32;
            for chunk in data.chunks_mut(channels) {
                if frame_count % upsample == 0 {
                    current_sample = cons.try_pop().unwrap_or(0.0);
                }
                for ch in chunk.iter_mut() {
                    *ch = current_sample;
                }
                frame_count += 1;
            }
        },
        |err| eprintln!("[playback] error: {}", err),
        None,
    )?;

    stream.play()?;
    Ok(PlaybackStream { _stream: stream })
}
