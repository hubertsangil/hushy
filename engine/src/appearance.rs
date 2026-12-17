//! How the window and the tray popup look. The engine only remembers it, in
//! the settings file, the same for every microphone; the windows show it.

/// Dark unless the user chose another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    /// Follows the computer's light or dark setting, also when it changes.
    System,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Appearance {
    /// Read leniently: a theme this version does not know reads as dark,
    /// rather than losing the rest of the settings file.
    #[serde(default, deserialize_with = "lenient")]
    pub theme: Theme,
    /// Brighter secondary text, and outlines on the controls.
    #[serde(default, deserialize_with = "lenient")]
    pub high_contrast: bool,
    /// The mic mesh stays still; the meters still show the level.
    #[serde(default, deserialize_with = "lenient")]
    pub reduce_motion: bool,
}

/// The value, or its default when it is not one.
fn lenient<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned + Default,
{
    let value = <serde_json::Value as serde::Deserialize>::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}
