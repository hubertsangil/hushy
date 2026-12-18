//! What the engine remembers between runs: the chosen devices, how the audio is
//! tuned and the default microphones it replaced.

use std::path::Path;
use std::{fs, io};

use crate::eq::{BANDS, default_bands};
use crate::{Band, Compressor, DefaultMics, Device, Gate, Limiter};

#[derive(PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Settings {
    pub input: Option<Device>,
    pub output: Option<Device>,
    /// Noise cancellation, on unless the user turned it off.
    #[serde(default = "on")]
    pub noise: bool,
    /// Remembered, so that a restart never puts a muted user live.
    #[serde(default)]
    pub mute: bool,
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
    #[serde(default)]
    pub previous_mics: Option<DefaultMics>,
}

fn on() -> bool {
    true
}

fn full() -> f32 {
    100.0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input: None,
            output: None,
            noise: on(),
            mute: false,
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
            previous_mics: None,
        }
    }
}

const FILE: &str = "settings.json";

impl Settings {
    /// A missing or unreadable file means nothing has been chosen.
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// Writes beside the file, then renames over it, so an interrupted write
    /// leaves the previous version intact.
    pub fn save(&self, dir: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let partial = dir.join("settings.json.partial");
        let mut file = fs::File::create(&partial)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.sync_all()?;
        fs::rename(partial, dir.join(FILE))
    }
}
