//! Built-in switch profiles and the rendered sample banks they produce.
//!
//! Every sound is synthesised from the parameters below. No recordings and no
//! third-party sound packs are involved.

mod synth;

use serde::Serialize;
use std::sync::Arc;

/// Rate at which banks are rendered. The mixer resamples for other devices.
pub const SAMPLE_RATE: u32 = 48_000;
/// Different renderings per sound, so repeated keys do not sound identical.
pub const VARIANTS: usize = 5;

pub type Sample = Arc<[f32]>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SwitchKind {
    Linear,
    Tactile,
    Clicky,
    Silent,
}

/// Physical description of a switch, consumed by the synthesiser.
#[derive(Debug, Clone, Copy)]
pub struct SwitchSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: SwitchKind,
    pub description: &'static str,
    /// Level and pitch (Hz) of the click mechanism. Zero for quiet switches.
    click: f32,
    click_hz: f32,
    /// Level of the tactile bump.
    bump: f32,
    /// Bottom-out: pitch (Hz), decay (ms) and share of impact noise.
    impact_hz: f32,
    impact_ms: f32,
    impact_noise: f32,
    /// Case resonance: pitch (Hz), decay (ms) and level.
    case_hz: f32,
    case_ms: f32,
    case_level: f32,
    /// Overall brightness, as a low-pass cutoff in Hz.
    cutoff_hz: f32,
    /// Loudness relative to the other profiles.
    level: f32,
}

pub const BUILT_IN: &[SwitchSpec] = &[
    SwitchSpec {
        id: "azure",
        name: "Azure",
        kind: SwitchKind::Clicky,
        description: "Crisp, high click. Inspired by Cherry MX Blue.",
        click: 1.0, click_hz: 4100.0, bump: 0.2,
        impact_hz: 1250.0, impact_ms: 7.0, impact_noise: 0.55,
        case_hz: 290.0, case_ms: 16.0, case_level: 0.35,
        cutoff_hz: 13000.0, level: 1.0,
    },
    SwitchSpec {
        id: "crimson",
        name: "Crimson",
        kind: SwitchKind::Linear,
        description: "Smooth and light. Inspired by Cherry MX Red.",
        click: 0.0, click_hz: 0.0, bump: 0.0,
        impact_hz: 980.0, impact_ms: 8.0, impact_noise: 0.5,
        case_hz: 250.0, case_ms: 20.0, case_level: 0.5,
        cutoff_hz: 7000.0, level: 0.8,
    },
    SwitchSpec {
        id: "umber",
        name: "Umber",
        kind: SwitchKind::Tactile,
        description: "Soft bump, balanced tone. Inspired by Cherry MX Brown.",
        click: 0.0, click_hz: 0.0, bump: 0.35,
        impact_hz: 1080.0, impact_ms: 7.5, impact_noise: 0.55,
        case_hz: 265.0, case_ms: 18.0, case_level: 0.45,
        cutoff_hz: 8000.0, level: 0.85,
    },
    SwitchSpec {
        id: "canary",
        name: "Canary",
        kind: SwitchKind::Linear,
        description: "Deep and creamy. Inspired by Gateron Yellow.",
        click: 0.0, click_hz: 0.0, bump: 0.0,
        impact_hz: 720.0, impact_ms: 11.0, impact_noise: 0.32,
        case_hz: 205.0, case_ms: 26.0, case_level: 0.7,
        cutoff_hz: 5200.0, level: 0.85,
    },
    SwitchSpec {
        id: "bamboo",
        name: "Bamboo",
        kind: SwitchKind::Tactile,
        description: "Sharp bump and a rounded pop. Inspired by Holy Panda.",
        click: 0.0, click_hz: 0.0, bump: 0.75,
        impact_hz: 860.0, impact_ms: 12.0, impact_noise: 0.4,
        case_hz: 235.0, case_ms: 24.0, case_level: 0.65,
        cutoff_hz: 7600.0, level: 0.95,
    },
    SwitchSpec {
        id: "obsidian",
        name: "Obsidian",
        kind: SwitchKind::Linear,
        description: "Low, heavy thock from a dense case.",
        click: 0.0, click_hz: 0.0, bump: 0.0,
        impact_hz: 520.0, impact_ms: 13.0, impact_noise: 0.25,
        case_hz: 150.0, case_ms: 36.0, case_level: 1.0,
        cutoff_hz: 3800.0, level: 0.95,
    },
    SwitchSpec {
        id: "relay",
        name: "Relay",
        kind: SwitchKind::Clicky,
        description: "Thick, loud click with a metallic edge.",
        click: 1.3, click_hz: 2900.0, bump: 0.4,
        impact_hz: 1050.0, impact_ms: 10.0, impact_noise: 0.6,
        case_hz: 230.0, case_ms: 24.0, case_level: 0.55,
        cutoff_hz: 11000.0, level: 1.1,
    },
    SwitchSpec {
        id: "hush",
        name: "Hush",
        kind: SwitchKind::Silent,
        description: "Damped and discreet, for shared rooms.",
        click: 0.0, click_hz: 0.0, bump: 0.05,
        impact_hz: 430.0, impact_ms: 6.0, impact_noise: 0.35,
        case_hz: 170.0, case_ms: 14.0, case_level: 0.5,
        cutoff_hz: 2200.0, level: 0.4,
    },
];

pub fn find(id: &str) -> Option<&'static SwitchSpec> {
    BUILT_IN.iter().find(|p| p.id == id)
}

/// Key sizes that sound different on a real board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyClass {
    Normal,
    /// Stabilised keys such as Enter, Shift and Backspace.
    Wide,
    Space,
}

impl KeyClass {
    pub const ALL: [KeyClass; 3] = [KeyClass::Normal, KeyClass::Wide, KeyClass::Space];

    /// Classify an evdev key code.
    pub fn of(code: u16) -> Self {
        match code {
            57 => KeyClass::Space,
            // Backspace, Enter, both Shifts, keypad +, 0 and Enter.
            14 | 28 | 42 | 54 | 78 | 82 | 96 => KeyClass::Wide,
            _ => KeyClass::Normal,
        }
    }
}

/// All samples for one profile, rendered ahead of time.
pub struct SoundBank {
    press: [[Sample; VARIANTS]; 3],
    release: [[Sample; VARIANTS]; 3],
}

impl SoundBank {
    pub fn render(spec: &SwitchSpec) -> Self {
        let set = |release: bool| {
            KeyClass::ALL.map(|class| {
                std::array::from_fn(|v| synth::render(spec, class, release, v as u32).into())
            })
        };
        Self { press: set(false), release: set(true) }
    }

    pub fn sample(&self, class: KeyClass, pressed: bool, variant: usize) -> &Sample {
        let set = if pressed { &self.press } else { &self.release };
        &set[class as usize][variant % VARIANTS]
    }
}
