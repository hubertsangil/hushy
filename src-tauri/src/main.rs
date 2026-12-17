//! The window: a client of the engine's control interface, with no audio logic of its own.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;
use std::time::{Duration, Instant};

use hushy_engine::{Command, Devices, Engine, Meters, State, SystemDevices};
use tauri::{AppHandle, Emitter, Manager, RunEvent};
use tauri_plugin_dialog::DialogExt;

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

/// Asks where to save a preset, then has the engine write it there.
/// Async, so the dialog waits on a thread of its own and not the window's.
#[tauri::command]
async fn export_preset(
    window: tauri::Window,
    engine: tauri::State<'_, Mutex<Engine>>,
    id: String,
) -> Result<State, String> {
    let presets = engine.lock().unwrap().state().presets;
    let name = presets.iter().find(|p| p.id == id).map(|p| p.name.clone());
    let picked = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Export preset")
        .set_file_name(format!("{}.json", name.unwrap_or_default()))
        .add_filter("Hushy preset", &["json"])
        .blocking_save_file();
    send_path(&engine, picked, |path| Command::ExportPreset { id, path })
}

/// Asks for a preset file, then has the engine add it.
#[tauri::command]
async fn import_preset(
    window: tauri::Window,
    engine: tauri::State<'_, Mutex<Engine>>,
) -> Result<State, String> {
    let picked = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Import preset")
        .add_filter("Hushy preset", &["json"])
        .blocking_pick_file();
    send_path(&engine, picked, Command::ImportPreset)
}

/// Sends the command for a picked file. Nothing picked changes nothing.
fn send_path(
    engine: &Mutex<Engine>,
    picked: Option<tauri_plugin_dialog::FilePath>,
    command: impl FnOnce(std::path::PathBuf) -> Command,
) -> Result<State, String> {
    let mut engine = engine.lock().unwrap();
    if let Some(picked) = picked {
        let path = picked.into_path().map_err(|error| error.to_string())?;
        engine.send(command(path));
    }
    Ok(engine.state())
}

/// Asked for 30 times a second by the window.
#[tauri::command]
fn meters(engine: tauri::State<Mutex<Engine>>) -> Meters {
    engine.lock().unwrap().meters()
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

/// Lets the engine look after its devices once a second, and tells the window
/// what that changed.
fn watch(app: AppHandle) {
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let (before, after) = {
            let engine = app.state::<Mutex<Engine>>();
            let mut engine = engine.lock().unwrap();
            let before = engine.state();
            engine.send(Command::Watch);
            (before, engine.state())
        };
        if before != after {
            // Failing only means the window is gone, and the app with it.
            let _ = app.emit("state", after);
        }
    }
}

/// Matches `identifier` in tauri.conf.json, which names the settings folder.
const IDENTIFIER: &str = "io.github.hubertsangil.hushy";

/// Answers the installer's and uninstaller's questions without opening a window.
fn installer_task(task: &str) -> Option<i32> {
    match task {
        "--has-cable" => {
            let found = SystemDevices
                .outputs()
                .iter()
                .any(|d| d.name.starts_with("CABLE Input"));
            Some(if found { 0 } else { 1 })
        }
        "--restore-microphone" => {
            let settings = std::env::var_os("APPDATA")?;
            hushy_engine::restore_default_mic(
                SystemDevices,
                std::path::Path::new(&settings).join(IDENTIFIER),
            );
            Some(0)
        }
        _ => None,
    }
}

fn main() {
    if let Some(code) = std::env::args().nth(1).and_then(|a| installer_task(&a)) {
        std::process::exit(code);
    }
    let started = Instant::now();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let engine = Engine::new(SystemDevices, app.path().app_data_dir()?);
            eprintln!(
                "engine ready: {:?} after {} ms",
                engine.state().status,
                started.elapsed().as_millis()
            );
            app.manage(Mutex::new(engine));
            let handle = app.handle().clone();
            std::thread::spawn(move || watch(handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            state,
            send,
            meters,
            export_preset,
            import_preset,
            open_cable_download
        ])
        .build(tauri::generate_context!())
        .expect("could not start Hushy")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<Mutex<Engine>>().lock().unwrap().quit();
            }
        });
}
