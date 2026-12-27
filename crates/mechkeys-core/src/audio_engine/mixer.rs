//! The real-time part of the engine.
//!
//! `Mixer::render` runs inside the audio callback. It must never lock, allocate
//! or free. Finished samples are handed back through a ring so that their last
//! reference is always dropped on another thread.

use super::Trigger;
use crate::sound_profiles::Sample;
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;

/// Voices allowed to ring at once; older ones are faded out beyond this.
pub const MAX_VOICES: usize = 24;
/// Extra slots so faded voices can finish while new ones start.
const SLOTS: usize = MAX_VOICES + 16;
const COMMANDS: usize = 64;
/// Above this level the output is compressed smoothly towards 1.0.
const KNEE: f32 = 0.7;

struct Voice {
    sample: Sample,
    pos: f64,
    step: f64,
    left: f32,
    right: f32,
    key: u16,
    pressed: bool,
    /// Current fade gain, and how much it falls per frame once fading.
    fade: f32,
    fade_step: f32,
    age: u64,
}

pub struct Mixer {
    commands: Consumer<Trigger>,
    spent: Producer<Sample>,
    slots: [Option<Voice>; SLOTS],
    volume_target: Arc<AtomicU32>,
    volume: f32,
    smoothing: f32,
    fade_step: f32,
    device_rate: f32,
    age: u64,
}

/// The non-real-time ends of the mixer's rings.
pub struct MixerHandle {
    commands: Producer<Trigger>,
    spent: Consumer<Sample>,
}

impl MixerHandle {
    /// Queue a sound. Returns false if the queue is full.
    pub fn push(&mut self, trigger: Trigger) -> bool {
        // Frees finished samples here, away from the audio thread.
        while self.spent.pop().is_ok() {}
        self.commands.push(trigger).is_ok()
    }
}

impl Mixer {
    /// `volume` holds the bits of an `f32` and may be changed at any time.
    pub fn new(device_rate: u32, volume: Arc<AtomicU32>) -> (Self, MixerHandle) {
        let (cmd_tx, cmd_rx) = RingBuffer::new(COMMANDS);
        let (spent_tx, spent_rx) = RingBuffer::new(SLOTS + COMMANDS);
        let rate = device_rate as f32;
        let mixer = Self {
            commands: cmd_rx,
            spent: spent_tx,
            slots: std::array::from_fn(|_| None),
            volume: f32::from_bits(volume.load(Relaxed)),
            volume_target: volume,
            smoothing: 1.0 - (-1.0 / (0.005 * rate)).exp(),
            fade_step: 1.0 / (0.004 * rate),
            device_rate: rate,
            age: 0,
        };
        (mixer, MixerHandle { commands: cmd_tx, spent: spent_rx })
    }

    pub fn active_voices(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    fn start_queued(&mut self) {
        while let Ok(t) = self.commands.pop() {
            // The same key restarting replaces its own earlier sound.
            for v in self.slots.iter_mut().flatten() {
                if v.key == t.key && v.pressed == t.pressed {
                    v.fade_step = self.fade_step;
                }
            }
            let sounding = self.slots.iter().flatten().filter(|v| v.fade_step == 0.0).count();
            if sounding >= MAX_VOICES {
                let oldest =
                    self.slots.iter_mut().flatten().filter(|v| v.fade_step == 0.0).min_by_key(|v| v.age);
                if let Some(v) = oldest {
                    v.fade_step = self.fade_step;
                }
            }
            let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) else {
                let _ = self.spent.push(t.sample).map_err(|e| std::mem::forget(e));
                continue;
            };
            self.age += 1;
            *slot = Some(Voice {
                step: t.rate as f64 * crate::sound_profiles::SAMPLE_RATE as f64 / self.device_rate as f64,
                sample: t.sample,
                pos: 0.0,
                left: t.left,
                right: t.right,
                key: t.key,
                pressed: t.pressed,
                fade: 1.0,
                fade_step: 0.0,
                age: self.age,
            });
        }
    }

    /// Fill an interleaved buffer.
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        self.start_queued();
        out.fill(0.0);

