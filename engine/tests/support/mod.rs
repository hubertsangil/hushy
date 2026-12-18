//! Fake sound devices that the tests feed and listen to.
// Each test file uses a different part of this module.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use hushy_engine::{
    CaptureFn, Command, DefaultMics, Device, Devices, Engine, Hotkeys, PlaybackFn, Stream,
};

pub const RATE: u32 = 48_000;
/// 10 ms, the block size the fake devices run at.
pub const BLOCK: usize = 480;

#[derive(Default)]
struct Hardware {
    inputs: Vec<Device>,
    outputs: Vec<Device>,
    rates: HashMap<String, u32>,
    captures: HashMap<String, CaptureFn>,
    playbacks: HashMap<String, (u32, PlaybackFn)>,
    broken: Vec<String>,
    failed: HashMap<String, Arc<AtomicBool>>,
    defaults: DefaultMics,
    refuses_defaults: bool,
    default_output: Option<String>,
    hands_free: Vec<String>,
    equalizer_apo: bool,
}

#[derive(Clone, Default)]
pub struct FakeDevices(Arc<Mutex<Hardware>>);

impl FakeDevices {
    /// Two microphones and two outputs, all at 48 kHz.
    pub fn standard() -> Self {
        let fake = Self::default();
        fake.plug_input("usb", "USB Microphone");
        fake.plug_input("webcam", "Webcam");
        fake.plug_output("speakers", "Speakers");
        fake.plug_output("cable", "CABLE Input");
        fake
    }

    pub fn plug_input(&self, id: &str, name: &str) {
        self.0.lock().unwrap().inputs.push(device(id, name));
    }

    pub fn plug_output(&self, id: &str, name: &str) {
        self.0.lock().unwrap().outputs.push(device(id, name));
    }

    pub fn unplug(&self, id: &str) {
        let mut hw = self.0.lock().unwrap();
        hw.inputs.retain(|d| d.id != id);
        hw.outputs.retain(|d| d.id != id);
    }

    pub fn set_defaults(&self, device: &str, communications: &str) {
        self.0.lock().unwrap().defaults = DefaultMics {
            device: Some(device.into()),
            communications: Some(communications.into()),
        };
    }

    pub fn defaults(&self) -> DefaultMics {
        self.0.lock().unwrap().defaults.clone()
    }

    /// Makes changing the default microphone fail.
    pub fn refuse_defaults(&self) {
        self.0.lock().unwrap().refuses_defaults = true;
    }

    /// Makes a microphone a Bluetooth headset's hands-free one.
    pub fn make_hands_free(&self, id: &str) {
        self.0.lock().unwrap().hands_free.push(id.into());
    }

    pub fn install_equalizer_apo(&self) {
        self.0.lock().unwrap().equalizer_apo = true;
    }

    /// Makes an output the one the system plays sound on.
    pub fn set_default_output(&self, id: &str) {
        self.0.lock().unwrap().default_output = Some(id.into());
    }

    pub fn set_rate(&self, id: &str, rate: u32) {
        self.0.lock().unwrap().rates.insert(id.into(), rate);
    }

    /// Makes opening this device fail.
    pub fn break_device(&self, id: &str) {
        self.0.lock().unwrap().broken.push(id.into());
    }

    pub fn repair_device(&self, id: &str) {
        self.0.lock().unwrap().broken.retain(|b| b != id);
    }

    /// Reports an error on this device's open stream.
    pub fn fail_stream(&self, id: &str) {
        self.0.lock().unwrap().failed[id].store(true, Ordering::Relaxed);
    }

    pub fn is_open(&self, id: &str) -> bool {
        let hw = self.0.lock().unwrap();
        hw.captures.contains_key(id) || hw.playbacks.contains_key(id)
    }

    pub fn playback_rate(&self, id: &str) -> Option<u32> {
        self.0.lock().unwrap().playbacks.get(id).map(|p| p.0)
    }

    /// Delivers samples from a microphone, if the engine is listening to it.
    pub fn speak(&self, id: &str, samples: &[f32], channels: usize) {
        if let Some(capture) = self.0.lock().unwrap().captures.get_mut(id) {
            capture(samples, channels);
        }
    }

    /// Takes the next frames an output plays. Silence if nothing is playing.
    pub fn hear(&self, id: &str, frames: usize, channels: usize) -> Vec<f32> {
        let mut buffer = vec![0.0; frames * channels];
        self.hear_into(id, &mut buffer, channels);
        buffer
    }

    /// Fills `buffer` with what an output plays, allocating nothing itself.
    /// Left as it is if nothing is playing.
    pub fn hear_into(&self, id: &str, buffer: &mut [f32], channels: usize) {
        if let Some((_, fill)) = self.0.lock().unwrap().playbacks.get_mut(id) {
            fill(buffer, channels);
        }
    }
}

fn device(id: &str, name: &str) -> Device {
    Device {
        id: id.into(),
        name: name.into(),
    }
}

struct FakeStream {
    hardware: Arc<Mutex<Hardware>>,
    id: String,
    failed: Arc<AtomicBool>,
}

impl Stream for FakeStream {
    fn failed(&self) -> bool {
        self.failed.load(Ordering::Relaxed)
    }
}

impl Drop for FakeStream {
    fn drop(&mut self) {
        let mut hw = self.hardware.lock().unwrap();
        hw.captures.remove(&self.id);
        hw.playbacks.remove(&self.id);
    }
}

