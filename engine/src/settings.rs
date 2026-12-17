//! What the engine remembers between runs: the chosen devices, the noise and mute
//! switches and the default microphones it replaced.

use std::path::Path;
use std::{fs, io};

use crate::{DefaultMics, Device};

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct Settings {
    pub input: Option<Device>,
    pub output: Option<Device>,
    /// Noise cancellation, on unless the user turned it off.
    #[serde(default = "on")]
    pub noise: bool,
    /// Remembered, so that a restart never puts a muted user live.
    #[serde(default)]
    pub mute: bool,
    #[serde(default)]
    pub previous_mics: Option<DefaultMics>,
}

fn on() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            input: None,
            output: None,
            noise: on(),
            mute: false,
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
