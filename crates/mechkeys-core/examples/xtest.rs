//! Drives an X server for GUI tests: `xtest key 30`, `xtest click 100 200`,
//! `xtest windows`. Several commands may be chained; `sleep 200` waits.
//! Key codes are evdev codes.

use x11rb::connection::Connection;
use x11rb::protocol::{xproto::*, xtest::ConnectionExt as _};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (c, screen) = x11rb::connect(None)?;
    let root = c.setup().roots[screen].root;
    let fake = |kind: u8, detail: u8, x: i16, y: i16| -> Result<(), Box<dyn std::error::Error>> {
        c.xtest_fake_input(kind, detail, 0, root, x, y, 0)?.check()?;
        c.flush()?;
        std::thread::sleep(std::time::Duration::from_millis(40));
        Ok(())
    };
    let mut args = std::env::args().skip(1);
    while let Some(cmd) = args.next() {
        let mut num = || args.next().unwrap().parse::<i16>().unwrap();
        match cmd.as_str() {
            "sleep" => std::thread::sleep(std::time::Duration::from_millis(num() as u64)),
            "down" => fake(KEY_PRESS_EVENT, num() as u8 + 8, 0, 0)?,
            "up" => fake(KEY_RELEASE_EVENT, num() as u8 + 8, 0, 0)?,
            "key" => {
                let k = num() as u8 + 8;
                fake(KEY_PRESS_EVENT, k, 0, 0)?;
                fake(KEY_RELEASE_EVENT, k, 0, 0)?;
            }
            "click" => {
                let (x, y) = (num(), num());
                fake(MOTION_NOTIFY_EVENT, 0, x, y)?;
                fake(BUTTON_PRESS_EVENT, 1, 0, 0)?;
                fake(BUTTON_RELEASE_EVENT, 1, 0, 0)?;
            }
            // Works without a window manager, as on a bare test server.
            "close" => {
                let w: u32 = args.next().unwrap().parse()?;
                let protocols = c.intern_atom(false, b"WM_PROTOCOLS")?.reply()?.atom;
                let delete = c.intern_atom(false, b"WM_DELETE_WINDOW")?.reply()?.atom;
                let event = ClientMessageEvent::new(32, w, protocols, [delete, 0, 0, 0, 0]);
                c.send_event(false, w, EventMask::NO_EVENT, event)?.check()?;
                c.flush()?;
            }
            "focus" => {
                let w: u32 = args.next().unwrap().parse()?;
                c.set_input_focus(InputFocus::PARENT, w, 0u32)?.check()?;
            }
            "windows" => {
                for w in c.query_tree(root)?.reply()?.children {
                    let g = c.get_geometry(w)?.reply()?;
                    let mapped = c.get_window_attributes(w)?.reply()?.map_state == MapState::VIEWABLE;
                    let name = c.get_property(false, w, AtomEnum::WM_NAME, AtomEnum::ANY, 0, 64)?.reply()?;
                    if mapped {
                        println!("{w} {}x{}+{}+{} {}", g.width, g.height, g.x, g.y, String::from_utf8_lossy(&name.value));
                    }
                }
            }
            other => panic!("unknown command {other}"),
        }
    }
    Ok(())
}
