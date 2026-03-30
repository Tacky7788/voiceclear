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

    const APP_SR: f64 = 48000.0;
    let ratio = device_sr as f64 / APP_SR; // e.g. 2.0 for 96kHz

    let config = default_config.config();
    let mut cons = consumer;

    // Linear interpolation resampler (Codex-reviewed)
    // Uses curr + next pair, interpolating curr..next at frac
    let mut curr: f32 = 0.0;
    let mut next: f32 = 0.0;
    let mut phase: f64 = 0.0;
    let mut initialized = false;

    let stream = device.build_output_stream(
        &config,
        move |data: &mut [f32], _: &_| {
            if !initialized {
                curr = cons.try_pop().unwrap_or(0.0);
                next = cons.try_pop().unwrap_or(curr);
                initialized = true;
            }

            for chunk in data.chunks_mut(channels) {
                let frac = phase.fract() as f32;
                let out = curr * (1.0 - frac) + next * frac;

                for ch in chunk.iter_mut() {
                    *ch = out;
                }

                phase += 1.0 / ratio;
                while phase >= 1.0 {
                    phase -= 1.0;
                    curr = next;
                    next = cons.try_pop().unwrap_or(curr);
                }
            }
        },
        |err| eprintln!("[playback] error: {}", err),
        None,
    )?;

    stream.play()?;
    Ok(PlaybackStream { _stream: stream })
}
