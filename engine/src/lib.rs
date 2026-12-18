//! The Hushy audio engine, driven through [`Engine::send`] and [`Engine::state`].

mod compressor;
mod controls;
mod default_mic;
mod devices;
mod drift;
mod eq;
mod gate;
mod guard;
mod limiter;
mod meters;
mod noise;
mod pipe;
mod room;
mod settings;
mod system;
#[cfg(windows)]
mod windows_mics;

pub use compressor::Compressor;
pub use devices::{CaptureFn, DefaultMics, Device, Devices, PlaybackFn, Stream};
pub use eq::{Band, FilterType};
pub use gate::Gate;
pub use limiter::Limiter;
pub use meters::{Meter, Meters};
pub use system::SystemDevices;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use controls::Controls;
use meters::Levels;
use settings::Settings;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Command {
    SelectInput(String),
    SelectOutput(String),
    /// Turns noise cancellation on or off without interrupting the audio.
    SetNoise(bool),
    /// How much of the noise cancelled signal to use, 0 to 100 percent.
    SetStrength(f32),
    /// Input gain in dB, -24 to +24.
    SetGain(f32),
    /// Turns input gain on or off, keeping its value.
    SetGainOn(bool),
    /// Turns the equalizer on or off, keeping its bands.
    SetEqOn(bool),
    /// Changes one of the equalizer's bands, counted from 0.
    SetBand {
        index: usize,
        band: Band,
    },
    /// Puts a band back to how it started.
    ResetBand(usize),
    /// The voice pad's tone, -100 (warm) to 100 (bright).
    SetTone(f32),
    /// The voice pad's room sound, 0 to 100 percent.
    SetRoom(f32),
    /// Turns the gate on or off, keeping its values.
    SetGateOn(bool),
    /// The level under which the gate closes, -80 to 0 dBFS.
    SetGateThreshold(f32),
    /// How long the gate takes to open, 0.1 to 100 ms.
    SetGateAttack(f32),
    /// How long the gate stays open after the sound drops, 0 to 1000 ms.
    SetGateHold(f32),
    /// How long the gate takes to close, 10 to 1000 ms.
    SetGateRelease(f32),
    /// Turns the compressor on or off, keeping its values.
    SetCompressorOn(bool),
    /// The level over which the compressor turns the voice down, -60 to 0 dBFS.
    SetCompressorThreshold(f32),
    /// dB over the threshold in for each dB out, 1 to 20.
    SetCompressorRatio(f32),
    /// How fast the compressor turns down, 0.1 to 100 ms.
    SetCompressorAttack(f32),
    /// How fast the compressor lets go, 10 to 1000 ms.
    SetCompressorRelease(f32),
    /// The gain added after the compressor, 0 to 24 dB.
    SetCompressorMakeup(f32),
    /// Turns the limiter on or off, keeping its values.
    SetLimiterOn(bool),
    /// The level no sample sent goes over, -24 to 0 dBFS.
    SetLimiterCeiling(f32),
    /// How fast the limiter lets go, 1 to 1000 ms.
    SetLimiterRelease(f32),
    /// Leaves tone, room and bands out while true, to compare. Not remembered.
    SetCompare(bool),
    /// Sends silence instead of the microphone, whatever else is on.
    SetMute(bool),
    /// Sends the microphone unprocessed, keeping every setting.
    SetBypass(bool),
    /// Looks for devices again.
    Refresh,
    /// Sent about once a second: stops audio whose device has gone, and starts
    /// it again when it can.
    Watch,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Idle,
    Running,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct State {
    pub inputs: Vec<Device>,
    pub outputs: Vec<Device>,
    pub input: Option<Device>,
    pub output: Option<Device>,
    pub status: Status,
    pub warning: Option<String>,
    /// Whether noise cancellation is on.
    pub noise: bool,
    /// Noise cancellation strength, in percent.
    pub strength: f32,
    /// Input gain in dB.
    pub gain_db: f32,
    pub gain_on: bool,
    pub eq_on: bool,
    pub eq: [Band; eq::BANDS],
    /// What the bands and tone do to each frequency, in dB, from 20 Hz to 20 kHz
    /// evenly spaced in pitch: the curve to draw, whether or not they are on.
    pub eq_curve: Vec<f32>,
    pub gate_on: bool,
    pub gate: Gate,
    pub compressor_on: bool,
    pub compressor: Compressor,
    pub limiter_on: bool,
    pub limiter: Limiter,
    pub tone: f32,
    pub room: f32,
    /// The filters the tone comes to, and the sample rate they run at: with the
    /// bands, all the window needs to draw the curve itself.
    pub tone_eq: [Band; eq::TONES],
    pub rate: u32,
    /// The same curve for the tone alone.
    pub tone_curve: Vec<f32>,
    /// Whether the voice settings are being left out to compare.
    pub compare: bool,
    /// Whether apps hear silence.
    pub mute: bool,
    /// Whether apps hear the unprocessed microphone, unless muted.
    pub bypass: bool,
    /// The virtual cable that carries sound to other apps, if one is installed.
    pub cable: Option<Device>,
    /// Whether apps that use the default microphone are hearing Hushy.
    pub default_mic: bool,
}

pub struct Engine {
    devices: Box<dyn Devices>,
    state: State,
    /// The sample rate of the audio last started.
    rate: u32,
    streams: Vec<Box<dyn Stream>>,
    settings_dir: PathBuf,
    /// Read by the running audio, so the switches need no restart.
    controls: Arc<Controls>,
    /// Written by the running audio.
    levels: Arc<Levels>,
    /// Set if processing the running audio panicked.
    panicked: Arc<AtomicBool>,
    /// An error stopped the audio and no restart has succeeded yet.
    crashed: bool,
    /// The default microphones Hushy replaced, until they are put back.
    previous_mics: Option<DefaultMics>,
}

impl Engine {
    pub fn new(devices: impl Devices + 'static, settings_dir: impl Into<PathBuf>) -> Self {
        let mut engine = Self::unstarted(devices, settings_dir.into());
        engine.list_devices();
        engine.restart();
        engine
    }

    /// Loads the settings; no audio runs yet.
    fn unstarted(devices: impl Devices + 'static, settings_dir: PathBuf) -> Self {
        let mut engine = Self {
            devices: Box::new(devices),
            state: State::default(),
            rate: noise::RNNOISE_RATE,
            streams: Vec::new(),
            settings_dir,
            controls: Arc::default(),
            levels: Arc::default(),
            panicked: Arc::default(),
            crashed: false,
            previous_mics: None,
        };
        let saved = Settings::load(&engine.settings_dir);
        engine.state.input = saved.input;
        engine.state.output = saved.output;
        engine.previous_mics = saved.previous_mics;
        engine.state.noise = saved.noise;
        engine.state.mute = saved.mute;
        engine.state.strength = strength_in_range(saved.strength);
        engine.state.gain_db = gain_in_range(saved.gain_db);
        engine.state.gain_on = saved.gain_on;
        engine.state.eq_on = saved.eq_on;
        engine.state.eq = saved.eq.map(Band::in_range);
        engine.state.gate_on = saved.gate_on;
        engine.state.gate = saved.gate.in_range();
        engine.state.compressor_on = saved.compressor_on;
        engine.state.compressor = saved.compressor.in_range();
        engine.state.limiter_on = saved.limiter_on;
        engine.state.limiter = saved.limiter.in_range();
        engine.state.tone = tone_in_range(saved.tone);
        engine.state.room = room_in_range(saved.room);
        engine.apply_controls();
        engine
    }

    pub fn send(&mut self, command: Command) {
        match command {
            Command::SelectInput(id) => {
                self.list_devices();
                self.state.input = find(&self.state.inputs, &id);
                self.restart();
                self.save();
            }
            Command::SelectOutput(id) => {
                self.list_devices();
                self.state.output = find(&self.state.outputs, &id);
                self.restart();
                self.save();
            }
            Command::Refresh => {
                let had_output = self.state.output.is_some();
                self.list_devices();
                // A cable installed since the last look has just become the output.
                if !had_output && self.state.output.is_some() {
                    self.restart();
                    self.save();
                }
            }
            Command::Watch => {
                let had_output = self.state.output.is_some();
                self.list_devices();
                self.watch(had_output);
            }
            // The rest only tune the running audio. Listing devices for them
            // would be too slow for a fader being dragged.
            Command::SetNoise(on) => self.tune(|state| state.noise = on),
            Command::SetStrength(percent) => {
                self.tune(|state| state.strength = strength_in_range(percent))
            }
            Command::SetGain(db) => self.tune(|state| state.gain_db = gain_in_range(db)),
            Command::SetGainOn(on) => self.tune(|state| state.gain_on = on),
            Command::SetEqOn(on) => self.tune(|state| state.eq_on = on),
            Command::SetBand { index, band } => self.tune(|state| {
                if let Some(old) = state.eq.get_mut(index) {
                    *old = band.in_range();
                }
            }),
            Command::ResetBand(index) => self.tune(|state| {
                if let Some(band) = state.eq.get_mut(index) {
                    *band = eq::default_bands()[index];
                }
            }),
            Command::SetGateOn(on) => self.tune(|state| state.gate_on = on),
            Command::SetGateThreshold(db) => self.tune_gate(|gate| gate.threshold_db = db),
            Command::SetGateAttack(ms) => self.tune_gate(|gate| gate.attack_ms = ms),
            Command::SetGateHold(ms) => self.tune_gate(|gate| gate.hold_ms = ms),
            Command::SetGateRelease(ms) => self.tune_gate(|gate| gate.release_ms = ms),
            Command::SetCompressorOn(on) => self.tune(|state| state.compressor_on = on),
            Command::SetCompressorThreshold(db) => self.tune_compressor(|c| c.threshold_db = db),
            Command::SetCompressorRatio(ratio) => self.tune_compressor(|c| c.ratio = ratio),
            Command::SetCompressorAttack(ms) => self.tune_compressor(|c| c.attack_ms = ms),
            Command::SetCompressorRelease(ms) => self.tune_compressor(|c| c.release_ms = ms),
            Command::SetCompressorMakeup(db) => self.tune_compressor(|c| c.makeup_db = db),
            Command::SetLimiterOn(on) => self.tune(|state| state.limiter_on = on),
            Command::SetLimiterCeiling(db) => self.tune_limiter(|l| l.ceiling_db = db),
            Command::SetLimiterRelease(ms) => self.tune_limiter(|l| l.release_ms = ms),
            Command::SetTone(tone) => self.tune(|state| state.tone = tone_in_range(tone)),
            Command::SetRoom(room) => self.tune(|state| state.room = room_in_range(room)),
            Command::SetCompare(on) => self.tune(|state| state.compare = on),
            Command::SetMute(on) => self.tune(|state| state.mute = on),
            Command::SetBypass(on) => self.tune(|state| state.bypass = on),
        }
    }

    fn tune(&mut self, change: impl FnOnce(&mut State)) {
        let before = self.settings();
        change(&mut self.state);
        self.apply_controls();
        // Bypass alone changes nothing that is remembered.
        if self.settings() != before {
            self.save();
        }
    }

    fn tune_gate(&mut self, change: impl FnOnce(&mut Gate)) {
        self.tune(|state| {
            change(&mut state.gate);
            state.gate = state.gate.in_range();
        });
    }

    fn tune_compressor(&mut self, change: impl FnOnce(&mut Compressor)) {
        self.tune(|state| {
            change(&mut state.compressor);
            state.compressor = state.compressor.in_range();
        });
    }

    fn tune_limiter(&mut self, change: impl FnOnce(&mut Limiter)) {
        self.tune(|state| {
            change(&mut state.limiter);
            state.limiter = state.limiter.in_range();
        });
    }

    pub fn state(&self) -> State {
        let mut state = self.state.clone();
        let tones = eq::tone_bands(state.tone);
        state.tone_curve = eq::curve(&tones, self.rate);
        state.tone_eq = tones;
        state.rate = self.rate;
        state.eq_curve = eq::curve(&[&state.eq[..], &tones[..]].concat(), self.rate);
        state
    }

    /// The peak levels since the last call.
    pub fn meters(&self) -> Meters {
        self.levels.take()
    }

    /// Stops the audio and gives apps their previous default microphone back.
    pub fn quit(&mut self) {
        self.streams.clear();
        self.levels.latency_ms.set(0.0);
        self.state.status = Status::Idle;
        self.restore_default_mic();
    }

    fn save(&mut self) {
        if let Err(error) = self.settings().save(&self.settings_dir) {
            self.state.warning = Some(format!("Could not save settings: {error}"));
        }
    }

    fn settings(&self) -> Settings {
        Settings {
            input: self.state.input.clone(),
            output: self.state.output.clone(),
            noise: self.state.noise,
            mute: self.state.mute,
            strength: self.state.strength,
            gain_db: self.state.gain_db,
            gain_on: self.state.gain_on,
            eq_on: self.state.eq_on,
            eq: self.state.eq,
            gate_on: self.state.gate_on,
            gate: self.state.gate,
            compressor_on: self.state.compressor_on,
            compressor: self.state.compressor,
            limiter_on: self.state.limiter_on,
            limiter: self.state.limiter,
            tone: self.state.tone,
            room: self.state.room,
            previous_mics: self.previous_mics.clone(),
        }
    }

    /// The default microphone follows the output: the cable's microphone end while
    /// Hushy feeds the cable. A missing device leaves it alone, so that apps are
    /// never handed another microphone without approval.
    fn follow_default_mic(&mut self) {
        let feeds_cable = self.state.output.as_ref().is_some_and(is_cable);
        if !feeds_cable {
            self.restore_default_mic();
        } else if self.state.status == Status::Running {
            self.take_default_mic();
        }
        let now = self.devices.default_mics().device;
        self.state.default_mic = self.cable_mic().is_some_and(|id| Some(id) == now);
    }

    fn cable_mic(&self) -> Option<String> {
        let mut mics = self.state.inputs.iter();
        mics.find(|d| d.name.starts_with("CABLE Output"))
            .map(|d| d.id.clone())
    }

    fn take_default_mic(&mut self) {
        let (Some(cable), Some(input)) = (self.cable_mic(), &self.state.input) else {
            return;
        };
        let input = input.id.clone();
        let mut settings = self.settings();
        let dir = &self.settings_dir;
        let taken = default_mic::take(
            self.devices.as_ref(),
            &cable,
            &input,
            &mut self.previous_mics,
            |previous| {
                settings.previous_mics = previous.clone();
                settings.save(dir).map_err(|error| error.to_string())
            },
        );
        if taken.is_err() {
            self.state.warning = Some(
                "Could not change the default microphone. Choose CABLE Output in your apps".into(),
            );
        }
    }

    fn restore_default_mic(&mut self) {
        let Some(cable) = self.cable_mic() else {
            return;
        };
        let remembered = self.previous_mics.is_some();
        match default_mic::restore(self.devices.as_ref(), &cable, &mut self.previous_mics) {
            Ok(()) if remembered => {
                self.state.default_mic = false;
                self.save();
            }
            Ok(()) => {}
            // Kept, to try again at the next change or start.
            Err(_) => {
                self.state.warning = Some(
                    "Could not restore your default microphone. Choose it in Windows sound settings"
                        .into(),
                );
            }
        }
    }

    /// Tells the running audio how the controls stand.
    fn apply_controls(&self) {
        let state = &self.state;
        let gain_db = if state.gain_on { state.gain_db } else { 0.0 };
        self.controls.gain.set(10f32.powf(gain_db / 20.0));
        self.controls.strength.set(state.strength / 100.0);
        self.controls.noise.store(state.noise, Ordering::Relaxed);
        self.controls.eq_on.store(state.eq_on, Ordering::Relaxed);
        for (control, &band) in self.controls.eq.iter().zip(&state.eq) {
            control.set(band);
        }
        self.controls
            .gate_on
            .store(state.gate_on, Ordering::Relaxed);
        self.controls.gate.set(state.gate);
        self.controls
            .compressor_on
            .store(state.compressor_on, Ordering::Relaxed);
        self.controls.compressor.set(state.compressor);
        self.controls
            .limiter_on
            .store(state.limiter_on, Ordering::Relaxed);
        self.controls.limiter.set(state.limiter);
        self.controls.tone.set(state.tone);
        self.controls.room.set(state.room);
        self.controls
            .compare
            .store(state.compare, Ordering::Relaxed);
        self.controls.mute.store(state.mute, Ordering::Relaxed);
        self.controls.bypass.store(state.bypass, Ordering::Relaxed);
    }

    /// Also makes the virtual cable the output while none is chosen.
    fn list_devices(&mut self) {
        self.state.inputs = self.devices.inputs();
        self.state.outputs = self.devices.outputs();
        self.state.cable = self.state.outputs.iter().find(|d| is_cable(d)).cloned();
        if self.state.output.is_none() {
            self.state.output = self.state.cable.clone();
        }
    }

    fn watch(&mut self, had_output: bool) {
        let gone = self.missing_device().is_some();
        let broke =
            self.panicked.load(Ordering::Relaxed) || self.streams.iter().any(|s| s.failed());
        self.crashed |= broke && !gone;
        let resume = match self.state.status {
            Status::Running => gone || broke,
            Status::Failed => !gone,
            // Only a cable that has just appeared starts audio that never ran.
            Status::Idle => !had_output && self.state.output.is_some(),
        };
        if resume {
            self.restart();
        }
        if self.crashed && self.state.status == Status::Running {
            self.crashed = false;
            let warning = "Audio stopped after an error and was restarted";
            self.state.warning.get_or_insert_with(|| warning.into());
        }
    }

    /// The first chosen device that is not connected.
    fn missing_device(&self) -> Option<&Device> {
        let chosen = [
            (&self.state.input, &self.state.inputs),
            (&self.state.output, &self.state.outputs),
        ];
        chosen.into_iter().find_map(|(chosen, present)| {
            chosen
                .as_ref()
                .filter(|c| !present.iter().any(|d| d.id == c.id))
        })
    }

    fn restart(&mut self) {
        self.open_streams();
        self.follow_default_mic();
    }

    fn open_streams(&mut self) {
        self.streams.clear();
        // The old devices' levels must not show as the new ones'.
        self.levels.take();
        self.levels.latency_ms.set(0.0);
        self.state.status = Status::Idle;
        self.state.warning = None;
        let (Some(input), Some(output)) = (&self.state.input, &self.state.output) else {
            return;
        };
        if let Some(device) = self.missing_device() {
            self.state.warning = Some(format!("{} is not connected", device.name));
            self.state.status = Status::Failed;
            return;
        }
        // A fresh flag, which the old streams cannot set.
        self.panicked = Arc::default();
        match open(
            self.devices.as_ref(),
            &input.id,
            &output.id,
            self.controls.clone(),
            self.levels.clone(),
            self.panicked.clone(),
        ) {
            Ok((rate, streams)) => {
                self.rate = rate;
                self.streams = streams;
                self.state.status = Status::Running;
            }
            Err(reason) => {
                self.state.status = Status::Failed;
                self.state.warning = Some(reason);
            }
        }
    }
}

/// Gives apps their previous default microphone back without starting audio,
/// for when Hushy is uninstalled.
pub fn restore_default_mic(devices: impl Devices + 'static, settings_dir: impl Into<PathBuf>) {
    let mut engine = Engine::unstarted(devices, settings_dir.into());
    engine.list_devices();
    engine.restore_default_mic();
}

fn strength_in_range(percent: f32) -> f32 {
    percent.clamp(0.0, 100.0)
}

fn gain_in_range(db: f32) -> f32 {
    db.clamp(-24.0, 24.0)
}

fn find(devices: &[Device], id: &str) -> Option<Device> {
    devices.iter().find(|d| d.id == id).cloned()
}

/// VB-CABLE on Windows, BlackHole on macOS: the end apps record from is a microphone,
/// the end Hushy plays into is the one found here.
fn is_cable(device: &Device) -> bool {
    device.name.starts_with("CABLE Input") || device.name.starts_with("BlackHole")
}

fn open(
    devices: &dyn Devices,
    input: &str,
    output: &str,
    controls: Arc<Controls>,
    levels: Arc<Levels>,
    panicked: Arc<AtomicBool>,
) -> Result<(u32, Vec<Box<dyn Stream>>), String> {
    let rate = devices.input_rate(input)?;
    let (on_audio, fill) = pipe::pipe(rate, controls, levels);
    let (on_audio, fill) = guard::guard(on_audio, fill, panicked);
    let streams = vec![
        devices.capture(input, on_audio)?,
        devices.playback(output, rate, fill)?,
    ];
    Ok((rate, streams))
}

fn tone_in_range(tone: f32) -> f32 {
    tone.clamp(-100.0, 100.0)
}

fn room_in_range(room: f32) -> f32 {
    room.clamp(0.0, 100.0)
}
