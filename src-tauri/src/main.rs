//! The window: a client of the engine's control interface, with no audio logic of its own.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;
use std::time::Instant;

use hushy_engine::{Command, Engine, State, SystemDevices};
use tauri::Manager;

#[tauri::command]
fn state(engine: tauri::State<Mutex<Engine>>) -> State {
    engine.lock().unwrap().state()
}

#[tauri::command]
fn send(engine: tauri::State<Mutex<Engine>>, command: Command) -> State {
    let mut engine = engine.lock().unwrap();
    engine.send(command);
    engine.state()
}

/// Opens the virtual cable's download page in the browser. Hushy itself
/// never goes online.
#[tauri::command]
fn open_cable_download() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let (program, url) = ("explorer", "https://vb-audio.com/Cable/");
    #[cfg(target_os = "macos")]
    let (program, url) = ("open", "https://existential.audio/blackhole/");
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let (program, url) = ("xdg-open", "https://vb-audio.com/Cable/");
    std::process::Command::new(program)
        .arg(url)
        .spawn()
        .map(drop)
        .map_err(|error| error.to_string())
}

fn main() {
    let started = Instant::now();
    tauri::Builder::default()
        .setup(move |app| {
            let engine = Engine::new(SystemDevices, app.path().app_data_dir()?);
            eprintln!(
                "engine ready: {:?} after {} ms",
                engine.state().status,
                started.elapsed().as_millis()
            );
            app.manage(Mutex::new(engine));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![state, send, open_cable_download])
        .run(tauri::generate_context!())
        .expect("could not start Hushy");
}
