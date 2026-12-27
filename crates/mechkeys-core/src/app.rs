//! Connects input, profiles, settings and audio.

use crate::audio_engine::{AudioEngine, EngineStatus, Trigger};
use crate::keyboard_input::{InputStatus, KeyEvent, KeyboardInput};
use crate::keyboard_layouts;
use crate::settings::{self, Saver, Settings, Tuning};
use crate::sound_profiles::{self, KeyClass, SoundBank};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// Things the interface may want to know about. Key events are transient: they
/// drive the on-screen keyboard and are never recorded.
#[derive(Debug, Clone)]
pub enum Notice {
    Key(KeyEvent),
    InputChanged,
    SaveFailed(String),
}

type Listener = Arc<dyn Fn(Notice) + Send + Sync>;

/// What the input thread needs for each key.
struct Live {
    enabled: bool,
    bank: Arc<SoundBank>,
    tuning: Tuning,
}

struct Player {
    engine: AudioEngine,
    live: RwLock<Live>,
    pan: [f32; 256],
    random: AtomicU32,
}

impl Player {
    /// Uniform in -1..1. Quality is irrelevant here, speed is not.
    fn random(&self) -> f32 {
        let n = self.random.fetch_add(0x9E37_79B9, Relaxed);
        let n = (n ^ (n >> 15)).wrapping_mul(0x85EB_CA6B);
        let n = (n ^ (n >> 13)).wrapping_mul(0xC2B2_AE35);
        ((n ^ (n >> 16)) as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn play(&self, event: KeyEvent, bank: &SoundBank, t: &Tuning) {
        let level = t.level * if event.pressed { 1.0 } else { t.release };
        if level <= 0.0 {
            return;
        }
        let variant = ((self.random() + 1.0) * 1000.0) as usize;
        // Each key has a slightly different tone of its own, as on a real board.
        let own_tone = (event.code as u32).wrapping_mul(2_654_435_761) >> 24;
        let semitones =
            t.pitch + (own_tone as f32 / 255.0 - 0.5) * 0.5 + self.random() * t.variation * 0.8;
        let gain = level * (1.0 + self.random() * t.variation * 0.25);
        let pan = self.pan.get(event.code as usize).copied().unwrap_or(0.0) * t.stereo;
        self.engine.play(Trigger {
            sample: bank.sample(KeyClass::of(event.code), event.pressed, variant).clone(),
            rate: (semitones / 12.0).exp2(),
            left: gain * (1.0 - pan.max(0.0)),
            right: gain * (1.0 + pan.min(0.0)),
            key: event.code,
            pressed: event.pressed,
        });
    }
}

pub struct MechKeys {
    player: Arc<Player>,
    input: KeyboardInput,
    settings: Mutex<Settings>,
    saver: Saver,
    load_warning: Option<String>,
}

impl MechKeys {
    pub fn start(settings_path: PathBuf, listener: impl Fn(Notice) + Send + Sync + 'static) -> Self {
        let listener: Listener = Arc::new(listener);
        let (settings, load_warning) = settings::load(&settings_path);
        let player = Arc::new(Player {
            engine: AudioEngine::new(settings.engine_config(), settings.volume),
            live: RwLock::new(Live {
                enabled: settings.enabled,
                bank: render(&settings.profile),
                tuning: settings.tuning_for(&settings.profile),
            }),
            pan: keyboard_layouts::pan_table(),
            random: AtomicU32::new(1),
        });
        let on_key = {
            let (player, listener) = (player.clone(), listener.clone());
            move |event| {
                let live = player.live.read().unwrap();
                if live.enabled {
                    player.play(event, &live.bank, &live.tuning);
                }
                drop(live);
                listener(Notice::Key(event));
            }
        };
        let on_change = {
            let listener = listener.clone();
            move || listener(Notice::InputChanged)
        };
        Self {
            input: KeyboardInput::start(on_key, on_change),
            saver: Saver::new(settings_path, move |e| listener(Notice::SaveFailed(e))),
            settings: Mutex::new(settings),
            player,
            load_warning,
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    /// Apply new settings immediately and save them shortly after.
    /// Returns them as applied, with values brought into range.
    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> Settings {
        let mut current = self.settings.lock().unwrap();
        let mut next = current.clone();
        change(&mut next);
        next.sanitize();
        if next == *current {
            return next;
        }
        self.player.engine.set_volume(next.volume);
        if next.engine_config() != current.engine_config() {
            self.player.engine.configure(next.engine_config());
        }
        let bank = (next.profile != current.profile).then(|| render(&next.profile));
        {
            let mut live = self.player.live.write().unwrap();
            live.enabled = next.enabled;
            live.tuning = next.tuning_for(&next.profile);
            if let Some(bank) = bank {
                live.bank = bank;
            }
        }
        self.saver.save(&next);
        *current = next.clone();
        next
    }

    /// Play one key in a given profile, even while sounds are switched off.
    pub fn preview(&self, profile: Option<&str>, event: KeyEvent) -> Result<(), String> {
        let settings = self.settings();
        let id = profile.unwrap_or(&settings.profile);
        if sound_profiles::find(id).is_none() {
            return Err(format!("Unknown profile: {id}"));
        }
        let bank = if id == settings.profile {
            self.player.live.read().unwrap().bank.clone()
        } else {
            render(id)
        };
        self.player.play(event, &bank, &settings.tuning_for(id));
        Ok(())
    }

    pub fn key_from_window(&self, event: KeyEvent) {
        self.input.from_window(event);
    }

    pub fn set_window_focused(&self, focused: bool) {
        self.input.set_window_focused(focused);
    }

    pub fn input_status(&self) -> InputStatus {
        self.input.status()
    }

    pub fn engine_status(&self) -> EngineStatus {
        self.player.engine.status()
    }

    pub fn load_warning(&self) -> Option<&str> {
        self.load_warning.as_deref()
    }
}

/// Render a profile, keeping the few that exist so switching back is instant.
fn render(id: &str) -> Arc<SoundBank> {
    static CACHE: OnceLock<Mutex<Vec<(&'static str, Arc<SoundBank>)>>> = OnceLock::new();
    let spec = sound_profiles::find(id).unwrap_or(&sound_profiles::BUILT_IN[0]);
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
    if let Some((_, bank)) = cache.iter().find(|(id, _)| *id == spec.id) {
        return bank.clone();
    }
    let bank = Arc::new(SoundBank::render(spec));
    cache.push((spec.id, bank.clone()));
    bank
}
