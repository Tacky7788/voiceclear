use anyhow::{anyhow, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Device, Stream,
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
    let device_sr = default_config.sample_rate().0;
    let channels = default_config.channels() as usize;

    eprintln!("[playback] Device: sr={}, ch={}", device_sr, channels);

    // Internal app runs at 48kHz
    const APP_SR: u32 = 48000;
    let ratio = device_sr as f64 / APP_SR as f64; // e.g. 96000/48000 = 2.0

    let config = default_config.config();
    let mut cons = consumer;

    // Linear interpolation resampler state
    let mut resample_pos: f64 = 0.0;
    let mut prev_sample: f32 = 0.0;
    let mut curr_sample: f32 = 0.0;
    let mut need_next = true;

    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _: &_| {
            for chunk in data.chunks_mut(channels) {
                // Linear interpolation resampler
                if need_next {
                    prev_sample = curr_sample;
                    curr_sample = cons.try_pop().unwrap_or(prev_sample);
                    need_next = false;
                }

                let frac = resample_pos.fract() as f32;
                let out = prev_sample * (1.0 - frac) + curr_sample * frac;

                // Write to all channels
                for ch in chunk.iter_mut() {
                    *ch = out;
                }

                resample_pos += 1.0 / ratio;
                if resample_pos >= 1.0 {
                    resample_pos -= 1.0;
                    need_next = true;
                }
            }
        },
        |err| eprintln!("[playback] error: {}", err),
        None,
    )?;

    stream.play()?;
    Ok(PlaybackStream { _stream: stream })
}
