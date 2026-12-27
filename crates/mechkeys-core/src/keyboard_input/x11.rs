//! XInput2 raw key events.
//!
//! On an X11 session this covers every application without extra permission.
//! Under Wayland it only sees what the compositor passes to XWayland.

use super::{is_wayland, KeyEvent, Shared};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xinput::{self, ConnectionExt as _, XIEventMask};
use x11rb::protocol::Event;

/// X key codes are evdev codes shifted by this amount.
const OFFSET: u32 = 8;
/// Raw events do not mark auto-repeat. A repeated press this soon after the
/// previous one, with no release between them, is taken to be a repeat.
const REPEAT_WINDOW: Duration = Duration::from_millis(1500);

pub fn start(shared: Arc<Shared>) {
    let connect = || -> Result<_, Box<dyn std::error::Error>> {
        let (conn, screen) = x11rb::connect(None)?;
        conn.xinput_xi_query_version(2, 2)?.reply()?;
        let root = conn.setup().roots[screen].root;
        let mask = xinput::EventMask {
            deviceid: xinput::Device::ALL_MASTER.into(),
            mask: vec![XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_KEY_RELEASE],
        };
        conn.xinput_xi_select_events(root, &[mask])?.check()?;
        Ok(conn)
    };
    let conn = match connect() {
        Ok(c) => c,
        Err(e) => {
            log::info!("X11 key events unavailable: {e}");
            return;
        }
    };
    shared.x11_active.store(true, Relaxed);
    let spawned = std::thread::Builder::new().name("mechkeys-x11".into()).spawn({
        let shared = shared.clone();
        move || {
            let mut held = Held::default();
            while let Ok(event) = conn.wait_for_event() {
                // Direct device access arrived meanwhile and covers everything.
                if shared.evdev_active.load(Relaxed) {
                    break;
                }
                let (detail, pressed) = match event {
                    Event::XinputRawKeyPress(e) => (e.detail, true),
                    Event::XinputRawKeyRelease(e) => (e.detail, false),
                    _ => continue,
                };
                let Some(code) = detail.checked_sub(OFFSET).filter(|c| *c < 256) else { continue };
                let genuine = held.update(code as usize, pressed, Instant::now());
                let window_reports_it = is_wayland() && shared.window_focused.load(Relaxed);
                if genuine && !window_reports_it {
                    (shared.on_key)(KeyEvent { code: code as u16, pressed });
                }
            }
            shared.x11_active.store(false, Relaxed);
            (shared.on_change)();
        }
    });
    if spawned.is_err() {
        shared.x11_active.store(false, Relaxed);
    }
}

/// Tracks held keys to filter out auto-repeat.
struct Held([Option<Instant>; 256]);

impl Default for Held {
    fn default() -> Self {
        Self([None; 256])
    }
}

impl Held {
    /// Returns whether this is a real change rather than a repeat.
    fn update(&mut self, code: usize, pressed: bool, now: Instant) -> bool {
        let slot = &mut self.0[code];
        if !pressed {
            return slot.take().is_some();
        }
        let repeat = slot.is_some_and(|at| now.duration_since(at) < REPEAT_WINDOW);
        *slot = Some(now);
        !repeat
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_are_ignored_but_a_lost_release_recovers() {
        let mut h = Held::default();
        let t = Instant::now();
        let ms = Duration::from_millis;
        assert!(h.update(30, true, t));
        assert!(!h.update(30, true, t + ms(600)));
        assert!(!h.update(30, true, t + ms(640)));
        assert!(h.update(30, false, t + ms(700)));
        assert!(!h.update(30, false, t + ms(710)));
        assert!(h.update(30, true, t + ms(720)));
        // The release never arrives, for example across a VT switch.
        assert!(h.update(30, true, t + ms(5000)));
    }
}
