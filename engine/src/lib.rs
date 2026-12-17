//! The Hushy audio engine, driven through [`Engine::send`] and [`Engine::state`].

mod devices;
mod noise;
mod pipe;
mod settings;
mod system;

pub use devices::{CaptureFn, Device, Devices, PlaybackFn, Stream};
pub use system::SystemDevices;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use settings::Settings;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Command {
    SelectInput(String),
    SelectOutput(String),
    /// Turns noise cancellation on or off without interrupting the audio.
    SetNoise(bool),
    /// Looks for devices again.
    Refresh,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Idle,
    Running,
    Failed,
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct State {
    pub inputs: Vec<Device>,
    pub outputs: Vec<Device>,
    pub input: Option<Device>,
    pub output: Option<Device>,
    pub status: Status,
    pub warning: Option<String>,
    /// Whether noise cancellation is on.
    pub noise: bool,
    /// The virtual cable that carries sound to other apps, if one is installed.
    pub cable: Option<Device>,
}

pub struct Engine {
    devices: Box<dyn Devices>,
    state: State,
    streams: Vec<Box<dyn Stream>>,
    settings_dir: PathBuf,
    /// Read by the running audio, so the switch needs no restart.
    noise: Arc<AtomicBool>,
}

impl Engine {
    pub fn new(devices: impl Devices + 'static, settings_dir: impl Into<PathBuf>) -> Self {
        let mut engine = Self {
            devices: Box::new(devices),
            state: State::default(),
            streams: Vec::new(),
            settings_dir: settings_dir.into(),
            noise: Arc::default(),
        };
        let saved = Settings::load(&engine.settings_dir);
        engine.state.input = saved.input;
        engine.state.output = saved.output;
        engine.set_noise(saved.noise);
        engine.list_devices();
        engine.restart();
        engine
    }

    pub fn send(&mut self, command: Command) {
        let had_output = self.state.output.is_some();
        self.list_devices();
        match command {
            Command::SelectInput(id) => self.state.input = find(&self.state.inputs, &id),
            Command::SelectOutput(id) => self.state.output = find(&self.state.outputs, &id),
            Command::SetNoise(on) => {
                self.set_noise(on);
                self.save();
                return;
            }
            // A cable installed since the last look has just become the output.
            Command::Refresh if !had_output && self.state.output.is_some() => {}
            Command::Refresh => return,
        }
        self.restart();
        self.save();
    }

    pub fn state(&self) -> State {
        self.state.clone()
    }

    fn save(&mut self) {
        let settings = Settings {
            input: self.state.input.clone(),
            output: self.state.output.clone(),
            noise: self.state.noise,
        };
        if let Err(error) = settings.save(&self.settings_dir) {
            self.state.warning = Some(format!("Could not save settings: {error}"));
        }
    }

    fn set_noise(&mut self, on: bool) {
        self.state.noise = on;
        self.noise.store(on, Ordering::Relaxed);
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

    fn restart(&mut self) {
        self.streams.clear();
        self.state.status = Status::Idle;
        self.state.warning = None;
        let (Some(input), Some(output)) = (&self.state.input, &self.state.output) else {
            return;
        };
        let missing = [(input, &self.state.inputs), (output, &self.state.outputs)]
            .into_iter()
            .find(|(chosen, present)| !present.iter().any(|d| d.id == chosen.id));
        if let Some((device, _)) = missing {
            self.state.warning = Some(format!("{} is not connected", device.name));
            self.state.status = Status::Failed;
            return;
        }
        match open(
            self.devices.as_ref(),
            &input.id,
            &output.id,
            self.noise.clone(),
        ) {
            Ok(streams) => {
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
    noise: Arc<AtomicBool>,
) -> Result<Vec<Box<dyn Stream>>, String> {
    let rate = devices.input_rate(input)?;
    let (on_audio, fill) = pipe::pipe(rate, noise);
    Ok(vec![
        devices.capture(input, on_audio)?,
        devices.playback(output, rate, fill)?,
    ])
}
