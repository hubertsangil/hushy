//! Global hotkeys: keys that act while another app has the focus. The engine
//! keeps which keys do what and asks the system for them through [`Hotkeys`];
//! the app passes the keys pressed back with `Command::PressHotkey`.
//!
//! Keys are written one way everywhere, in the files and between the engine
//! and the app: modifiers first, in the order Ctrl, Alt, Shift, Super, then one
//! key, joined by `+`, as in `Ctrl+Alt+N`. Super is the Windows key, or
//! Command on macOS.

use std::collections::BTreeMap;

/// The boundary between the engine and the system's global hotkeys, so tests
/// can use fake ones.
pub trait Hotkeys: Send {
    /// Makes the keys act from any app. Fails when another app or the system
    /// holds them.
    fn register(&mut self, keys: &str) -> Result<(), String>;
    fn unregister(&mut self, keys: &str);
}

/// Until the app hands the engine the system's hotkeys: every key is
/// available, and none acts.
pub(crate) struct NoHotkeys;

impl Hotkeys for NoHotkeys {
    fn register(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn unregister(&mut self, _: &str) {}
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyAction {
    /// Turns noise cancellation on or off.
    Noise,
    /// Mutes or unmutes.
    Mute,
    /// Moves to the next preset.
    NextPreset,
    /// Turns bypass on or off.
    Bypass,
}

impl HotkeyAction {
    /// In the order Settings lists them.
    pub const ALL: [Self; 4] = [Self::Noise, Self::Mute, Self::NextPreset, Self::Bypass];

    /// The same keys on macOS, where they read Control+Option.
    fn default_keys(self) -> &'static str {
        match self {
            Self::Noise => "Ctrl+Alt+N",
            Self::Mute => "Ctrl+Alt+M",
            Self::NextPreset => "Ctrl+Alt+P",
            Self::Bypass => "Ctrl+Alt+B",
        }
    }

    /// As the settings file names it, the same as in the commands.
    fn key(self) -> &'static str {
        match self {
            Self::Noise => "noise",
            Self::Mute => "mute",
            Self::NextPreset => "next_preset",
            Self::Bypass => "bypass",
        }
    }

