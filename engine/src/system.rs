//! The computer's real sound devices, through `cpal`.

use std::str::FromStr;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};

use crate::{CaptureFn, DefaultMics, Device, Devices, PlaybackFn, Stream};

pub struct SystemDevices;

struct Playing {
    _stream: cpal::Stream,
}

impl Stream for Playing {}

fn list(devices: Result<impl Iterator<Item = cpal::Device>, cpal::Error>) -> Vec<Device> {
    devices
        .into_iter()
        .flatten()
        .filter_map(|d| {
            Some(Device {
                id: d.id().ok()?.to_string(),
                name: d.description().ok()?.name().to_owned(),
            })
        })
        .collect()
}

fn find(id: &str) -> Result<cpal::Device, String> {
    let id = cpal::DeviceId::from_str(id).map_err(text)?;
    cpal::default_host()
        .device_by_id(&id)
        .ok_or_else(|| "The device is not connected".to_owned())
}

fn text(error: cpal::Error) -> String {
    error.to_string()
}

impl Devices for SystemDevices {
    #[cfg(windows)]
    fn default_mics(&self) -> DefaultMics {
        crate::windows_mics::get()
    }

    #[cfg(windows)]
    fn set_default_mics(&self, mics: &DefaultMics) -> Result<(), String> {
        crate::windows_mics::set(mics)
    }

    // The default microphone is only taken over on Windows.
    #[cfg(not(windows))]
    fn default_mics(&self) -> DefaultMics {
        DefaultMics::default()
    }

    #[cfg(not(windows))]
    fn set_default_mics(&self, _: &DefaultMics) -> Result<(), String> {
        Ok(())
    }

    fn inputs(&self) -> Vec<Device> {
        list(cpal::default_host().input_devices())
    }

    fn outputs(&self) -> Vec<Device> {
        list(cpal::default_host().output_devices())
    }

    fn input_rate(&self, id: &str) -> Result<u32, String> {
        Ok(find(id)?
            .default_input_config()
            .map_err(text)?
            .sample_rate())
    }

    fn capture(&self, id: &str, on_audio: CaptureFn) -> Result<Box<dyn Stream>, String> {
        let device = find(id)?;
        let config = device.default_input_config().map_err(text)?;
        let format = config.sample_format();
        let stream = match format {
            SampleFormat::F32 => input::<f32>(&device, config.config(), on_audio),
            SampleFormat::I16 => input::<i16>(&device, config.config(), on_audio),
            SampleFormat::I32 => input::<i32>(&device, config.config(), on_audio),
            other => return Err(format!("Unsupported microphone format {other}")),
        }?;
        stream.play().map_err(text)?;
        Ok(Box::new(Playing { _stream: stream }))
    }

    fn playback(&self, id: &str, rate: u32, fill: PlaybackFn) -> Result<Box<dyn Stream>, String> {
        let device = find(id)?;
        let supported = device.default_output_config().map_err(text)?;
        let format = supported.sample_format();
        let mut config = supported.config();
        config.sample_rate = rate;
        let stream = match format {
            SampleFormat::F32 => output::<f32>(&device, config, fill),
            SampleFormat::I16 => output::<i16>(&device, config, fill),
            SampleFormat::I32 => output::<i32>(&device, config, fill),
            other => return Err(format!("Unsupported output format {other}")),
        }?;
        stream.play().map_err(text)?;
        Ok(Box::new(Playing { _stream: stream }))
    }
}

fn input<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut on_audio: CaptureFn,
) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let mut samples = Vec::new();
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                samples.clear();
                samples.extend(data.iter().map(|&s| f32::from_sample(s)));
                on_audio(&samples, channels);
            },
            |error| eprintln!("microphone stream: {error}"),
            None,
        )
        .map_err(text)
}

fn output<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut fill: PlaybackFn,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let mut samples = Vec::new();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &cpal::OutputCallbackInfo| {
                samples.resize(data.len(), 0.0);
                fill(&mut samples, channels);
                for (out, &s) in data.iter_mut().zip(&samples) {
                    *out = T::from_sample(s);
                }
            },
            |error| eprintln!("output stream: {error}"),
            None,
        )
        .map_err(text)
}
