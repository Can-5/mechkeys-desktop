//! Reads keyboards directly from the kernel.
//!
//! Works on every desktop and compositor, but only once the user has granted
//! read access to the devices. MechKeys never tries to obtain that itself. The
//! device directory is watched, so access granted later, and keyboards plugged
//! in later, are picked up without a restart.

use super::{proc_devices, KeyEvent, Shared};
use ::evdev::raw_stream::RawDevice;
use ::evdev::EventSummary;
use rustix::event::{poll, PollFd, PollFlags};
use rustix::fs::inotify;
use std::collections::HashMap;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;
use std::thread::JoinHandle;

const INPUT_DIR: &str = "/dev/input";
/// Codes from here up are mouse and gamepad buttons.
const FIRST_BUTTON: u16 = 0x100;

pub struct Watcher {
    /// Closing this end wakes the thread and ends it.
    stop: Option<OwnedFd>,
    thread: Option<JoinHandle<()>>,
}

impl Watcher {
    pub fn start(shared: Arc<Shared>) -> io::Result<Self> {
        let (stop_rx, stop_tx) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC)?;
        let watch = inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC)?;
        inotify::add_watch(
            &watch,
            INPUT_DIR,
            inotify::WatchFlags::CREATE | inotify::WatchFlags::DELETE | inotify::WatchFlags::ATTRIB,
        )?;
        // Scan before returning so that the first status is already right.
        let mut open = HashMap::new();
        rescan(&mut open, &shared);
        let thread = std::thread::Builder::new()
            .name("mechkeys-evdev".into())
            .spawn(move || run(stop_rx, watch, open, &shared))?;
        Ok(Self { stop: Some(stop_tx), thread: Some(thread) })
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.stop = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Open newly accessible keyboards and update the shared view.
/// Returns whether anything visible to the user changed.
fn rescan(open: &mut HashMap<String, RawDevice>, shared: &Shared) -> bool {
    let present = proc_devices::list();
    open.retain(|node, _| present.iter().any(|k| &k.node == node));
    for k in &present {
        if !open.contains_key(&k.node) {
            if let Ok(device) = RawDevice::open(format!("{INPUT_DIR}/{}", k.node)) {
                open.insert(k.node.clone(), device);
            }
        }
    }
    let names: Vec<String> = present.into_iter().map(|k| k.name).collect();
    let active = !open.is_empty();
    let mut known = shared.keyboards.lock().unwrap();
    let changed = *known != names || shared.evdev_active.load(Relaxed) != active;
    *known = names;
    shared.evdev_active.store(active, Relaxed);
    changed
}

fn run(stop: OwnedFd, watch: OwnedFd, mut open: HashMap<String, RawDevice>, shared: &Shared) {
    loop {
        let nodes: Vec<String> = open.keys().cloned().collect();
        let ready: Vec<PollFlags> = {
            let mut fds = vec![PollFd::new(&stop, PollFlags::IN), PollFd::new(&watch, PollFlags::IN)];
            fds.extend(nodes.iter().map(|n| PollFd::new(&open[n], PollFlags::IN)));
            match poll(&mut fds, None) {
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => continue,
                Err(e) => {
                    log::error!("waiting for input failed: {e}");
                    return;
                }
            }
            fds.iter().map(|f| f.revents()).collect()
        };
        if !ready[0].is_empty() {
            return;
        }
        let mut lost = false;
        for (node, flags) in nodes.iter().zip(&ready[2..]) {
            if flags.is_empty() {
                continue;
            }
            let result = open.get_mut(node).expect("polled device").fetch_events().map(|events| {
                for e in events {
                    // Value 2 is auto-repeat, which makes no sound.
                    if let EventSummary::Key(_, key, value @ (0 | 1)) = e.destructure() {
                        if key.code() < FIRST_BUTTON {
                            (shared.on_key)(KeyEvent { code: key.code(), pressed: value == 1 });
                        }
                    }
                }
            });
            if result.is_err() {
                open.remove(node);
                lost = true;
            }
        }
        if !ready[1].is_empty() || lost {
            let mut buf = [MaybeUninit::uninit(); 4096];
            let mut reader = inotify::Reader::new(&watch, &mut buf);
            while reader.next().is_ok() {}
            if rescan(&mut open, shared) {
                (shared.on_change)();
            }
        }
    }
}
