//! The Hushy audio engine, driven through [`Engine::send`] and [`Engine::state`].

mod devices;
mod pipe;
mod settings;
mod system;

pub use devices::{CaptureFn, Device, Devices, PlaybackFn, Stream};
pub use system::SystemDevices;

use std::path::PathBuf;

use settings::Settings;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(tag = "type", content = "id", rename_all = "snake_case")]
pub enum Command {
    SelectInput(String),
    SelectOutput(String),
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
}

pub struct Engine {
    devices: Box<dyn Devices>,
    state: State,
    streams: Vec<Box<dyn Stream>>,
    settings_dir: PathBuf,
}

impl Engine {
    pub fn new(devices: impl Devices + 'static, settings_dir: impl Into<PathBuf>) -> Self {
        let mut engine = Self {
            devices: Box::new(devices),
            state: State::default(),
            streams: Vec::new(),
            settings_dir: settings_dir.into(),
        };
        engine.list_devices();
        let saved = Settings::load(&engine.settings_dir);
        engine.state.input = saved.input;
        engine.state.output = saved.output;
        engine.restart();
        engine
    }

    pub fn send(&mut self, command: Command) {
        self.list_devices();
        match command {
            Command::SelectInput(id) => self.state.input = find(&self.state.inputs, &id),
            Command::SelectOutput(id) => self.state.output = find(&self.state.outputs, &id),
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
        };
        if let Err(error) = settings.save(&self.settings_dir) {
            self.state.warning = Some(format!("Could not save settings: {error}"));
        }
    }

    fn list_devices(&mut self) {
        self.state.inputs = self.devices.inputs();
        self.state.outputs = self.devices.outputs();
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
        match open(self.devices.as_ref(), &input.id, &output.id) {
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

fn open(devices: &dyn Devices, input: &str, output: &str) -> Result<Vec<Box<dyn Stream>>, String> {
    let rate = devices.input_rate(input)?;
    let (on_audio, fill) = pipe::pipe(rate);
    Ok(vec![
        devices.capture(input, on_audio)?,
        devices.playback(output, rate, fill)?,
    ])
}
