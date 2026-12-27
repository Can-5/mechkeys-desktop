//! Procedural switch synthesis.
//!
//! A keystroke is modelled as a few short mechanical events (click, bump,
//! bottom-out, stabiliser tick), each exciting decaying resonances plus a burst
//! of filtered noise. The case adds a slower, lower resonance.

use super::{KeyClass, SwitchSpec, SAMPLE_RATE};
use std::f32::consts::TAU;

const SR: f32 = SAMPLE_RATE as f32;
const MAX_SECONDS: f32 = 0.16;

/// Small deterministic generator, so a profile sounds the same on every launch.
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
    /// A multiplier within `1 ± amount`.
    fn around(&mut self, amount: f32) -> f32 {
        1.0 + self.next() * amount
    }
}

/// Add a decaying sine starting at `at` seconds.
fn resonance(buf: &mut [f32], at: f32, hz: f32, decay_ms: f32, gain: f32) {
    let start = (at * SR) as usize;
    let k = (-1.0 / (decay_ms * 0.001 * SR)).exp();
    let mut env = gain;
    for (i, out) in buf.iter_mut().skip(start).enumerate() {
        *out += (TAU * hz * i as f32 / SR).sin() * env;
        env *= k;
        if env < 1e-5 {
            break;
        }
    }
}

/// Add a decaying burst of band-limited noise centred near `hz`.
fn burst(buf: &mut [f32], rng: &mut Rng, at: f32, hz: f32, decay_ms: f32, gain: f32) {
    let start = (at * SR) as usize;
    let k = (-1.0 / (decay_ms * 0.001 * SR)).exp();
    // State-variable band-pass; the clamp keeps it stable.
    let f = 2.0 * (std::f32::consts::PI * hz.min(SR / 7.0) / SR).sin();
    let (mut low, mut band, mut env) = (0.0f32, 0.0f32, gain);
    for out in buf.iter_mut().skip(start) {
        let high = rng.next() - low - 0.9 * band;
        band += f * high;
        low += f * band;
        *out += band * env;
        env *= k;
        if env < 1e-5 {
            break;
        }
    }
}

pub(super) fn render(spec: &SwitchSpec, class: KeyClass, release: bool, variant: u32) -> Vec<f32> {
    let seed = spec.id.bytes().fold(0x9E37_79B9u32, |h, b| (h ^ b as u32).wrapping_mul(16_777_619));
    let mut rng = Rng((seed ^ (class as u32 * 7919 + variant * 104_729 + release as u32 * 31)) | 1);
    for _ in 0..8 {
        rng.next();
    }
    let mut buf = vec![0.0f32; (MAX_SECONDS * SR) as usize];

    // Larger keycaps are heavier: lower and longer.
    let (pitch, length, weight) = match class {
        KeyClass::Normal => (1.0, 1.0, 1.0),
        KeyClass::Wide => (0.84, 1.15, 1.12),
        KeyClass::Space => (0.68, 1.4, 1.25),
    };
    // The upstroke hits the top housing: brighter, shorter and lighter.
    let (dir_pitch, dir_length, dir_level) = if release { (1.28, 0.7, 0.5) } else { (1.0, 1.0, 1.0) };
    let hz = pitch * dir_pitch * rng.around(0.025);
    let ms = length * dir_length * rng.around(0.08);

    // Events are kept close to t=0 because any lead-in is felt as latency.
    let mut hit = 0.0008;

    if spec.click > 0.0 {
        let c = spec.click * if release { 0.55 } else { 1.0 };
        let f = spec.click_hz * rng.around(0.03);
        burst(&mut buf, &mut rng, 0.0, f * 1.2, 0.9, c * 0.9);
        resonance(&mut buf, 0.0, f, 2.6, c * 0.42);
        resonance(&mut buf, 0.0, f * 1.47, 1.8, c * 0.26);
        resonance(&mut buf, 0.0, f * 2.09, 1.1, c * 0.14);
        hit = 0.0045 * rng.around(0.15);
    }
    if spec.bump > 0.0 {
        let b = spec.bump * if release { 0.5 } else { 1.0 };
        burst(&mut buf, &mut rng, 0.0, 1900.0 * hz, 1.3, b * 0.6);
        resonance(&mut buf, 0.0, 1500.0 * hz, 2.2, b * 0.3);
        hit = f32::max(hit, 0.0025 * rng.around(0.15));
    }

    let f = spec.impact_hz * hz;
    let d = spec.impact_ms * ms;
    burst(&mut buf, &mut rng, hit, f * 2.3, 1.6 * ms, spec.impact_noise * 1.5 * weight);
    resonance(&mut buf, hit, f, d, 0.6 * weight);
    resonance(&mut buf, hit, f * 1.62 * rng.around(0.02), d * 0.6, 0.32 * weight);
    resonance(&mut buf, hit, f * 2.74 * rng.around(0.02), d * 0.35, 0.16 * weight);

    let case = spec.case_level * weight * if release { 0.45 } else { 1.0 };
    let case_hz = spec.case_hz * pitch.sqrt() * rng.around(0.02);
    resonance(&mut buf, hit, case_hz, spec.case_ms * length, case * 0.6);
    resonance(&mut buf, hit, case_hz * 1.91, spec.case_ms * length * 0.6, case * 0.25);

    // Stabiliser wire settling just after the main impact.
    if class != KeyClass::Normal {
        let at = hit + 0.0075 * rng.around(0.3);
        burst(&mut buf, &mut rng, at, 2600.0, 1.4, 0.22 * weight);
        resonance(&mut buf, at, f * 1.9, 4.0, 0.12 * weight);
    }

    finish(buf, spec, dir_level * weight.sqrt() * rng.around(0.04))
}

