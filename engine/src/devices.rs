//! The boundary between the engine and the sound devices, so tests can use fake ones.

/// Receives captured audio as interleaved samples and the channel count.
pub type CaptureFn = Box<dyn FnMut(&[f32], usize) + Send>;
/// Fills an interleaved playback buffer with the given channel count.
pub type PlaybackFn = Box<dyn FnMut(&mut [f32], usize) + Send>;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// The default microphones, by device id: the one apps record from, and the one
/// call apps record from.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DefaultMics {
    pub device: Option<String>,
    pub communications: Option<String>,
}

/// An open stream. Dropping it stops the audio.
pub trait Stream: Send {
    /// Whether the stream has stopped working and must be opened again.
    fn failed(&self) -> bool;
}

pub trait Devices: Send {
    fn default_mics(&self) -> DefaultMics;
    /// Changes the defaults named in `mics`; a `None` is left as it is.
    fn set_default_mics(&self, mics: &DefaultMics) -> Result<(), String>;
    /// The id of the output the system plays sound on, if there is one.
    fn default_output(&self) -> Option<String>;
    /// Whether a microphone is a Bluetooth headset's hands-free one, which
    /// sends low quality sound.
    fn hands_free(&self, id: &str) -> bool;
    /// Whether Equalizer APO is installed. Left on for the microphone, it
    /// processes the voice before Hushy does.
    fn equalizer_apo(&self) -> bool;
    fn inputs(&self) -> Vec<Device>;
    fn outputs(&self) -> Vec<Device>;
    fn input_rate(&self, id: &str) -> Result<u32, String>;
    fn capture(&self, id: &str, on_audio: CaptureFn) -> Result<Box<dyn Stream>, String>;
    fn playback(&self, id: &str, rate: u32, fill: PlaybackFn) -> Result<Box<dyn Stream>, String>;
}
