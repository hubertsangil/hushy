//! The Hushy audio engine, driven through [`Engine::send`] and [`Engine::state`].

mod appearance;
mod clip;
mod compressor;
mod controls;
mod default_mic;
mod devices;
mod drift;
mod eq;
mod gate;
mod guard;
mod hotkeys;
mod limiter;
mod meters;
mod noise;
mod pipe;
mod presets;
mod room;
mod settings;
mod system;
#[cfg(windows)]
mod windows_mics;

pub use appearance::{Appearance, Theme};
pub use compressor::Compressor;
pub use devices::{CaptureFn, DefaultMics, Device, Devices, PlaybackFn, Stream};
pub use eq::{Band, FilterType};
pub use gate::Gate;
pub use hotkeys::{Hotkey, HotkeyAction, Hotkeys};
pub use limiter::Limiter;
pub use meters::{InputLevel, Meter, Meters};
pub use presets::Preset;
pub use system::SystemDevices;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use controls::Controls;
use meters::{Levels, Peak};
use presets::{Loaded, Presets};
use settings::{Settings, Tuning};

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
    /// Puts a preset in use: its settings replace the ones in use.
    SelectPreset(String),
    /// Moves to the next preset in the list, and from the last back to the first.
    NextPreset,
    /// Adds a preset with the settings in use and puts it in use, so the
    /// sound does not change.
    CreatePreset,
    /// A name already taken gets a number added.
    RenamePreset {
        id: String,
        name: String,
    },
    /// Adds a copy right after the preset, leaving the one in use.
    DuplicatePreset(String),
    /// The window asks the user first. The last preset is kept. Microphones
    /// that used the preset move to the first one.
    DeletePreset(String),
    /// Writes a preset to a file, to move it to another computer.
    ExportPreset {
        id: String,
        path: PathBuf,
    },
    /// Adds the preset in a file written by `ExportPreset`, leaving the one in use.
    ImportPreset(PathBuf),
    /// Records a new test clip, in place of the one there is. It stops by
    /// itself after 30 seconds.
    RecordClip,
    /// Ends the recording or the playback.
    StopClip,
    /// Plays the clip from its start on the speakers or headphones.
    PlayClip,
    /// Whether the clip plays as apps hear it or as the microphone sent it;
    /// switches a playing clip at the same place.
    SetClipProcessed(bool),
    /// Wipes the clip from memory.
    DeleteClip,
    /// Gives a hotkey new keys, written as in `Ctrl+Alt+N`. Keys another
    /// Hushy hotkey or another app holds are refused, and the old ones kept.
    SetHotkey {
        action: HotkeyAction,
        keys: String,
    },
    /// While the user presses new keys for a hotkey, pressing the keys of any
    /// Hushy hotkey gives them to this one rather than acting. `None` stops.
    RecordHotkey(Option<HotkeyAction>),
    /// Keys the system passed on, written as they were registered: acts on
    /// the hotkey that has them.
    PressHotkey(String),
    /// While true, every microphone but the cable is listened to, so that
    /// [`Engine::input_levels`] shows which one the user talks into.
    ListenToInputs(bool),
    /// How the window and the tray popup look. Remembered, the same for
    /// every microphone, and never touching the sound.
    SetTheme(Theme),
    SetHighContrast(bool),
    SetReduceMotion(bool),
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

