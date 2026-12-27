//! The complete interface between the window and the application.

use crate::{autostart, Shell};
use mechkeys_core::audio_engine::{self, EngineStatus, OutputDevice};
use mechkeys_core::keyboard_input::{InputStatus, KeyEvent};
use mechkeys_core::keyboard_layouts::{self, Layout};
use mechkeys_core::settings::Settings;
use mechkeys_core::sound_profiles::{SwitchKind, BUILT_IN};
use serde::Serialize;
use serde_json::Value;
use std::sync::atomic::Ordering::Relaxed;
use tauri::{AppHandle, State};

#[derive(Serialize)]
pub struct Profile {
    id: &'static str,
    name: &'static str,
    kind: SwitchKind,
    description: &'static str,
}

/// Loaded once when the window opens.
#[derive(Serialize)]
pub struct Initial {
    settings: Settings,
    profiles: Vec<Profile>,
    layouts: Vec<Layout>,
    start_at_login: bool,
    tray: bool,
    warning: Option<String>,
    version: &'static str,
}

#[derive(Serialize)]
pub struct Status {
    engine: EngineStatus,
    input: InputStatus,
}

#[tauri::command]
pub fn initial(shell: State<Shell>) -> Initial {
    Initial {
        settings: shell.core.settings(),
        profiles: BUILT_IN
            .iter()
            .map(|p| Profile { id: p.id, name: p.name, kind: p.kind, description: p.description })
            .collect(),
        layouts: keyboard_layouts::IDS.iter().filter_map(|id| keyboard_layouts::build(id)).collect(),
        start_at_login: autostart::is_enabled(&shell.config_dir),
        tray: shell.tray.load(Relaxed),
        warning: shell.core.load_warning().map(Into::into),
        version: env!("CARGO_PKG_VERSION"),
    }
}

#[tauri::command]
pub fn status(shell: State<Shell>) -> Status {
    Status { engine: shell.core.engine_status(), input: shell.core.input_status() }
}

/// Listing talks to the sound server, so it stays off the UI thread.
#[tauri::command(async)]
pub fn output_devices() -> Result<Vec<OutputDevice>, String> {
    audio_engine::output_devices()
}

/// Apply a partial settings object and return the settings now in force.
#[tauri::command]
pub fn update_settings(app: AppHandle, shell: State<Shell>, patch: Value) -> Result<Settings, String> {
    let mut merged = serde_json::to_value(shell.core.settings()).map_err(|e| e.to_string())?;
    merge(&mut merged, patch);
    let next: Settings = serde_json::from_value(merged).map_err(|e| format!("Invalid settings: {e}"))?;
    let applied = shell.core.update(|s| *s = next);
    crate::sync_tray(&app, applied.enabled);
    Ok(applied)
}

fn merge(into: &mut Value, patch: Value) {
    match (into, patch) {
        (Value::Object(into), Value::Object(patch)) => {
            for (k, v) in patch {
                merge(into.entry(k).or_insert(Value::Null), v);
            }
        }
        (into, patch) => *into = patch,
    }
}

#[tauri::command]
pub fn set_start_at_login(shell: State<Shell>, enabled: bool) -> Result<bool, String> {
    autostart::set(&shell.config_dir, enabled)
        .map_err(|e| format!("Could not change the login entry: {e}"))?;
    Ok(autostart::is_enabled(&shell.config_dir))
}

#[tauri::command]
pub fn preview(shell: State<Shell>, profile: Option<String>, code: u16, pressed: bool) -> Result<(), String> {
    shell.core.preview(profile.as_deref(), KeyEvent { code, pressed })
}

#[tauri::command]
pub fn window_key(shell: State<Shell>, code: u16, pressed: bool) {
    shell.core.key_from_window(KeyEvent { code, pressed });
}

/// Key events are only sent to the window while it shows a keyboard.
#[tauri::command]
pub fn watch_keys(shell: State<Shell>, active: bool) {
    shell.watching.store(active, Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn merge_is_deep_and_keeps_the_rest() {
        let mut v = json!({"volume": 1, "tuning": {"azure": {"pitch": 1}}});
        merge(&mut v, json!({"volume": 0.5, "tuning": {"relay": {"pitch": 2}}}));
        assert_eq!(v, json!({"volume": 0.5, "tuning": {"azure": {"pitch": 1}, "relay": {"pitch": 2}}}));
    }
}
