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

/// An open stream. Dropping it stops the audio.
pub trait Stream: Send {}

pub trait Devices: Send {
    fn inputs(&self) -> Vec<Device>;
    fn outputs(&self) -> Vec<Device>;
    fn input_rate(&self, id: &str) -> Result<u32, String>;
    fn capture(&self, id: &str, on_audio: CaptureFn) -> Result<Box<dyn Stream>, String>;
    fn playback(&self, id: &str, rate: u32, fill: PlaybackFn) -> Result<Box<dyn Stream>, String>;
}