/// Tone, loudness and clean edges.
fn finish(mut buf: Vec<f32>, spec: &SwitchSpec, level: f32) -> Vec<f32> {
    // Two one-pole low-passes for brightness, one high-pass against DC.
    let a = 1.0 - (-TAU * spec.cutoff_hz / SR).exp();
    let hp = 1.0 - (-TAU * 60.0 / SR).exp();
    let (mut l1, mut l2, mut dc) = (0.0f32, 0.0f32, 0.0f32);
    for s in &mut buf {
        l1 += a * (*s - l1);
        l2 += a * (l1 - l2);
        dc += hp * (l2 - dc);
        *s = l2 - dc;
    }

    // Match loudness on the loudest 10 ms rather than on peaks: a thin click
    // and a dull thock with equal peaks are nowhere near equally loud.
    let win = (0.010 * SR) as usize;
    let rms = buf
        .windows(win)
        .step_by(win / 4)
        .map(|w| (w.iter().map(|s| s * s).sum::<f32>() / win as f32).sqrt())
        .fold(1e-6, f32::max);
    let peak = buf.iter().fold(1e-6f32, |m, s| m.max(s.abs()));
    let gain = (0.16 * spec.level * level / rms).min(0.85 / peak);
    for s in &mut buf {
        *s *= gain;
    }

    // Drop the inaudible tail, then fade both edges to avoid ticks.
    let end = buf.iter().rposition(|s| s.abs() > 3e-4).map_or(win, |i| i + 1);
    buf.truncate(end);
    let fade_in = 12.min(buf.len());
    for (i, s) in buf[..fade_in].iter_mut().enumerate() {
        *s *= i as f32 / fade_in as f32;
    }
    let fade_out = 240.min(buf.len());
    let n = buf.len();
    for (i, s) in buf[n - fade_out..].iter_mut().enumerate() {
        *s *= 1.0 - (i + 1) as f32 / fade_out as f32;
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::super::BUILT_IN;
    use super::*;

    fn all() -> impl Iterator<Item = (&'static str, bool, Vec<f32>)> {
        BUILT_IN.iter().flat_map(|p| {
            KeyClass::ALL.into_iter().flat_map(move |c| {
                [false, true].into_iter().flat_map(move |r| {
                    (0..5).map(move |v| (p.id, r, render(p, c, r, v)))
                })
            })
        })
    }

    #[test]
    fn samples_are_finite_bounded_and_audible() {
        for (id, _, s) in all() {
            let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            assert!(s.iter().all(|x| x.is_finite()), "{id}");
            assert!((0.02..=0.86).contains(&peak), "{id} peak {peak}");
        }
    }

    #[test]
    fn edges_are_silent_and_attack_is_immediate() {
        for (id, _, s) in all() {
            assert_eq!(s[0], 0.0, "{id}");
            assert!(s.last().unwrap().abs() < 1e-6, "{id}");
            let peak = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let onset = s.iter().position(|x| x.abs() > peak * 0.1).unwrap();
            assert!(onset < SAMPLE_RATE as usize * 3 / 1000, "{id} onset {onset}");
        }
    }

    #[test]
    fn variants_differ_but_rendering_is_deterministic() {
        let p = &BUILT_IN[0];
        let a = render(p, KeyClass::Normal, false, 0);
        assert_eq!(a, render(p, KeyClass::Normal, false, 0));
        assert_ne!(a, render(p, KeyClass::Normal, false, 1));
    }
}