    /// As Settings names it.
    fn name(self) -> &'static str {
        match self {
            Self::Noise => "Noise cancel",
            Self::Mute => "Mute mic",
            Self::NextPreset => "Next preset",
            Self::Bypass => "Bypass",
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Hotkey {
    pub action: HotkeyAction,
    pub keys: String,
    /// False when another app held the keys as Hushy started: they do nothing
    /// until the user chooses others, or the same ones again.
    pub available: bool,
}

/// The hotkeys as Hushy starts: the saved keys, or the defaults for those not
/// saved or not readable.
pub(crate) fn load(saved: &BTreeMap<String, String>) -> Vec<Hotkey> {
    let hotkey = |action: HotkeyAction, keys: Option<String>| Hotkey {
        action,
        keys: keys.unwrap_or_else(|| action.default_keys().to_owned()),
        available: true,
    };
    let read = |action: HotkeyAction| {
        saved
            .get(action.key())
            .and_then(|keys| normalize(keys).ok())
    };
    let hotkeys: Vec<Hotkey> = HotkeyAction::ALL
        .into_iter()
        .map(|action| hotkey(action, read(action)))
        .collect();
    // Two actions never share keys, even in a file changed by hand.
    let mut keys: Vec<&str> = hotkeys.iter().map(|h| h.keys.as_str()).collect();
    keys.sort_unstable();
    keys.dedup();
    if keys.len() < hotkeys.len() {
        return HotkeyAction::ALL
            .map(|action| hotkey(action, None))
            .to_vec();
    }
    hotkeys
}

/// Entries for actions this version does not know, from a newer version: kept
/// as they are, so going back and forth loses nothing.
pub(crate) fn unknown(saved: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let known = |name: &String| HotkeyAction::ALL.iter().any(|a| a.key() == name);
    saved
        .iter()
        .filter(|(name, _)| !known(name))
        .map(|(name, keys)| (name.clone(), keys.clone()))
        .collect()
}

/// What the settings file keeps, with the entries of unknown actions.
pub(crate) fn saved(
    hotkeys: &[Hotkey],
    unknown: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut saved = unknown.clone();
    saved.extend(
        hotkeys
            .iter()
            .map(|h| (h.action.key().to_owned(), h.keys.clone())),
    );
    saved
}

/// Says why keys are not taken.
pub(crate) fn refusal(hotkeys: &[Hotkey], action: HotkeyAction, keys: &str) -> Option<String> {
    let other = hotkeys
        .iter()
        .find(|h| h.action != action && h.keys == keys)?;
    Some(format!(
        "! {} is already the {} hotkey. Choose different keys.",
        shown(keys),
        other.action.name()
    ))
}

pub(crate) fn held_by_another_app(keys: &str) -> String {
    format!(
        "! {} is used by another app. Choose different keys.",
        shown(keys)
    )
}

/// Names the hotkeys another app held as Hushy started.
pub(crate) fn unavailable(hotkeys: &[Hotkey]) -> Option<String> {
    let keys: Vec<String> = hotkeys
        .iter()
        .filter(|h| !h.available)
        .map(|h| shown(&h.keys))
        .collect();
    match keys.as_slice() {
        [] => None,
        [one] => Some(format!(
            "! {one} is used by another app. Choose different keys."
        )),
        [rest @ .., last] => Some(format!(
            "! {} and {last} are used by other apps. Choose different keys.",
            rest.join(", ")
        )),
    }
}

/// Keys written the one way, or a sentence saying what is wrong with them.
pub(crate) fn normalize(keys: &str) -> Result<String, String> {
    let wrong = || {
        if cfg!(target_os = "macos") {
            "! A hotkey needs Control, Option or Command, and one more key.".to_owned()
        } else {
            "! A hotkey needs Ctrl, Alt or Win, and one more key.".to_owned()
        }
    };
    let mut modifiers = [false; 4];
    let mut key = None;
    for token in keys.split('+').map(str::trim) {
        if key.is_some() {
            return Err(wrong());
        }
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers[0] = true,
            "alt" | "option" => modifiers[1] = true,
            "shift" => modifiers[2] = true,
            "super" | "win" | "cmd" | "command" | "meta" => modifiers[3] = true,
            other => key = Some(key_name(other).ok_or_else(wrong)?),
        }
    }
    let key = key.ok_or_else(wrong)?;
    // Shift alone would take a capital letter from every app.
    if !(modifiers[0] || modifiers[1] || modifiers[3]) {
        return Err(wrong());
    }
    let names = ["Ctrl", "Alt", "Shift", "Super"];
    let mut parts: Vec<&str> = names
        .iter()
        .zip(modifiers)
        .filter_map(|(name, on)| on.then_some(*name))
        .collect();
    parts.push(&key);
    Ok(parts.join("+"))
}

/// The keys that can follow the modifiers, as written in the files.
fn key_name(key: &str) -> Option<String> {
    let named = [
        "Space", "Up", "Down", "Left", "Right", "Home", "End", "PageUp", "PageDown", "Insert",
        "Delete",
    ];
    if let Some(name) = named.iter().find(|n| n.eq_ignore_ascii_case(key)) {
        return Some((*name).to_owned());
    }
    let arrow = key.strip_prefix("arrow");
    if let Some(name) = arrow.and_then(key_name) {
        return Some(name);
    }
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c.to_ascii_uppercase().to_string()),
        (Some('f'), Some(_)) => {
            let number: u8 = key[1..].parse().ok()?;
            (1..=12)
                .contains(&number)
                .then(|| format!("F{number}"))
                .filter(|_| !key[1..].starts_with('0'))
        }
        _ => None,
    }
}

/// Keys as the user reads them on this system.
pub(crate) fn shown(keys: &str) -> String {
    let names: [(&str, &str); 3] = if cfg!(target_os = "macos") {
        [("Ctrl", "Control"), ("Alt", "Option"), ("Super", "Command")]
    } else {
        [("Ctrl", "Ctrl"), ("Alt", "Alt"), ("Super", "Win")]
    };
    keys.split('+')
        .map(|part| {
            names
                .iter()
                .find(|(name, _)| *name == part)
                .map_or(part, |(_, shown)| shown)
        })
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_names_each_action_as_the_commands_do() {
        for action in HotkeyAction::ALL {
            let named = serde_json::to_value(action).unwrap();
            assert_eq!(named, action.key());
        }
    }

    #[test]
    fn keys_are_written_one_way() {
        assert_eq!(normalize("ctrl+alt+n").unwrap(), "Ctrl+Alt+N");
        assert_eq!(normalize("Alt + Control + f5").unwrap(), "Ctrl+Alt+F5");
        assert_eq!(normalize("Win+ArrowUp").unwrap(), "Super+Up");
        assert_eq!(normalize("Ctrl+Alt+7").unwrap(), "Ctrl+Alt+7");
        assert!(normalize("Ctrl+F13").is_err());
        assert!(normalize("Ctrl+F01").is_err());
        assert!(normalize("Ctrl+Alt+Escape").is_err());
    }

    #[test]
    fn saved_keys_used_twice_go_back_to_the_defaults() {
        let saved = BTreeMap::from([
            ("noise".to_owned(), "Ctrl+Alt+M".to_owned()),
            ("mute".to_owned(), "Ctrl+Alt+M".to_owned()),
        ]);

        let hotkeys = load(&saved);

        let keys: Vec<_> = hotkeys.iter().map(|h| h.keys.as_str()).collect();
        assert_eq!(
            keys,
            ["Ctrl+Alt+N", "Ctrl+Alt+M", "Ctrl+Alt+P", "Ctrl+Alt+B"]
        );
    }
}
