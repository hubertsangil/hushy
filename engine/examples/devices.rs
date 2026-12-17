//! Lists what the engine sees: `cargo run -p hushy-engine --example devices`.

use hushy_engine::{Devices, SystemDevices};

fn main() {
    let devices = SystemDevices;
    for device in devices.inputs() {
        println!(
            "in   {} ({:?} Hz)",
            device.name,
            devices.input_rate(&device.id)
        );
    }
    for device in devices.outputs() {
        println!("out  {}", device.name);
    }
}
