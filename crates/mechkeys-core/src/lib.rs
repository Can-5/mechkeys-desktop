//! MechKeys core: everything except the window.
//!
//! The crate has no UI dependency, so the audio path keeps working whether or
//! not a window exists. See `docs/ARCHITECTURE.md` for the overall design.

pub mod app;
pub mod audio_engine;
pub mod keyboard_input;
pub mod keyboard_layouts;
pub mod settings;
pub mod sound_profiles;
