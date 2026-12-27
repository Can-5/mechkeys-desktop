# Architecture

## Overview

```
 keyboard_input ──KeyEvent──▶ app::Player ──Trigger──▶ ring ──▶ Mixer (audio callback)
  evdev / X11 / window          │   ▲                              │
                                │   └ sound_profiles (rendered)    ▼
                                │                             sound server
                                └─Notice─▶ Tauri shell ──event──▶ window (optional)
```

`mechkeys-core` has no UI dependency. The window is one client of it, and is
destroyed when closed: a background MechKeys has no web view in memory.

## Repository

| Path | Contents |
| --- | --- |
| `crates/mechkeys-core/src/audio_engine` | Output stream lifecycle (`mod.rs`), real-time mixer (`mixer.rs`) |
| `crates/mechkeys-core/src/sound_profiles` | Switch definitions and synthesis |
| `crates/mechkeys-core/src/keyboard_input` | evdev, X11 and window key sources |
| `crates/mechkeys-core/src/keyboard_layouts.rs` | Key geometry |
| `crates/mechkeys-core/src/settings.rs` | TOML settings, validation, saving |
| `crates/mechkeys-core/src/app.rs` | Connects the modules above |
| `crates/mechkeys-core/examples` | `latency` and `xtest` test tools |
| `src-tauri` | Window, tray, single instance, autostart, commands |
| `ui` | SolidJS and Tailwind frontend |

The brief also names `visualizer`, `profile_manager`, `hardware`,
`rgb_controller`, `analytics`, `application_detection`, `storage` and
`plugin_system`. They are added with the features that need them, not as empty
modules. The visualiser is a frontend component.

## Dependencies

| Choice | Reason | Rejected |
| --- | --- | --- |
| Tauri 2 | Small, system web view, Rust backend | Electron (excluded by the brief) |
| cpal | Maintained, covers ALSA, PulseAudio/PipeWire and WASAPI | rodio: less control of the callback |
| rtrb | Wait-free ring for the audio callback | std channels: may lock or allocate |
| evdev, rustix | Safe access to input devices, `poll`, `inotify` | An async runtime: one thread is enough |
| x11rb | Pure Rust XInput2 | libX11 bindings |
| SolidJS | Tiny, no virtual DOM | React: larger, no benefit here |
| TOML | Readable and editable by hand | SQLite: nothing relational until analytics |

## Audio engine

- **Callback rules.** `Mixer::render` never locks, allocates or frees. Finished
  samples travel back through a second ring and are dropped elsewhere.
  `tests/realtime.rs` enforces this with a counting allocator.
- **Voices.** At most 24 sound together. Beyond that the oldest fades out over
  4 ms. Pressing the same key again fades its previous sound.
- **Clipping.** Linear up to 0.7, then a smooth curve that cannot pass 1.0.
- **Sounds.** Synthesised from physical parameters at 48 kHz when a profile is
  selected: 3 key sizes × press/release × 5 variants. No recordings.
- **Lifecycle.** A control thread opens the stream on the first key and closes
  it after silence (60 s Balanced, 5 s Lightweight, never for Lowest latency).
  A sound that cannot start within 250 ms is dropped rather than played late.
- **Devices.** The system default goes through ALSA's `default`, which the sound
  server keeps on the current output. A specific device is opened through the
  PulseAudio protocol, which reports real names but adds some latency.

## Privacy

Key events hold a key code and a direction. They are not logged or stored, and
reach the window only while it is showing a keyboard. There is no network code,
and the content security policy blocks remote requests from the window.
