//! What the engine remembers between runs, in the settings folder:
//!
//! - `settings.json`: the chosen devices, mute, the hotkeys, the default
//!   microphones Hushy replaced, and how the window looks.
//! - `mics/<key>.json`: how the audio is tuned for one microphone, and the
//!   preset it uses.
//! - `presets.json`: the presets, see [`crate::presets`].
//!
//! Every file is written beside itself and then renamed over the old one, so a
//! write that stops part way leaves the previous version intact.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::Serialize;

use crate::eq::{BANDS, default_bands};
use crate::{Appearance, Band, Compressor, DefaultMics, Device, FilterType, Gate, Limiter};

/// How the audio is tuned: everything a microphone remembers.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Tuning {
    /// Noise cancellation, on unless the user turned it off.
    #[serde(default = "on")]
    pub noise: bool,
    /// Noise cancellation strength, in percent.
    #[serde(default = "full")]
    pub strength: f32,
    #[serde(default)]
    pub gain_db: f32,
    #[serde(default = "on")]
    pub gain_on: bool,
    #[serde(default = "on")]
    pub eq_on: bool,
    #[serde(default = "default_bands")]
    pub eq: [Band; BANDS],
    /// Off unless the user turned it on.
    #[serde(default)]
    pub gate_on: bool,
    #[serde(default)]
    pub gate: Gate,
    /// Off unless the user turned it on.
    #[serde(default)]
    pub compressor_on: bool,
    #[serde(default)]
    pub compressor: Compressor,
    /// Off unless the user turned it on.
    #[serde(default)]
    pub limiter_on: bool,
    #[serde(default)]
    pub limiter: Limiter,
    #[serde(default)]
    pub tone: f32,
    #[serde(default)]
    pub room: f32,
}

fn on() -> bool {
    true
}

fn full() -> f32 {
    100.0
}

impl Default for Tuning {
    fn default() -> Self {
        Self {
            noise: on(),
            strength: full(),
            gain_db: 0.0,
            gain_on: on(),
            eq_on: on(),
            eq: default_bands(),
            gate_on: false,
            gate: Gate::default(),
            compressor_on: false,
            compressor: Compressor::default(),
            limiter_on: false,
            limiter: Limiter::default(),
            tone: 0.0,
            room: 0.0,
        }
    }
}

impl Tuning {
    /// The first preset: the sound of the setup Hushy replaces. Noise
    /// cancellation, +6 dB gain and -7 dB at 6 kHz with a Q of 0.71.
    pub fn first() -> Self {
        let mut eq = default_bands();
        // The peak nearest 6 kHz.
        eq[3] = Band {
            kind: FilterType::Peak,
            frequency: 6000.0,
            gain_db: -7.0,
            q: 0.71,
        };
        Self {
            gain_db: 6.0,
            eq,
            ..Self::default()
        }
    }

    /// The same tuning with each value in its range.
    pub fn in_range(self) -> Self {
        Self {
            strength: crate::strength_in_range(self.strength),
            gain_db: crate::gain_in_range(self.gain_db),
            eq: self.eq.map(Band::in_range),
            gate: self.gate.in_range(),
            compressor: self.compressor.in_range(),
            limiter: self.limiter.in_range(),
            tone: crate::tone_in_range(self.tone),
            room: crate::room_in_range(self.room),
            ..self
        }
    }
}

/// Files without a version are from before the tuning moved to the microphones.
const VERSION: u32 = 2;

#[derive(Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Settings {
    #[serde(default)]
    version: u32,
    pub input: Option<Device>,
    pub output: Option<Device>,
    /// Remembered, so that a restart never puts a muted user live. The same
    /// for every microphone.
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub previous_mics: Option<DefaultMics>,
    /// The keys of each hotkey, by action; an action missing here has its
    /// default keys. Read leniently: an entry that is not keys is left out
    /// rather than losing the rest of the file.
    #[serde(default, deserialize_with = "lenient")]
    pub hotkeys: BTreeMap<String, String>,
    /// The tuning while no microphone is chosen. The first microphone chosen
    /// that has no tuning of its own takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tuning: Option<Tuning>,
    /// The preset that tuning belongs to, kept with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    /// Missing from files of earlier versions, which then read as the defaults.
    #[serde(flatten)]
    pub appearance: Appearance,
}

const FILE: &str = "settings.json";

/// The entries whose value is text; anything else reads as nothing.
fn lenient<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<String, String>, D::Error> {
    let value = <serde_json::Value as serde::Deserialize>::deserialize(deserializer)?;
    let serde_json::Value::Object(entries) = value else {
        return Ok(BTreeMap::new());
    };
    Ok(entries
        .into_iter()
        .filter_map(|(name, value)| Some((name, value.as_str()?.to_owned())))
        .collect())
}

