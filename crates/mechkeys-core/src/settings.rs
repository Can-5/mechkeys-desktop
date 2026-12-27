//! User settings, stored as TOML.
//!
//! Loading never fails: values are clamped to valid ranges, and a file that
//! cannot be parsed is set aside rather than overwritten.

use crate::audio_engine::EngineConfig;
use crate::{keyboard_layouts, sound_profiles};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::Duration;

const SAVE_DELAY: Duration = Duration::from_millis(400);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Performance {
    LowLatency,
    #[default]
    Balanced,
    Light,
}

/// Adjustments the user makes to one profile.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tuning {
    /// Level relative to the profile's own loudness, 0 to 1.5.
    pub level: f32,
    /// Semitones, -12 to 12.
    pub pitch: f32,
    /// Random pitch and level differences between presses, 0 to 1.
    pub variation: f32,
    /// Level of the key-up sound, 0 to 1.
    pub release: f32,
    /// How far keys spread across the stereo field, 0 to 1.
    pub stereo: f32,
}

impl Default for Tuning {
    fn default() -> Self {
        Self { level: 1.0, pitch: 0.0, variation: 0.35, release: 0.8, stereo: 0.3 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub volume: f32,
    pub profile: String,
    pub performance: Performance,
    /// Output device id; empty means the system default.
    pub output_device: String,
    pub layout: String,
    /// Keep playing after the window is closed.
    pub run_in_background: bool,
    pub tuning: BTreeMap<String, Tuning>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            volume: 0.6,
            profile: "crimson".into(),
            performance: Performance::Balanced,
            output_device: String::new(),
            layout: "tkl".into(),
            run_in_background: true,
            tuning: BTreeMap::new(),
        }
    }
}

fn clamp(v: &mut f32, min: f32, max: f32, default: f32) {
    *v = if v.is_finite() { v.clamp(min, max) } else { default };
}

impl Settings {
    /// Bring every value into range. Files can be edited by hand.
    pub fn sanitize(&mut self) {
        let d = Settings::default();
        clamp(&mut self.volume, 0.0, 1.0, d.volume);
        if sound_profiles::find(&self.profile).is_none() {
            self.profile = d.profile;
        }
        if !keyboard_layouts::IDS.contains(&self.layout.as_str()) {
            self.layout = d.layout;
        }
        self.tuning.retain(|id, _| sound_profiles::find(id).is_some());
        let t0 = Tuning::default();
        for t in self.tuning.values_mut() {
            clamp(&mut t.level, 0.0, 1.5, t0.level);
            clamp(&mut t.pitch, -12.0, 12.0, t0.pitch);
            clamp(&mut t.variation, 0.0, 1.0, t0.variation);
            clamp(&mut t.release, 0.0, 1.0, t0.release);
            clamp(&mut t.stereo, 0.0, 1.0, t0.stereo);
        }
    }

    pub fn tuning_for(&self, profile: &str) -> Tuning {
        self.tuning.get(profile).copied().unwrap_or_default()
    }

    pub fn engine_config(&self) -> EngineConfig {
        let (buffer_frames, suspend) = match self.performance {
            Performance::LowLatency => (128, None),
            Performance::Balanced => (256, Some(60)),
            Performance::Light => (512, Some(5)),
        };
        EngineConfig {
            device: (!self.output_device.is_empty()).then(|| self.output_device.clone()),
            buffer_frames,
            suspend_after: suspend.map(Duration::from_secs),
        }
    }
}

/// Load settings, plus a warning if the existing file was unusable.
pub fn load(path: &Path) -> (Settings, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Settings::default(), None),
        Err(e) => return (Settings::default(), Some(format!("Settings could not be read: {e}"))),
    };
    match toml::from_str::<Settings>(&text) {
        Ok(mut s) => {
            s.sanitize();
            (s, None)
        }
        Err(e) => {
            log::warn!("invalid settings file: {e}");
            let aside = path.with_extension("toml.invalid");
            let kept = std::fs::rename(path, &aside).is_ok();
            let place = if kept { format!(" The old file is at {}.", aside.display()) } else { String::new() };
            (Settings::default(), Some(format!("Settings were damaged and have been reset.{place}")))
        }
    }
}

/// Write atomically, so a crash cannot leave half a file.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    let text = toml::to_string_pretty(settings).map_err(io::Error::other)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("toml.tmp");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut f = options.open(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&tmp, path)
}

/// Saves in the background, merging the bursts a dragged slider produces.
/// Pending changes are written when it is dropped.
pub struct Saver {
    tx: Option<mpsc::Sender<Settings>>,
    thread: Option<JoinHandle<()>>,
}

impl Saver {
    pub fn new(path: PathBuf, on_error: impl Fn(String) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<Settings>();
        let thread = std::thread::Builder::new()
            .name("mechkeys-save".into())
            .spawn(move || {
                while let Ok(mut latest) = rx.recv() {
                    loop {
                        match rx.recv_timeout(SAVE_DELAY) {
                            Ok(newer) => latest = newer,
                            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
                        }
                    }
                    if let Err(e) = save(&path, &latest) {
                        log::error!("saving settings failed: {e}");
                        on_error(format!("Settings could not be saved: {e}"));
                    }
                }
            })
            .expect("spawn settings thread");
        Self { tx: Some(tx), thread: Some(thread) }
    }

    pub fn save(&self, settings: &Settings) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(settings.clone());
        }
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep/settings.toml");
        let mut s = Settings { volume: 0.25, profile: "azure".into(), ..Default::default() };
        s.tuning.insert("azure".into(), Tuning { pitch: -3.0, ..Default::default() });
        save(&path, &s).unwrap();
        assert_eq!(load(&path), (s, None));
    }

    #[test]
    fn missing_fields_and_bad_values_fall_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(
            &path,
            "volume = 9.0\nprofile = \"nope\"\nlayout = \"x\"\n[tuning.azure]\npitch = nan\n[tuning.gone]\n",
        )
        .unwrap();
        let (s, warning) = load(&path);
        assert!(warning.is_none());
        assert_eq!((s.volume, s.profile.as_str(), s.layout.as_str()), (1.0, "crimson", "tkl"));
        assert_eq!(s.tuning_for("azure").pitch, 0.0);
        assert!(!s.tuning.contains_key("gone"));
    }

    #[test]
    fn damaged_file_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "volume = = 3").unwrap();
        let (s, warning) = load(&path);
        assert_eq!(s, Settings::default());
        assert!(warning.is_some());
        assert_eq!(std::fs::read_to_string(dir.path().join("settings.toml.invalid")).unwrap(), "volume = = 3");
    }

    #[test]
    fn saver_writes_the_last_value_on_drop() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let saver = Saver::new(path.clone(), |e| panic!("{e}"));
        for v in 0..=10 {
            saver.save(&Settings { volume: v as f32 / 10.0, ..Default::default() });
        }
        drop(saver);
        assert_eq!(load(&path).0.volume, 1.0);
    }
}
