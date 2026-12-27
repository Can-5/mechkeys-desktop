//! Observing key presses without ever interfering with them.
//!
//! Events carry a key code and direction only. They are never logged, stored
//! or sent anywhere, and devices are never grabbed. See `docs/LINUX_INPUT.md`
//! for why each source exists and what it can see.

#[cfg(target_os = "linux")]
mod evdev;
#[cfg(target_os = "linux")]
mod proc_devices;
#[cfg(target_os = "linux")]
mod x11;

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// A physical key, identified by its Linux evdev code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: u16,
    pub pressed: bool,
}

/// Where key presses can currently be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    /// Everywhere.
    Global,
    /// In MechKeys itself, and in X11 apps if the compositor forwards them.
    X11Apps,
    /// Only while the MechKeys window is focused.
    Window,
}

#[derive(Debug, Clone, Serialize)]
pub struct InputStatus {
    pub scope: Scope,
    /// "evdev", "x11" or "window".
    pub source: &'static str,
    /// Keyboards attached to the machine, readable or not.
    pub keyboards: Vec<String>,
    /// Whether granting device access would widen the scope.
    pub needs_permission: bool,
}

pub(crate) struct Shared {
    on_key: Box<dyn Fn(KeyEvent) + Send + Sync>,
    on_change: Box<dyn Fn() + Send + Sync>,
    /// True while at least one keyboard device is open.
    evdev_active: AtomicBool,
    x11_active: AtomicBool,
    window_focused: AtomicBool,
    keyboards: Mutex<Vec<String>>,
}

pub struct KeyboardInput {
    shared: Arc<Shared>,
    #[cfg(target_os = "linux")]
    _evdev: Option<evdev::Watcher>,
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

impl KeyboardInput {
    /// `on_key` runs on the input thread and must return quickly.
    /// `on_change` runs when keyboards or the available scope change.
    pub fn start(
        on_key: impl Fn(KeyEvent) + Send + Sync + 'static,
        on_change: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            on_key: Box::new(on_key),
            on_change: Box::new(on_change),
            evdev_active: AtomicBool::new(false),
            x11_active: AtomicBool::new(false),
            window_focused: AtomicBool::new(false),
            keyboards: Mutex::new(Vec::new()),
        });
        #[cfg(target_os = "linux")]
        {
            let watcher = evdev::Watcher::start(shared.clone())
                .map_err(|e| log::warn!("cannot watch input devices: {e}"))
                .ok();
            if !shared.evdev_active.load(Relaxed) && std::env::var_os("DISPLAY").is_some() {
                x11::start(shared.clone());
            }
            Self { shared, _evdev: watcher }
        }
        #[cfg(not(target_os = "linux"))]
        Self { shared }
    }

    pub fn status(&self) -> InputStatus {
        let (scope, source) = if self.shared.evdev_active.load(Relaxed) {
            (Scope::Global, "evdev")
        } else if self.shared.x11_active.load(Relaxed) {
            (if is_wayland() { Scope::X11Apps } else { Scope::Global }, "x11")
        } else {
            (Scope::Window, "window")
        };
        InputStatus {
            scope,
            source,
            keyboards: self.shared.keyboards.lock().unwrap().clone(),
            needs_permission: cfg!(target_os = "linux") && scope != Scope::Global,
        }
    }

    /// The window's focus decides whether its own key events or X11's are used,
    /// so that one press is never heard twice.
    pub fn set_window_focused(&self, focused: bool) {
        self.shared.window_focused.store(focused, Relaxed);
    }

    /// Deliver a key event received by the MechKeys window. Ignored when a
    /// global source already reports the same press.
    pub fn from_window(&self, event: KeyEvent) {
        if self.status().scope != Scope::Global {
            (self.shared.on_key)(event);
        }
    }
}