/// What the tray or menu bar icon shows. Only one shows at a time: an error
/// first, since apps then hear nothing from Hushy whatever else is on, then
/// muted, which wins over bypass as it does for the sound, then bypass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayIcon {
    On,
    Muted,
    Bypass,
    /// No audio runs, or no virtual cable carries it to other apps.
    #[default]
    Error,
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
    /// In the order the user put them.
    pub presets: Vec<Preset>,
    /// The id of the preset in use, which changes to the settings go into.
    pub preset: Option<String>,
    /// Why the last import or export failed, until the next preset command.
    pub preset_problem: Option<String>,
    /// The test clip, while there is one or one is being recorded.
    pub clip: Option<ClipState>,
    /// Whether the clip plays as apps hear it, rather than as the microphone sent it.
    pub clip_processed: bool,
    /// Why the clip could not be recorded or played, until the next clip command.
    pub clip_problem: Option<String>,
    /// What the tray icon shows.
    pub tray: TrayIcon,
    /// In the order Settings lists them.
    pub hotkeys: Vec<Hotkey>,
    /// The hotkey whose new keys the user is pressing.
    pub recording_hotkey: Option<HotkeyAction>,
    /// Why the last keys chosen were refused, until the next hotkey command,
    /// or else which hotkeys another app holds.
    pub hotkey_problem: Option<String>,
    /// The ids of the microphones that are Bluetooth hands-free ones.
    pub hands_free: Vec<String>,
    /// Whether Equalizer APO is installed, which the user must turn off for
    /// the microphone.
    pub equalizer_apo: bool,
    /// How the window and the tray popup look.
    pub appearance: Appearance,
}

/// The test clip, kept in memory only.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ClipState {
    pub recording: bool,
    pub playing: bool,
    /// How long it is so far.
    pub seconds: f32,
    /// The longest it can be.
    pub limit_seconds: f32,
    /// How far playback has come.
    pub position: f32,
    /// The waveform of what plays: the loudest sample of each equal part, as a
    /// fraction of full scale. While recording, the parts span the longest clip.
    pub peaks: Vec<f32>,
}

/// A microphone listened to only for its level.
struct Listener {
    id: String,
    rate: Option<u32>,
    peak: Arc<Peak>,
    _stream: Box<dyn Stream>,
}

