//! Measures the delay Hushy adds between the microphone and the apps that
//! listen to the virtual cable. Needs VB-CABLE (or BlackHole) installed.
//!
//! `cargo run --release -p hushy-engine --example latency -- "<microphone>"`, then
//! talk for five seconds. The microphone is matched by part of its name.
//! Other cables: pass the end Hushy plays into and the end apps record from
//! as the second and third arguments.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, StreamInstant};
use hushy_engine::{Command, Device, Devices, Engine, Status, SystemDevices};

const SECONDS: u64 = 5;
/// Longest delay looked for.
const MAX_MS: usize = 250;

/// Blocks of mono audio, each with when its first sample was captured.
type Recording = Arc<Mutex<Vec<(StreamInstant, Vec<f32>)>>>;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mic_name = args.first().ok_or("Name the microphone, e.g. \"USB\"")?;
    let play_name = args.get(1).map_or("CABLE Input", String::as_str);
    let record_name = args.get(2).map_or("CABLE Output", String::as_str);

    let devices = SystemDevices;
    let mic = pick(&devices.inputs(), mic_name)?;
    let cable_in = pick(&devices.outputs(), play_name)?;
    let cable_out = pick(&devices.inputs(), record_name)?;

    let settings = std::env::temp_dir().join("hushy-latency");
    let mut running = Running(Engine::new(SystemDevices, &settings));
    let engine = &mut running.0;
    engine.send(Command::SelectInput(mic.id.clone()));
    engine.send(Command::SelectOutput(cable_in.id.clone()));
    engine.send(Command::SetNoise(true));
    let state = engine.state();
    if state.status != Status::Running {
        return Err(format!("Hushy did not start: {:?}", state.warning));
    }

    let (said, said_rate, _said_stream) = record(&mic.id)?;
    let (heard, heard_rate, _heard_stream) = record(&cable_out.id)?;
    if said_rate != heard_rate {
        return Err(format!(
            "{said_rate} Hz and {heard_rate} Hz: the rates must match"
        ));
    }
    println!(
        "Talk now, {SECONDS} s: {} -> Hushy -> {}",
        mic.name, cable_out.name
    );
    std::thread::sleep(Duration::from_secs(SECONDS));
    let estimate = engine.meters().latency_ms;
    drop(running);

    let said = said.lock().unwrap().clone();
    let heard = heard.lock().unwrap().clone();
    let start = said[0].0.min(heard[0].0);
    let said = timeline(&said, start, said_rate);
    let heard = timeline(&heard, start, said_rate);
    if heard.iter().all(|&s| s.abs() < 1e-4) {
        return Err(format!(
            "Nothing reached {}: is the cable working?",
            cable_out.name
        ));
    }
    let samples = delay(&said, &heard, said_rate as usize * MAX_MS / 1000);
    println!(
        "Added latency: {:.1} ms",
        samples as f32 * 1000.0 / said_rate as f32
    );
    println!("Hushy's own estimate: {estimate:.1} ms");
    Ok(())
}

/// Quits the engine however this run ends, so that an error does not leave
/// the cable as the default microphone.
struct Running(Engine);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.quit();
    }
}

fn pick(devices: &[Device], name: &str) -> Result<Device, String> {
    devices
        .iter()
        .find(|d| d.name.contains(name))
        .cloned()
        .ok_or_else(|| format!("No device named like \"{name}\""))
}

fn record(id: &str) -> Result<(Recording, u32, cpal::Stream), String> {
    let text = |e: cpal::Error| e.to_string();
    let id = id.parse::<cpal::DeviceId>().map_err(text)?;
    let device = cpal::default_host()
        .device_by_id(&id)
        .ok_or("The device is not connected")?;
    let supported = device.default_input_config().map_err(text)?;
    if supported.sample_format() != SampleFormat::F32 {
        return Err(format!(
            "{} recording is not supported",
            supported.sample_format()
        ));
    }
    let config = supported.config();
    let channels = config.channels as usize;
    let recording = Recording::default();
    let sink = recording.clone();
    let stream = device
        .build_input_stream(
            config,
            move |data: &[f32], info: &cpal::InputCallbackInfo| {
                let mono = data
                    .chunks_exact(channels)
                    .map(|f| f.iter().sum::<f32>() / channels as f32)
                    .collect();
                sink.lock().unwrap().push((info.timestamp().capture, mono));
            },
            |error| eprintln!("recording: {error}"),
            None,
        )
        .map_err(text)?;
    stream.play().map_err(text)?;
    Ok((recording, config.sample_rate, stream))
}

/// Lays the blocks out by capture time, so both recordings share one clock.
fn timeline(blocks: &[(StreamInstant, Vec<f32>)], start: StreamInstant, rate: u32) -> Vec<f32> {
    let mut out = Vec::new();
    for (at, block) in blocks {
        let offset = (at.duration_since(start).as_secs_f64() * rate as f64).round() as usize;
        if out.len() < offset + block.len() {
            out.resize(offset + block.len(), 0.0);
        }
        out[offset..offset + block.len()].copy_from_slice(block);
    }
    out
}

/// How far `heard` lags `said`, by normalized cross-correlation.
fn delay(said: &[f32], heard: &[f32], max: usize) -> usize {
    let len = said.len().min(heard.len()).saturating_sub(max);
    let score = |lag: usize| -> f64 {
        let (mut dot, mut energy) = (0.0f64, 0.0f64);
        for (a, b) in said[..len].iter().zip(&heard[lag..lag + len]) {
            dot += (*a as f64) * (*b as f64);
            energy += (*b as f64).powi(2);
        }
        dot / energy.sqrt().max(1e-9)
    };
    (0..max)
        .max_by(|&a, &b| score(a).total_cmp(&score(b)))
        .unwrap()
}