        for slot in &mut self.slots {
            let Some(v) = slot else { continue };
            let mut done = false;
            for frame in out.chunks_exact_mut(channels) {
                let i = v.pos as usize;
                if i + 1 >= v.sample.len() || v.fade <= 0.0 {
                    done = true;
                    break;
                }
                let frac = (v.pos - i as f64) as f32;
                let s = (v.sample[i] + (v.sample[i + 1] - v.sample[i]) * frac) * v.fade;
                if channels == 1 {
                    frame[0] += s * (v.left + v.right) * 0.5;
                } else {
                    frame[0] += s * v.left;
                    frame[1] += s * v.right;
                }
                v.pos += v.step;
                v.fade -= v.fade_step;
            }
            if done {
                // If the ring were ever full, keep the voice and retry later
                // rather than free memory on the audio thread.
                if !self.spent.is_full() {
                    if let Some(v) = slot.take() {
                        let _ = self.spent.push(v.sample);
                    }
                }
            }
        }

        let target = f32::from_bits(self.volume_target.load(Relaxed));
        for frame in out.chunks_exact_mut(channels) {
            self.volume += (target - self.volume) * self.smoothing;
            for s in frame {
                *s = limit(*s * self.volume);
            }
        }
    }
}

/// Transparent below the knee, and never exceeds 1.0 above it.
fn limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= KNEE {
        x
    } else {
        (KNEE + (1.0 - KNEE) * ((a - KNEE) / (1.0 - KNEE)).tanh()).copysign(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(v: f32) -> Arc<AtomicU32> {
        Arc::new(AtomicU32::new(v.to_bits()))
    }

    fn trigger(key: u16, sample: &Sample) -> Trigger {
        Trigger { sample: sample.clone(), rate: 1.0, left: 1.0, right: 1.0, key, pressed: true }
    }

    #[test]
    fn output_never_clips_with_many_loud_voices() {
        let (mut m, mut h) = Mixer::new(48_000, volume(1.0));
        let loud: Sample = vec![0.9; 4000].into();
        for k in 0..40 {
            assert!(h.push(trigger(k, &loud)));
        }
        let mut out = [0.0; 512];
        m.render(&mut out, 2);
        assert!(out.iter().any(|s| *s > 0.9));
        assert!(out.iter().all(|s| s.abs() <= 1.0));
    }

    #[test]
    fn voices_are_bounded_and_samples_are_returned() {
        let (mut m, mut h) = Mixer::new(48_000, volume(1.0));
        let s: Sample = vec![0.1; 20_000].into();
        let mut out = [0.0; 512];
        for round in 0..20u16 {
            for k in 0..10 {
                h.push(trigger(round * 10 + k, &s));
            }
            m.render(&mut out, 2);
        }
        for _ in 0..4 {
            m.render(&mut out, 2);
        }
        assert!(m.active_voices() <= MAX_VOICES, "{}", m.active_voices());
        for _ in 0..200 {
            m.render(&mut out, 2);
        }
        assert_eq!(m.active_voices(), 0);
        while h.spent.pop().is_ok() {}
        assert_eq!(Arc::strong_count(&s), 1, "every reference came back");
    }

    #[test]
    fn retriggering_a_key_fades_instead_of_stacking() {
        let (mut m, mut h) = Mixer::new(48_000, volume(1.0));
        let s: Sample = vec![0.1; 20_000].into();
        let mut out = [0.0; 1024];
        for _ in 0..6 {
            h.push(trigger(30, &s));
            m.render(&mut out, 2);
        }
        assert_eq!(m.active_voices(), 1);
    }

    #[test]
    fn sound_starts_in_the_first_frames_and_respects_channels() {
        for channels in [1, 2, 6] {
            let (mut m, mut h) = Mixer::new(44_100, volume(0.5));
            let s: Sample = vec![0.5; 5000].into();
            h.push(trigger(1, &s));
            let mut out = vec![9.0; channels * 64];
            m.render(&mut out, channels);
            assert!((out[0] - 0.25).abs() < 1e-3);
            if channels > 2 {
                assert_eq!(out[2], 0.0);
            }
        }
    }

    #[test]
    fn volume_changes_without_a_jump() {
        let vol = volume(1.0);
        let (mut m, mut h) = Mixer::new(48_000, vol.clone());
        h.push(trigger(1, &vec![0.5; 9000].into()));
        let mut out = [0.0; 960];
        m.render(&mut out, 2);
        let before = out[958];
        vol.store(0f32.to_bits(), Relaxed);
        m.render(&mut out, 2);
        assert!((out[0] - before).abs() < 0.01);
        m.render(&mut out, 2);
        m.render(&mut out, 2);
        m.render(&mut out, 2);
        assert!(out[958].abs() < 0.01);
    }
}
