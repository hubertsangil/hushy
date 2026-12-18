//! Presets: named sets of processing settings, kept in `presets.json` in the
//! settings folder, in the order the user sees them. One is always in use, and
//! changes to the settings go into it.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, io};

use crate::settings::{self, Tuning};

/// A preset as the window lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Preset {
    pub id: String,
    pub name: String,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Stored {
    pub id: String,
    pub name: String,
    pub tuning: Tuning,
}

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Presets {
    presets: Vec<Stored>,
}

const FILE: &str = "presets.json";
/// The longest name kept, in characters.
const NAME_LENGTH: usize = 40;
pub(crate) const FIRST_NAME: &str = "Calls";
/// The sound an earlier version of Hushy was set to.
pub(crate) const OLD_NAME: &str = "My old setup";

pub(crate) enum Loaded {
    Found(Presets),
    /// No file: from before presets, or the first start.
    Missing,
    /// A file that is there but cannot be read now, as when another program
    /// holds it. It must not be written over.
    Unreadable(String),
}

impl Presets {
    /// A file that cannot be read is moved aside, so that a new one does not
    /// replace what the user might still get back.
    pub fn load(dir: &Path) -> Loaded {
        let path = dir.join(FILE);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Loaded::Missing,
            Err(error) => {
                return Loaded::Unreadable(format!(
                    "Could not read presets: {error}. Changes to presets are not saved until Hushy starts again"
                ));
            }
        };
        match serde_json::from_slice::<Self>(&bytes) {
            Ok(presets) if !presets.presets.is_empty() => Loaded::Found(presets),
            _ => {
                let aside = dir.join(format!("presets.damaged-{}.json", unique_id()));
                let _ = fs::rename(&path, aside);
                Loaded::Missing
            }
        }
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        settings::write(&dir.join(FILE), self)
    }

    pub fn list(&self) -> Vec<Preset> {
        let preset = |p: &Stored| Preset {
            id: p.id.clone(),
            name: p.name.clone(),
        };
        self.presets.iter().map(preset).collect()
    }

    pub fn get(&self, id: &str) -> Option<&Stored> {
        self.presets.iter().find(|p| p.id == id)
    }

    /// The presets with exactly this sound.
    pub fn matching(&self, tuning: &Tuning) -> impl Iterator<Item = &Stored> {
        let tuning = tuning.clone().in_range();
        self.presets
            .iter()
            .filter(move |p| p.tuning.clone().in_range() == tuning)
    }

    pub fn first(&self) -> &Stored {
        &self.presets[0]
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.presets.iter().position(|p| p.id == id)
    }

    /// The preset after this one, back to the first after the last.
    pub fn after(&self, id: Option<&str>) -> &Stored {
        let next = id.and_then(|id| self.index(id)).map_or(0, |i| i + 1);
        &self.presets[next % self.presets.len()]
    }

    /// Adds a preset at `at`, or at the end, and gives its id.
    pub fn add(&mut self, name: &str, tuning: Tuning, at: Option<usize>) -> String {
        let mut id = unique_id();
        while self.get(&id).is_some() {
            id.push('0');
        }
        let preset = Stored {
            id: id.clone(),
            name: self.free_name(name, None),
            tuning: tuning.in_range(),
        };
        let at = at.unwrap_or(self.presets.len()).min(self.presets.len());
        self.presets.insert(at, preset);
        id
    }

    /// Adds a copy right after the preset, and gives its id.
    pub fn duplicate(&mut self, id: &str) -> Option<String> {
        let at = self.index(id)?;
        let original = self.presets[at].clone();
        let name = format!("{} copy", original.name);
        Some(self.add(&name, original.tuning, Some(at + 1)))
    }

    /// A name of only spaces leaves the old one.
    pub fn rename(&mut self, id: &str, name: &str) {
        let Some(at) = self.index(id) else {
            return;
        };
        if clean(name).is_empty() {
            return;
        }
        self.presets[at].name = self.free_name(name, Some(id));
    }

    /// The last preset cannot be removed: one is always in use.
    pub fn remove(&mut self, id: &str) -> bool {
        match self.index(id) {
            Some(at) if self.presets.len() > 1 => {
                self.presets.remove(at);
                true
            }
            _ => false,
        }
    }

    pub fn set_tuning(&mut self, id: &str, tuning: &Tuning) {
        if let Some(at) = self.index(id) {
            self.presets[at].tuning = tuning.clone();
        }
    }

    /// The name cleaned up, with a number added if another preset has it.
    fn free_name(&self, wanted: &str, except: Option<&str>) -> String {
        let wanted = match clean(wanted) {
            name if name.is_empty() => "Preset".to_owned(),
            name => name,
        };
        let taken = |name: &str| {
            self.presets
                .iter()
                .any(|p| Some(p.id.as_str()) != except && p.name.eq_ignore_ascii_case(name))
        };
        if !taken(&wanted) {
            return wanted;
        }
        (2..)
            .map(|n| format!("{wanted} {n}"))
            .find(|name| !taken(name))
            .expect("a free number")
    }
}

/// Without spaces around it or control characters, and not too long.
fn clean(name: &str) -> String {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    name.trim()
        .chars()
        .take(NAME_LENGTH)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// Different from any id made before, even by a file that was lost, so a
/// microphone never finds a different preset under its old id.
fn unique_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{:x}", now.as_nanos())
}

/// The newest preset file format this version reads.
const FILE_VERSION: u32 = 1;

/// One preset in a file of its own, to move between computers.
#[derive(serde::Serialize, serde::Deserialize)]
struct PresetFile {
    /// Tells a preset from any other file. Its value is the format's version.
    hushy_preset: u32,
    name: String,
    tuning: Tuning,
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

pub(crate) fn export(path: &Path, preset: &Stored) -> Result<(), String> {
    let file = PresetFile {
        hushy_preset: FILE_VERSION,
        name: preset.name.clone(),
        tuning: preset.tuning.clone(),
    };
    settings::write(path, &file)
        .map_err(|error| format!("Could not save {}: {error}", file_name(path)))
}

/// The name and tuning in a preset file.
pub(crate) fn import(path: &Path) -> Result<(String, Tuning), String> {
    let name = file_name(path);
    let bytes = fs::read(path).map_err(|error| format!("Could not open {name}: {error}"))?;
    match serde_json::from_slice::<PresetFile>(&bytes) {
        Ok(file) if file.hushy_preset > FILE_VERSION => {
            Err(format!("{name} was made by a newer version of Hushy"))
        }
        Ok(file) => Ok((file.name, file.tuning)),
        Err(_) => Err(format!("{name} is not a Hushy preset")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_cleaned_and_shortened() {
        assert_eq!(clean("  Calls\n "), "Calls");
        assert_eq!(clean(&"a".repeat(60)).len(), NAME_LENGTH);
    }

    #[test]
    fn ids_are_never_reused() {
        let mut presets = Presets::default();
        let first = presets.add("A", Tuning::default(), None);
        let second = presets.add("B", Tuning::default(), None);
        assert_ne!(first, second);
    }
}
