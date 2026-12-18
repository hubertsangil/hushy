//! The system's global hotkeys, through tauri-plugin-global-shortcut. The engine
//! decides which keys do what and asks for them here; a press goes back to the
//! engine as the keys it asked for.
//!
//! The plugin does its work on the main thread and waits for it, but on the
//! main thread itself it runs at once. The engine asks for keys only for the
//! `send` command, the hotkey handler and setup, which all run on the main
//! thread, so holding the engine's lock meanwhile cannot wait on itself.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use hushy_engine::{Command, Engine, Hotkeys};

use crate::lock::LockExt;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_global_shortcut::{Builder, GlobalShortcutExt, Shortcut, ShortcutState};

/// The keys the engine asked for, by the id of their shortcut.
#[derive(Clone, Default)]
pub struct Registered(Arc<Mutex<HashMap<u32, String>>>);

pub struct SystemHotkeys {
    app: AppHandle,
    registered: Registered,
}

impl SystemHotkeys {
    pub fn new(app: &AppHandle, registered: Registered) -> Self {
        Self {
            app: app.clone(),
            registered,
        }
    }
}

impl Hotkeys for SystemHotkeys {
    fn register(&mut self, keys: &str) -> Result<(), String> {
        let shortcut: Shortcut = keys.parse().map_err(|error| format!("{error}"))?;
        self.app
            .global_shortcut()
            .register(shortcut)
            .map_err(|error| error.to_string())?;
        let mut registered = self.registered.0.lock_ok();
        registered.insert(shortcut.id(), keys.to_owned());
        Ok(())
    }

    fn unregister(&mut self, keys: &str) {
        let Ok(shortcut) = keys.parse::<Shortcut>() else {
            return;
        };
        // Failing leaves keys that no longer act: the engine knows no action for them.
        let _ = self.app.global_shortcut().unregister(shortcut);
        self.registered.0.lock_ok().remove(&shortcut.id());
    }
}

/// Passes each press to the engine, and shows what it changed.
pub fn plugin(registered: Registered) -> TauriPlugin<Wry> {
    Builder::new()
        .with_handler(move |app, shortcut, event| {
            if event.state != ShortcutState::Pressed {
                return;
            }
            let keys = registered.0.lock_ok().get(&shortcut.id()).cloned();
            let Some(keys) = keys else {
                return;
            };
            let engine = app.state::<Mutex<Engine>>();
            let mut engine = engine.lock_ok();
            engine.send(Command::PressHotkey(keys));
            let state = engine.state();
            crate::changed(app, &state, None, true);
        })
        .build()
}
