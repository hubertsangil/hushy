//! The computer's real sound devices, through `cpal`.

use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, Sample, SampleFormat, SizedSample, StreamConfig};

use crate::{CaptureFn, DefaultMics, Device, Devices, PlaybackFn, Stream};

pub struct SystemDevices;

struct Playing {
    _stream: cpal::Stream,
    failed: Arc<AtomicBool>,
}

impl Stream for Playing {
    fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}

/// Notes the errors that end a stream.
fn on_error(name: &'static str, failed: Arc<AtomicBool>) -> impl FnMut(cpal::Error) + Send {
    move |error| {
        eprintln!("{name} stream: {error}");
        // The others are glitches the stream carries on through.
        if !matches!(
            error.kind(),
            ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
        ) {
            failed.store(true, Ordering::Relaxed);
        }
    }
}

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

/// Windows names a Bluetooth headset's microphone "... Hands-Free ...".
pub(crate) fn hands_free_name(name: &str) -> bool {
    name.to_lowercase().contains("hands-free")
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

    #[cfg(windows)]
    fn hands_free(&self, id: &str) -> bool {
        crate::windows_mics::hands_free(id)
    }

    #[cfg(windows)]
    fn equalizer_apo(&self) -> bool {
        crate::windows_mics::equalizer_apo()
    }

    // macOS has no Equalizer APO, and the warning goes by the name there.
    #[cfg(not(windows))]
    fn hands_free(&self, id: &str) -> bool {
        let name = find(id).ok().and_then(|d| Some(d.description().ok()?.name().to_owned()));
        name.is_some_and(|name| hands_free_name(&name))
    }

    #[cfg(not(windows))]
    fn equalizer_apo(&self) -> bool {
        false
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

    fn default_output(&self) -> Option<String> {
        let device = cpal::default_host().default_output_device()?;
        Some(device.id().ok()?.to_string())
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
        let failed = Arc::<AtomicBool>::default();
        let error = on_error("microphone", failed.clone());
        let stream = match format {
            SampleFormat::F32 => input::<f32>(&device, config.config(), on_audio, error),
            SampleFormat::I16 => input::<i16>(&device, config.config(), on_audio, error),
            SampleFormat::I32 => input::<i32>(&device, config.config(), on_audio, error),
            other => return Err(format!("Unsupported microphone format {other}")),
        }?;
        stream.play().map_err(text)?;
        Ok(Box::new(Playing {
            _stream: stream,
            failed,
        }))
    }

    fn playback(&self, id: &str, rate: u32, fill: PlaybackFn) -> Result<Box<dyn Stream>, String> {
        let device = find(id)?;
        let supported = device.default_output_config().map_err(text)?;
        let format = supported.sample_format();
        let mut config = supported.config();
        config.sample_rate = rate;
        let failed = Arc::<AtomicBool>::default();
        let error = on_error("output", failed.clone());
        let stream = match format {
            SampleFormat::F32 => output::<f32>(&device, config, fill, error),
            SampleFormat::I16 => output::<i16>(&device, config, fill, error),
            SampleFormat::I32 => output::<i32>(&device, config, fill, error),
            other => return Err(format!("Unsupported output format {other}")),
        }?;
        stream.play().map_err(text)?;
        Ok(Box::new(Playing {
            _stream: stream,
            failed,
        }))
    }
}

fn input<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut on_audio: CaptureFn,
    on_error: impl FnMut(cpal::Error) + Send + 'static,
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
            on_error,
            None,
        )
        .map_err(text)
}

fn output<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mut fill: PlaybackFn,
    on_error: impl FnMut(cpal::Error) + Send + 'static,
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
            on_error,
            None,
        )
        .map_err(text)
}