/// A clip playing on the speakers or headphones.
struct Player {
    stream: Box<dyn Stream>,
    device: Device,
    playing: Arc<clip::Playing>,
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
    /// The chosen microphone's file could not be written, so its tuning is
    /// kept in the settings file until it can.
    tuning_unsaved: bool,
    presets: Presets,
    /// Why the presets file is not written: it could not be read at start.
    presets_locked: Option<String>,
    /// Hands recordings to the running audio.
    recorder: Option<clip::Handle>,
    clip: Option<Arc<clip::Take>>,
    clip_processed: bool,
    player: Option<Player>,
    /// The system's global hotkeys.
    hotkeys: Box<dyn Hotkeys>,
    /// Why the last keys chosen were refused.
    hotkey_refusal: Option<String>,
    /// Saved hotkeys of actions this version does not know, kept as they are.
    unknown_hotkeys: std::collections::BTreeMap<String, String>,
    /// Whether the microphones other than the chosen one are listened to.
    listening: bool,
    listeners: Vec<Listener>,
    /// The microphones last opened for listening, including any that failed.
    listened: Vec<String>,
    /// Which microphones are hands-free, by id, as asked once for each.
    hands_free: std::collections::HashMap<String, bool>,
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
            tuning_unsaved: false,
            presets: Presets::default(),
            presets_locked: None,
            recorder: None,
            clip: None,
            clip_processed: true,
            player: None,
            hotkeys: Box::new(hotkeys::NoHotkeys),
            hotkey_refusal: None,
            unknown_hotkeys: Default::default(),
            listening: false,
            listeners: Vec::new(),
            listened: Vec::new(),
            hands_free: Default::default(),
        };
        engine.state.equalizer_apo = engine.devices.equalizer_apo();
        let dir = engine.settings_dir.clone();
        let saved = Settings::load(&dir);
        let mic = saved.input.as_ref().map(|mic| mic.id.as_str());
        // A tuning kept beside a chosen microphone is newer than its own file.
        engine.tuning_unsaved = mic.is_some() && saved.tuning.is_some();
        let kept = saved.tuning.map(|tuning| (saved.preset, tuning));
        let remembered = match kept {
            Some(kept) if engine.tuning_unsaved => Some(kept),
            kept => mic
                .and_then(|mic| settings::load_tuning(&dir, mic))
                .or(kept),
        };
        engine.state.input = saved.input;
        engine.state.output = saved.output;
        engine.previous_mics = saved.previous_mics;
        engine.state.mute = saved.mute;
        engine.state.appearance = saved.appearance;
        engine.state.hotkeys = hotkeys::load(&saved.hotkeys);
        engine.unknown_hotkeys = hotkeys::unknown(&saved.hotkeys);
        match Presets::load(&dir) {
            Loaded::Found(presets) => {
                engine.presets = presets;
                engine.remember(remembered);
            }
            Loaded::Missing => engine.first_presets(remembered.map(|(_, tuning)| tuning)),
            // Presets for this run only. The microphones keep their sound in
            // their own files, so the next start finds it again.
            Loaded::Unreadable(problem) => {
                engine.presets_locked = Some(problem.clone());
                engine.state.preset_problem = Some(problem);
                engine.first_presets(remembered.map(|(_, tuning)| tuning));
            }
        }
        engine.apply_controls();
        engine
    }

    /// Makes the presets of a first start, or of the first start after an
    /// update that brought presets. The sound in use is kept as a preset.
    fn first_presets(&mut self, tuning: Option<Tuning>) {
        let first = self.presets.add(presets::FIRST_NAME, Tuning::first(), None);
        let (id, tuning) = match tuning {
            Some(tuning) => (
                self.presets.add(presets::OLD_NAME, tuning.clone(), None),
                tuning,
            ),
            None => (first, Tuning::first()),
        };
        self.use_tuning(Some(id), tuning);
        self.save_presets();
        self.save();
    }

    /// Takes the preset a microphone remembers, with the preset's settings:
    /// microphones share a sound only when the user picks the same preset.
    /// A microphone used for the first time gets its own copy of the preset in
    /// use, unless no other microphone uses that one. One whose preset is
    /// unknown, from before presets or from a lost presets file, takes the
    /// preset with its sound, or gets one of its own.
    fn remember(&mut self, remembered: Option<(Option<String>, Tuning)>) {
        let known = |id: &Option<String>| id.as_deref().and_then(|id| self.presets.get(id));
        let preset = match remembered {
            Some((id, _)) if known(&id).is_some() => known(&id).cloned(),
            Some((_, tuning)) => Some(self.own_preset(tuning)),
            None => self.first_use(),
        };
        let preset = preset.unwrap_or_else(|| self.presets.first().clone());
        self.use_tuning(Some(preset.id), preset.tuning);
    }

    /// The preset in use, or a copy of it if another microphone uses it.
    fn first_use(&mut self) -> Option<presets::Stored> {
        let in_use = self.presets.get(self.state.preset.as_deref()?)?.clone();
        let mic = self.state.input.clone()?;
        if !settings::preset_used(&self.settings_dir, &in_use.id, &mic.id) {
            return Some(in_use);
        }
        let id = self.presets.add(&mic.name, in_use.tuning, None);
        self.save_presets();
        self.presets.get(&id).cloned()
    }

    /// A preset with this sound that no other microphone uses, or else one
    /// made for the chosen microphone, so two microphones the user never paired
    /// are never linked. Ids from a lost presets file match no preset, so
    /// microphones that still record one count as using none.
    fn own_preset(&mut self, tuning: Tuning) -> presets::Stored {
        let mic = self.state.input.as_ref().map_or("", |mic| mic.id.as_str());
        let dir = &self.settings_dir;
        let free = self
            .presets
            .matching(&tuning)
            .find(|preset| !settings::preset_used(dir, &preset.id, mic));
        if let Some(preset) = free {
            return preset.clone();
        }
        let name = self
            .state
            .input
            .as_ref()
            .map_or(presets::OLD_NAME, |mic| &mic.name);
        let id = self.presets.add(name, tuning, None);
        self.save_presets();
        self.presets.get(&id).expect("just added").clone()
    }

    /// Takes a preset and its tuning, keeping each value in its range.
    fn use_tuning(&mut self, preset: Option<String>, tuning: Tuning) {
        let tuning = tuning.in_range();
        let state = &mut self.state;
        state.preset = preset;
        state.noise = tuning.noise;
        state.strength = tuning.strength;
        state.gain_db = tuning.gain_db;
        state.gain_on = tuning.gain_on;
        state.eq_on = tuning.eq_on;
        state.eq = tuning.eq;
        state.gate_on = tuning.gate_on;
        state.gate = tuning.gate;
        state.compressor_on = tuning.compressor_on;
        state.compressor = tuning.compressor;
        state.limiter_on = tuning.limiter_on;
        state.limiter = tuning.limiter;
        state.tone = tuning.tone;
        state.room = tuning.room;
    }

    fn tuning(&self) -> Tuning {
        let state = &self.state;
        Tuning {
            noise: state.noise,
            strength: state.strength,
            gain_db: state.gain_db,
            gain_on: state.gain_on,
            eq_on: state.eq_on,
            eq: state.eq,
            gate_on: state.gate_on,
            gate: state.gate,
            compressor_on: state.compressor_on,
            compressor: state.compressor,
            limiter_on: state.limiter_on,
            limiter: state.limiter,
            tone: state.tone,
            room: state.room,
        }
    }

    pub fn send(&mut self, command: Command) {
        match command {
            Command::SelectInput(id) => {
                self.list_devices();
                self.state.input = find(&self.state.inputs, &id);
                let remembered = self
                    .state
                    .input
                    .as_ref()
                    .and_then(|mic| settings::load_tuning(&self.settings_dir, &mic.id));
                self.remember(remembered);
                self.apply_controls();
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
                self.keep_listening();
            }
            Command::Watch => {
                let had_output = self.state.output.is_some();
                self.list_devices();
                self.watch(had_output);
                self.watch_clip();
                self.keep_listening();
            }
            Command::ListenToInputs(on) => {
                self.listening = on;
                self.list_devices();
                self.listen();
            }
            Command::RecordClip => {
                self.state.clip_problem = None;
                self.record_clip();
            }
            Command::StopClip => {
                self.state.clip_problem = None;
                self.stop_clip();
            }
            Command::PlayClip => {
                self.state.clip_problem = None;
                self.play_clip();
            }
            Command::SetClipProcessed(on) => {
                self.clip_processed = on;
                if let Some(player) = &self.player {
                    player.playing.processed.store(on, Ordering::Relaxed);
                }
            }
            Command::SetHotkey { action, keys } => self.set_hotkey(action, &keys),
            Command::RecordHotkey(action) => {
                self.hotkey_refusal = None;
                self.state.recording_hotkey = action;
            }
            Command::PressHotkey(keys) => self.press_hotkey(&keys),
            Command::SetTheme(theme) => self.look(|look| look.theme = theme),
            Command::SetHighContrast(on) => self.look(|look| look.high_contrast = on),
            Command::SetReduceMotion(on) => self.look(|look| look.reduce_motion = on),
            Command::DeleteClip => {
                self.state.clip_problem = None;
                self.delete_clip();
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
            command => {
                self.state.preset_problem = self.presets_locked.clone();
                self.preset_command(command);
            }
        }
    }

    fn preset_command(&mut self, command: Command) {
        match command {
            Command::SelectPreset(id) => self.select_preset(&id),
            Command::NextPreset => {
                let next = self.presets.after(self.state.preset.as_deref());
                self.select_preset(&next.id.clone());
            }
            Command::CreatePreset => {
                let id = self.presets.add("New preset", self.tuning(), None);
                self.state.preset = Some(id);
                self.save_presets();
                self.save();
            }
            Command::RenamePreset { id, name } => {
                self.presets.rename(&id, &name);
                self.save_presets();
            }
            Command::DuplicatePreset(id) => {
                if self.presets.duplicate(&id).is_some() {
                    self.save_presets();
                }
            }
            Command::DeletePreset(id) => {
                if !self.presets.remove(&id) {
                    return;
                }
                self.save_presets();
                let first = self.presets.first().clone();
                if self.presets_locked.is_none() {
                    settings::move_mics(&self.settings_dir, &id, &first.id, &first.tuning);
                }
                if self.state.preset.as_deref() == Some(id.as_str()) {
                    self.select_preset(&first.id);
                }
            }
            Command::ExportPreset { id, path } => {
                let Some(preset) = self.presets.get(&id) else {
                    return;
                };
                self.state.preset_problem = presets::export(&path, preset).err();
            }
            Command::ImportPreset(path) => match presets::import(&path) {
                Ok((name, tuning)) => {
                    self.presets.add(&name, tuning, None);
                    self.save_presets();
                }
                Err(problem) => self.state.preset_problem = Some(problem),
            },
            _ => unreachable!("not a preset command"),
        }
    }

    fn select_preset(&mut self, id: &str) {
        let Some(preset) = self.presets.get(id) else {
            return;
        };
        let tuning = preset.tuning.clone();
        self.use_tuning(Some(id.to_owned()), tuning);
        self.apply_controls();
        self.save();
    }

    fn save_presets(&mut self) {
        if self.presets_locked.is_some() {
            self.state.preset_problem = self.presets_locked.clone();
            return;
        }
        let saved = self.presets.save(&self.settings_dir);
        self.warn_unsaved(saved);
    }

    fn tune(&mut self, change: impl FnOnce(&mut State)) {
        let before = (self.settings(), self.tuning());
        change(&mut self.state);
        self.apply_controls();
        // Bypass alone changes nothing that is remembered.
        if self.tuning() != before.1 {
            if let Some(id) = &self.state.preset {
                self.presets.set_tuning(id, &self.tuning());
                self.save_presets();
            }
            self.save_tuning();
        }
        if self.settings() != before.0 {
            self.save_settings();
        }
    }

    /// Changes how the windows look, which only the settings file keeps.
    fn look(&mut self, change: impl FnOnce(&mut Appearance)) {
        let before = self.state.appearance;
        change(&mut self.state.appearance);
        if self.state.appearance != before {
            self.save_settings();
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
        state.presets = self.presets.list();
        let tones = eq::tone_bands(state.tone);
        state.tone_curve = eq::curve(&tones, self.rate);
        state.tone_eq = tones;
        state.rate = self.rate;
        state.eq_curve = eq::curve(&[&state.eq[..], &tones[..]].concat(), self.rate);
        state.clip = self.clip_state();
        state.clip_processed = self.clip_processed;
        state.tray = tray_icon(&state);
        state.hotkey_problem = self
            .hotkey_refusal
            .clone()
            .or_else(|| hotkeys::unavailable(&state.hotkeys));
        state
    }

    /// The peak levels since the last call.
    pub fn meters(&self) -> Meters {
        self.levels.take()
    }

    /// Stops the audio and gives apps their previous default microphone back.
    pub fn quit(&mut self) {
        self.listening = false;
        self.listen();
        self.delete_clip();
        self.streams.clear();
        self.recorder = None;
        self.levels.latency_ms.set(0.0);
        self.state.status = Status::Idle;
        self.restore_default_mic();
    }

    /// Saves the chosen devices and the tuning of the chosen microphone.
    fn save(&mut self) {
        self.save_tuning();
        self.save_settings();
    }

    fn save_settings(&mut self) {
        let saved = self.settings().save(&self.settings_dir);
        self.warn_unsaved(saved);
    }

    /// With no microphone chosen, the tuning is saved with the devices instead.
    /// Until it can be, the tuning is kept in the settings file: save those after.
    /// While the presets file cannot be read, the presets in use are for this
    /// run only: microphone files keep the preset they had.
    fn save_tuning(&mut self) {
        let Some(mic) = &self.state.input else {
            return;
        };
        if self.presets_locked.is_some() {
            return;
        }
        let preset = self.state.preset.as_deref();
        let saved = settings::save_tuning(&self.settings_dir, mic, preset, &self.tuning());
        let was_unsaved = std::mem::replace(&mut self.tuning_unsaved, saved.is_err());
        self.warn_unsaved(saved);
        // The copy in the settings file is no longer needed.
        if was_unsaved && !self.tuning_unsaved {
            self.save_settings();
        }
    }

    fn warn_unsaved(&mut self, saved: std::io::Result<()>) {
        if let Err(error) = saved {
            self.state.warning = Some(format!("Could not save settings: {error}"));
        }
    }

    fn settings(&self) -> Settings {
        let input = self.state.input.clone();
        let tuning = (input.is_none() || self.tuning_unsaved)
            .then(|| (self.state.preset.clone(), self.tuning()));
        Settings::new(
            input,
            self.state.output.clone(),
            self.state.mute,
            self.previous_mics.clone(),
            hotkeys::saved(&self.state.hotkeys, &self.unknown_hotkeys),
            tuning,
            self.state.appearance,
        )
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
        mics.find(|d| is_cable_mic(d)).map(|d| d.id.clone())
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
            let name = (self.state.inputs.iter())
                .find(|d| d.id == cable)
                .map_or("CABLE Output", |d| d.name.as_str());
            self.state.warning = Some(format!(
                "Could not change the default microphone. Choose {name} in your apps"
            ));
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
                self.save_settings();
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
        let (devices, known) = (&self.devices, &mut self.hands_free);
        self.state.hands_free = (self.state.inputs.iter())
            .filter(|mic| {
                *known
                    .entry(mic.id.clone())
                    .or_insert_with(|| devices.hands_free(&mic.id))
            })
            .map(|mic| mic.id.clone())
            .collect();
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

    /// The chosen microphone is not listened to apart: let go of it first.
    fn restart(&mut self) {
        self.listeners.clear();
        self.open_streams();
        self.follow_default_mic();
        self.listen();
    }

    fn open_streams(&mut self) {
        // A recording ends with the audio it came from, keeping what it has.
        self.end_recording();
        self.recorder = None;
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
        let (recorder, recording) = clip::recorder();
        match open(
            self.devices.as_ref(),
            &input.id,
            &output.id,
            self.controls.clone(),
            self.levels.clone(),
            self.panicked.clone(),
            recording,
        ) {
            Ok((rate, streams)) => {
                self.rate = rate;
                self.streams = streams;
                self.recorder = Some(recorder);
                self.state.status = Status::Running;
                if self.state.hands_free.contains(&input.id) {
                    self.state.warning = Some(
                        "Bluetooth hands-free sounds low quality. Use a wired or USB microphone if you can"
                            .into(),
                    );
                }
            }
            Err(reason) => {
                self.state.status = Status::Failed;
                self.state.warning = Some(reason);
            }
        }
    }
}

/// Listening to every microphone, so the user sees which one they talk into.
impl Engine {
    /// The level of each microphone since the last call, in the order they are
    /// listed, while listening. The cable, and microphones that could not be
    /// opened, are left out. Reading them leaves [`Engine::meters`] alone.
    pub fn input_levels(&self) -> Vec<InputLevel> {
        if !self.listening {
            return Vec::new();
        }
        let chosen = self.state.input.as_ref().map(|mic| mic.id.as_str());
        let running = self.state.status == Status::Running;
        let level = |mic: &Device| {
            if running && Some(mic.id.as_str()) == chosen {
                let meter = self.levels.listened.take();
                return Some((Some(self.rate), meter));
            }
            let listener = self.listeners.iter().find(|l| l.id == mic.id)?;
            Some((listener.rate, listener.peak.take()))
        };
        (self.state.inputs.iter())
            .filter_map(|mic| {
                let (rate, meter) = level(mic)?;
                let id = mic.id.clone();
                Some(InputLevel { id, rate, meter })
            })
            .collect()
    }

    /// The microphones to listen to apart: all but the cable and the one the
    /// running audio already listens to.
    fn to_listen(&self) -> Vec<Device> {
        if !self.listening {
            return Vec::new();
        }
        let running = self.state.status == Status::Running;
        let chosen = (self.state.input.as_ref()).filter(|_| running);
        (self.state.inputs.iter())
            .filter(|mic| !is_cable_mic(mic) && Some(mic.id.as_str()) != chosen.map(|c| c.id.as_str()))
            .cloned()
            .collect()
    }

    /// Opens the microphones to listen to, or closes them all when not listening.
    fn listen(&mut self) {
        self.listeners.clear();
        self.levels.listened.take_value();
        let mics = self.to_listen();
        self.listened = mics.iter().map(|mic| mic.id.clone()).collect();
        for mic in mics {
            let peak = Arc::new(Peak::default());
            let heard = peak.clone();
            let on_audio = Box::new(move |data: &[f32], _: usize| {
                heard.add(data);
            });
            // One that cannot be opened is left out.
            if let Ok(stream) = self.devices.capture(&mic.id, on_audio) {
                self.listeners.push(Listener {
                    rate: self.devices.input_rate(&mic.id).ok(),
                    id: mic.id,
                    peak,
                    _stream: stream,
                });
            }
        }
    }

    /// Listens again when microphones came or went.
    fn keep_listening(&mut self) {
        let wanted = self.to_listen().into_iter().map(|mic| mic.id);
        if !wanted.eq(self.listened.iter().cloned()) {
            self.listen();
        }
    }
}

/// Global hotkeys. The system's are asked for only from here, so the app calls
/// the engine for hotkey commands where asking cannot wait on itself.
impl Engine {
    /// Hands over the system's hotkeys and asks it for every hotkey's keys.
    /// Those another app holds are marked as not available.
    pub fn use_hotkeys(&mut self, hotkeys: impl Hotkeys + 'static) {
        for hotkey in self.state.hotkeys.iter().filter(|h| h.available) {
            self.hotkeys.unregister(&hotkey.keys);
        }
        self.hotkeys = Box::new(hotkeys);
        for hotkey in &mut self.state.hotkeys {
            hotkey.available = self.hotkeys.register(&hotkey.keys).is_ok();
        }
    }

    /// The old keys keep working until the new ones are taken.
    fn set_hotkey(&mut self, action: HotkeyAction, keys: &str) {
        self.state.recording_hotkey = None;
        self.hotkey_refusal = None;
        let keys = match hotkeys::normalize(keys) {
            Ok(keys) => keys,
            Err(problem) => {
                self.hotkey_refusal = Some(problem);
                return;
            }
        };
        if let Some(problem) = hotkeys::refusal(&self.state.hotkeys, action, &keys) {
            self.hotkey_refusal = Some(problem);
            return;
        }
        let Some(index) = self.state.hotkeys.iter().position(|h| h.action == action) else {
            return;
        };
        let old = self.state.hotkeys[index].clone();
        if old.keys == keys && old.available {
            return;
        }
        if self.hotkeys.register(&keys).is_err() {
            self.hotkey_refusal = Some(hotkeys::held_by_another_app(&keys));
            return;
        }
        if old.available && old.keys != keys {
            self.hotkeys.unregister(&old.keys);
        }
        self.state.hotkeys[index] = Hotkey {
            action,
            keys,
            available: true,
        };
        self.save_settings();
    }

    fn press_hotkey(&mut self, keys: &str) {
        let Ok(keys) = hotkeys::normalize(keys) else {
            return;
        };
        if let Some(action) = self.state.recording_hotkey {
            self.set_hotkey(action, &keys);
            return;
        }
        let pressed = self
            .state
            .hotkeys
            .iter()
            .find(|h| h.keys == keys && h.available);
        let Some(action) = pressed.map(|h| h.action) else {
            return;
        };
        let state = &self.state;
        self.send(match action {
            HotkeyAction::Noise => Command::SetNoise(!state.noise),
            HotkeyAction::Mute => Command::SetMute(!state.mute),
            HotkeyAction::NextPreset => Command::NextPreset,
            HotkeyAction::Bypass => Command::SetBypass(!state.bypass),
        });
    }
}

/// The test clip. It plays on the speakers or headphones, never on the cable,
/// and leaves the running audio alone.
impl Engine {
    fn record_clip(&mut self) {
        self.delete_clip();
        let (Some(recorder), Status::Running) = (&mut self.recorder, self.state.status) else {
            self.state.clip_problem = Some(match self.state.input {
                None => "Choose a microphone to record".into(),
                Some(_) => "The microphone is not running".into(),
            });
            return;
        };
        let take = Arc::new(clip::Take::new(self.rate));
        match recorder.send(take.clone()) {
            Ok(()) => self.clip = Some(take),
            Err(()) => self.state.clip_problem = Some("The microphone is not responding".into()),
        }
    }

    fn stop_clip(&mut self) {
        self.player = None;
        self.end_recording();
    }

    /// Keeps what was recorded; a clip with nothing in it is no clip.
    fn end_recording(&mut self) {
        if let Some(take) = &self.clip {
            take.stop();
            if take.frames() == 0 {
                self.delete_clip();
            }
        }
    }

    fn play_clip(&mut self) {
        self.stop_clip();
        let Some(take) = self.clip.clone() else {
            return;
        };
        let Some(device) = self.speakers() else {
            self.state.clip_problem = Some("No speakers or headphones found".into());
            return;
        };
        let playing = Arc::new(clip::Playing::new(self.clip_processed, take.frames()));
        let fill = clip::player(take.clone(), playing.clone());
        match self.devices.playback(&device.id, take.rate, fill) {
            Ok(stream) => {
                self.player = Some(Player {
                    stream,
                    device,
                    playing,
                })
            }
            Err(reason) => {
                self.state.clip_problem = Some(format!("Could not play the clip: {reason}"))
            }
        }
    }

    /// The system's default output, unless that is the cable; then the first
    /// other output.
    fn speakers(&self) -> Option<Device> {
        let outputs = &self.state.outputs;
        let default = self.devices.default_output();
        let default = default.and_then(|id| find(outputs, &id));
        default
            .filter(|d| !is_cable(d))
            .or_else(|| outputs.iter().find(|d| !is_cable(d)).cloned())
    }

    /// Wipes the sound at once. The memory goes back as soon as the running
    /// audio lets go of it, at most one block later.
    fn delete_clip(&mut self) {
        self.player = None;
        if let Some(take) = self.clip.take() {
            take.clear();
        }
        if let Some(recorder) = &mut self.recorder {
            recorder.collect();
        }
    }

    /// Lets go of the speakers when the clip has ended or they are gone.
    fn watch_clip(&mut self) {
        if let Some(recorder) = &mut self.recorder {
            recorder.collect();
        }
        let Some(player) = &self.player else {
            return;
        };
        let gone = !self.state.outputs.iter().any(|d| d.id == player.device.id);
        if gone {
            self.state.clip_problem = Some(format!("{} is not connected", player.device.name));
        } else if player.stream.failed() {
            self.state.clip_problem = Some(format!("{} stopped playing", player.device.name));
        } else if self.clip_playing() {
            return;
        }
        self.player = None;
    }

    fn clip_playing(&self) -> bool {
        self.player
            .as_ref()
            .is_some_and(|player| !player.playing.done())
    }

    fn clip_state(&self) -> Option<ClipState> {
        let take = self.clip.as_ref()?;
        let rate = take.rate as f32;
        let position = self
            .player
            .as_ref()
            .map_or(0, |player| player.playing.position());
        Some(ClipState {
            recording: take.recording(),
            playing: self.clip_playing(),
            seconds: take.frames() as f32 / rate,
            limit_seconds: clip::MAX_SECONDS as f32,
            position: position as f32 / rate,
            peaks: take.peaks(self.clip_processed),
        })
    }
}

/// Gives apps their previous default microphone back without starting audio,
/// for when Hushy is uninstalled.
pub fn restore_default_mic(devices: impl Devices + 'static, settings_dir: impl Into<PathBuf>) {
    let mut engine = Engine::unstarted(devices, settings_dir.into());
    engine.list_devices();
    engine.restore_default_mic();
}

fn tray_icon(state: &State) -> TrayIcon {
    if state.status != Status::Running || state.cable.is_none() {
        TrayIcon::Error
    } else if state.mute {
        TrayIcon::Muted
    } else if state.bypass {
        TrayIcon::Bypass
    } else {
        TrayIcon::On
    }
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

/// The cable's end that apps record from, which is never a microphone to choose.
fn is_cable_mic(device: &Device) -> bool {
    device.name.starts_with("CABLE Output") || device.name.starts_with("BlackHole")
}

fn open(
    devices: &dyn Devices,
    input: &str,
    output: &str,
    controls: Arc<Controls>,
    levels: Arc<Levels>,
    panicked: Arc<AtomicBool>,
    recorder: clip::Recorder,
) -> Result<(u32, Vec<Box<dyn Stream>>), String> {
    let rate = devices.input_rate(input)?;
    let (on_audio, fill) = pipe::pipe(rate, controls, levels, recorder);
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
