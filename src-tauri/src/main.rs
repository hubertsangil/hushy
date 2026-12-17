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
        .invoke_handler(tauri::generate_handler![state, send])
        .run(tauri::generate_context!())
        .expect("could not start Hushy");
}
