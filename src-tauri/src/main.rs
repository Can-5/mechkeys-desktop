#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod commands;

use mechkeys_core::app::{MechKeys, Notice};
use serde_json::json;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent, Wry,
};

const WINDOW: &str = "main";

pub struct Shell {
    core: MechKeys,
    config_dir: PathBuf,
    /// The window currently shows a keyboard that needs key events.
    watching: AtomicBool,
    /// A tray icon exists, so the app stays reachable without a window.
    tray: AtomicBool,
}

struct TrayToggle(CheckMenuItem<Wry>);

/// Keep the tray's check mark in step with the setting.
fn sync_tray(app: &AppHandle, enabled: bool) {
    if let Some(item) = app.try_state::<TrayToggle>() {
        let _ = item.0.set_checked(enabled);
    }
}

/// Show the window, creating it if needed. It is destroyed on close so that no
/// web view stays in memory while MechKeys runs in the background.
fn show_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(WINDOW) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let built = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::default())
        .title("MechKeys")
        .inner_size(1120.0, 760.0)
        .min_inner_size(760.0, 560.0)
        .background_color(tauri::window::Color(0x15, 0x17, 0x1a, 0xff))
        .build();
    if let Err(e) = built {
        log::error!("cannot open the window: {e}");
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let enabled = app.state::<Shell>().core.settings().enabled;
    let open = MenuItem::with_id(app, "open", "Open MechKeys", true, None::<&str>)?;
    let toggle = CheckMenuItem::with_id(app, "toggle", "Key sounds", true, enabled, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("MechKeys")
        .menu(&Menu::with_items(app, &[&open, &toggle, &quit])?)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "toggle" => {
                let applied = app.state::<Shell>().core.update(|s| s.enabled = !s.enabled);
                sync_tray(app, applied.enabled);
                let _ = app.emit("settings", applied);
            }
            "quit" => app.exit(0),
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(TrayToggle(toggle));
    Ok(())
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let config_dir = app.path().config_dir()?;
    let handle = app.handle().clone();
    let core = MechKeys::start(config_dir.join("mechkeys-desktop/settings.toml"), move |notice| {
        match notice {
            Notice::Key(e) => {
                let watched = handle.try_state::<Shell>().is_some_and(|s| s.watching.load(Relaxed));
                if watched {
                    let _ = handle.emit_to(WINDOW, "key", json!([e.code, e.pressed]));
                }
            }
            Notice::InputChanged => {
                let _ = handle.emit("status", ());
            }
            Notice::SaveFailed(message) => {
                let _ = handle.emit("problem", message);
            }
        }
    });
    app.manage(Shell {
        core,
        config_dir,
        watching: AtomicBool::new(false),
        tray: AtomicBool::new(false),
    });

    // The indicator library panics when it is not installed.
    let handle = app.handle();
    let tray = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| build_tray(handle)));
    let ok = matches!(tray, Ok(Ok(())));
    if !ok {
        log::warn!("no tray icon available; closing the window will quit");
    }
    app.state::<Shell>().tray.store(ok, Relaxed);

    // Without a tray, starting hidden would leave the app unreachable.
    let background = std::env::args().any(|a| a == "--background");
    if !(background && ok) {
        show_window(handle);
    }
    Ok(())
}

/// WebKitGTK shows an empty window on NVIDIA's driver under X11, because it
/// cannot allocate shared buffers there. Its older renderer works. Wayland is
/// unaffected. An existing value is respected.
#[cfg(target_os = "linux")]
fn work_around_blank_window() {
    const VARIABLE: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    let x11 = std::env::var_os("WAYLAND_DISPLAY").is_none()
        || std::env::var("GDK_BACKEND").is_ok_and(|b| b.starts_with("x11"));
    let nvidia = std::path::Path::new("/proc/driver/nvidia/version").exists();
    if x11 && nvidia && std::env::var_os(VARIABLE).is_none() {
        std::env::set_var(VARIABLE, "1");
    }
}

fn main() {
    // Before any thread exists, as changing the environment requires.
    #[cfg(target_os = "linux")]
    work_around_blank_window();

    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show_window(app)))
        .invoke_handler(tauri::generate_handler![
            commands::initial,
            commands::status,
            commands::output_devices,
            commands::update_settings,
            commands::set_start_at_login,
            commands::preview,
            commands::window_key,
            commands::watch_keys,
        ])
        .on_window_event(|window, event| {
            let Some(shell) = window.try_state::<Shell>() else { return };
            match event {
                WindowEvent::Focused(focused) => shell.core.set_window_focused(*focused),
                WindowEvent::Destroyed => {
                    shell.core.set_window_focused(false);
                    shell.watching.store(false, Relaxed);
                }
                _ => {}
            }
        })
        .setup(setup)
        .build(tauri::generate_context!());

    let app = match app {
        Ok(app) => app,
        Err(e) => {
            eprintln!("MechKeys could not start: {e}");
            std::process::exit(1);
        }
    };
    app.run(|app, event| {
        // `code` is only set for an explicit quit; otherwise the last window closed.
        if let RunEvent::ExitRequested { api, code: None, .. } = event {
            let shell = app.state::<Shell>();
            if shell.tray.load(Relaxed) && shell.core.settings().run_in_background {
                api.prevent_exit();
            }
        }
    });
}