impl FakeDevices {
    fn open(&self, id: &str, known: fn(&Hardware) -> &[Device]) -> Result<Box<dyn Stream>, String> {
        let mut hw = self.0.lock().unwrap();
        if hw.broken.iter().any(|b| b == id) || !known(&hw).iter().any(|d| d.id == id) {
            return Err(format!("cannot open {id}"));
        }
        let failed = Arc::<AtomicBool>::default();
        hw.failed.insert(id.into(), failed.clone());
        Ok(Box::new(FakeStream {
            hardware: self.0.clone(),
            id: id.into(),
            failed,
        }))
    }
}

impl Devices for FakeDevices {
    fn default_mics(&self) -> DefaultMics {
        self.defaults()
    }

    fn set_default_mics(&self, mics: &DefaultMics) -> Result<(), String> {
        let mut hw = self.0.lock().unwrap();
        if hw.refuses_defaults {
            return Err("refused".into());
        }
        if let Some(id) = &mics.device {
            hw.defaults.device = Some(id.clone());
        }
        if let Some(id) = &mics.communications {
            hw.defaults.communications = Some(id.clone());
        }
        Ok(())
    }

    fn default_output(&self) -> Option<String> {
        self.0.lock().unwrap().default_output.clone()
    }

    fn hands_free(&self, id: &str) -> bool {
        self.0.lock().unwrap().hands_free.iter().any(|h| h == id)
    }

    fn equalizer_apo(&self) -> bool {
        self.0.lock().unwrap().equalizer_apo
    }

    fn inputs(&self) -> Vec<Device> {
        self.0.lock().unwrap().inputs.clone()
    }

    fn outputs(&self) -> Vec<Device> {
        self.0.lock().unwrap().outputs.clone()
    }

    fn input_rate(&self, id: &str) -> Result<u32, String> {
        Ok(*self.0.lock().unwrap().rates.get(id).unwrap_or(&RATE))
    }

    fn capture(&self, id: &str, on_audio: CaptureFn) -> Result<Box<dyn Stream>, String> {
        let stream = self.open(id, |hw| &hw.inputs)?;
        self.0.lock().unwrap().captures.insert(id.into(), on_audio);
        Ok(stream)
    }

    fn playback(&self, id: &str, rate: u32, fill: PlaybackFn) -> Result<Box<dyn Stream>, String> {
        let stream = self.open(id, |hw| &hw.outputs)?;
        self.0
            .lock()
            .unwrap()
            .playbacks
            .insert(id.into(), (rate, fill));
        Ok(stream)
    }
}

#[derive(Default)]
struct Keyboard {
    registered: Vec<String>,
    /// Keys another app holds.
    taken: Vec<String>,
}

/// A fake system that hands out global hotkeys, which another app can hold.
#[derive(Clone, Default)]
pub struct FakeHotkeys(Arc<Mutex<Keyboard>>);

impl FakeHotkeys {
    /// Makes another app hold these keys.
    pub fn take(&self, keys: &str) {
        self.0.lock().unwrap().taken.push(keys.into());
    }

    /// The other app lets go of the keys.
    pub fn release(&self, keys: &str) {
        self.0.lock().unwrap().taken.retain(|k| k != keys);
    }

    /// The keys Hushy holds, sorted.
    pub fn registered(&self) -> Vec<String> {
        let mut keys = self.0.lock().unwrap().registered.clone();
        keys.sort();
        keys
    }
}

impl Hotkeys for FakeHotkeys {
    fn register(&mut self, keys: &str) -> Result<(), String> {
        let mut keyboard = self.0.lock().unwrap();
        if keyboard.taken.iter().any(|k| k == keys) || keyboard.registered.iter().any(|k| k == keys)
        {
            return Err(format!("{keys} is taken"));
        }
        keyboard.registered.push(keys.into());
        Ok(())
    }

    fn unregister(&mut self, keys: &str) {
        self.0.lock().unwrap().registered.retain(|k| k != keys);
    }
}

/// A settings folder in which the sound starts unchanged: the first preset's
/// gain and cut at 6 kHz taken away, as a user would. For tests of one
/// processor at a time.
pub fn flat_settings() -> tempfile::TempDir {
    let settings = tempfile::tempdir().unwrap();
    let mut engine = Engine::new(FakeDevices::default(), settings.path());
    engine.send(Command::SetGain(0.0));
    for band in 0..5 {
        engine.send(Command::ResetBand(band));
    }
    settings
}

pub fn select(engine: &mut Engine, input: &str, output: &str) {
    engine.send(Command::SelectInput(input.into()));
    engine.send(Command::SelectOutput(output.into()));
}

/// A signal whose every sample is distinct and nonzero, so any change shows.
pub fn ramp(samples: usize) -> Vec<f32> {
    (1..=samples)
        .map(|n| n as f32 / (samples + 1) as f32)
        .collect()
}

/// Feeds `signal` into a microphone block by block while the output plays.
/// Returns what was heard.
pub fn run(
    fake: &FakeDevices,
    (input, input_channels): (&str, usize),
    (output, output_channels): (&str, usize),
    signal: &[f32],
) -> Vec<f32> {
    let mut heard = Vec::new();
    for block in signal.chunks(BLOCK * input_channels) {
        fake.speak(input, block, input_channels);
        heard.extend(fake.hear(output, BLOCK, output_channels));
    }
    heard
}

/// Splits off the leading silence: the delay in samples and the audio after it.
pub fn after_silence(heard: &[f32]) -> (usize, &[f32]) {
    let delay = heard.iter().position(|&s| s != 0.0).unwrap_or(heard.len());
    (delay, &heard[delay..])
}