impl Settings {
    pub fn new(
        input: Option<Device>,
        output: Option<Device>,
        mute: bool,
        previous_mics: Option<DefaultMics>,
        hotkeys: BTreeMap<String, String>,
        tuning: Option<(Option<String>, Tuning)>,
        appearance: Appearance,
    ) -> Self {
        let (preset, tuning) = tuning.unzip();
        Self {
            version: VERSION,
            input,
            output,
            mute,
            previous_mics,
            hotkeys,
            tuning,
            preset: preset.flatten(),
            appearance,
        }
    }

    /// A missing or unreadable file means nothing has been chosen. A file from
    /// an earlier version gives its tuning to the microphone it was chosen with.
    pub fn load(dir: &Path) -> Self {
        let Ok(bytes) = fs::read(dir.join(FILE)) else {
            return Self::default();
        };
        let Ok(mut settings) = serde_json::from_slice::<Self>(&bytes) else {
            return Self::default();
        };
        if settings.version < VERSION {
            // The tuning was kept beside the devices, under the same names.
            let tuning = serde_json::from_slice(&bytes).unwrap_or_default();
            settings.upgrade(dir, tuning);
        }
        settings
    }

    fn upgrade(&mut self, dir: &Path, tuning: Tuning) {
        match &self.input {
            Some(mic) if load_tuning(dir, &mic.id).is_none() => {
                if save_tuning(dir, mic, None, &tuning).is_err() {
                    // The old file stays as it is, to try again at the next start.
                    self.tuning = Some(tuning);
                    return;
                }
            }
            Some(_) => {}
            None => self.tuning = Some(tuning),
        }
        self.version = VERSION;
        // A failure leaves the old file, which the next start reads again.
        let _ = self.save(dir);
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        write(&dir.join(FILE), self)
    }
}

/// One microphone's file. The id is kept in it, as its name is made from the id.
#[derive(serde::Serialize, serde::Deserialize)]
struct MicFile {
    mic: String,
    /// Only to help a person who reads the file.
    #[serde(default)]
    name: String,
    /// None in files from before presets.
    #[serde(default)]
    preset: Option<String>,
    tuning: Tuning,
}

/// The preset and tuning remembered for a microphone, if it has them.
pub(crate) fn load_tuning(dir: &Path, mic: &str) -> Option<(Option<String>, Tuning)> {
    let bytes = fs::read(mic_path(dir, mic)).ok()?;
    let file: MicFile = serde_json::from_slice(&bytes).ok()?;
    (file.mic == mic).then_some((file.preset, file.tuning))
}

pub(crate) fn save_tuning(
    dir: &Path,
    mic: &Device,
    preset: Option<&str>,
    tuning: &Tuning,
) -> io::Result<()> {
    let file = MicFile {
        mic: mic.id.clone(),
        name: mic.name.clone(),
        preset: preset.map(str::to_owned),
        tuning: tuning.clone(),
    };
    write(&mic_path(dir, &mic.id), &file)
}

/// Moves every microphone that used a preset to another one, with its tuning.
/// A file that cannot be read or written is left: at its next selection the
/// microphone keeps its own tuning.
pub(crate) fn move_mics(dir: &Path, from: &str, to: &str, tuning: &Tuning) {
    for (path, mut file) in mic_files(dir) {
        if file.preset.as_deref() == Some(from) {
            file.preset = Some(to.to_owned());
            file.tuning = tuning.clone();
            let _ = write(&path, &file);
        }
    }
}

/// Whether a microphone other than `except` uses the preset.
pub(crate) fn preset_used(dir: &Path, preset: &str, except: &str) -> bool {
    mic_files(dir).any(|(_, file)| file.mic != except && file.preset.as_deref() == Some(preset))
}

/// Every microphone file that can be read.
fn mic_files(dir: &Path) -> impl Iterator<Item = (PathBuf, MicFile)> {
    let entries = fs::read_dir(dir.join("mics")).into_iter().flatten();
    entries.filter_map(|entry| {
        let path = entry.ok()?.path();
        if path.extension().is_none_or(|e| e != "json") {
            return None;
        }
        let file = serde_json::from_slice(&fs::read(&path).ok()?).ok()?;
        Some((path, file))
    })
}

/// Device ids can hold characters a file name cannot, so the name is a hash of
/// the id. FNV-1a, because it gives the same name on every computer and with
/// every version of Rust.
fn mic_path(dir: &Path, mic: &str) -> PathBuf {
    let hash = mic.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    dir.join("mics").join(format!("{hash:016x}.json"))
}

/// Writes beside the file, then renames over it, so an interrupted write
/// leaves the previous version intact.
pub(crate) fn write(path: &Path, value: &impl Serialize) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    let mut file = fs::File::create(&partial)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    file.sync_all()?;
    drop(file);
    fs::rename(partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_microphone_always_gets_the_same_file() {
        let dir = Path::new("x");
        assert_eq!(mic_path(dir, "usb"), mic_path(dir, "usb"));
        assert_ne!(mic_path(dir, "usb"), mic_path(dir, "webcam"));
        // Fixed, so files written by one version are found by the next.
        assert_eq!(
            mic_path(dir, ""),
            dir.join("mics").join("cbf29ce484222325.json")
        );
    }
}
