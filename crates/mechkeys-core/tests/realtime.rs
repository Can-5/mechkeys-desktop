//! The audio callback must not touch the heap. This counts every allocation and
//! free made while the mixer renders, including voices starting and finishing.

use mechkeys_core::audio_engine::{Mixer, Trigger};
use mechkeys_core::sound_profiles::{KeyClass, SoundBank, BUILT_IN};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::{atomic::AtomicU32, Arc};

thread_local!(static HEAP_CALLS: Cell<usize> = const { Cell::new(0) });

struct Counting;
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        HEAP_CALLS.with(|c| c.set(c.get() + 1));
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        HEAP_CALLS.with(|c| c.set(c.get() + 1));
        System.dealloc(p, l)
    }
}
#[global_allocator]
static GLOBAL: Counting = Counting;

#[test]
fn rendering_never_allocates_or_frees() {
    let (mut mixer, mut handle) = Mixer::new(48_000, Arc::new(AtomicU32::new(1f32.to_bits())));
    let mut out = [0.0f32; 512];
    let mut inside = 0;
    for round in 0..200usize {
        // Banks die while their samples are still ringing, as on a profile switch.
        let bank = SoundBank::render(&BUILT_IN[round / 25 % BUILT_IN.len()]);
        for k in 0..12u16 {
            handle.push(Trigger {
                sample: bank.sample(KeyClass::Normal, true, k as usize).clone(),
                rate: 1.0,
                left: 1.0,
                right: 1.0,
                key: k,
                pressed: true,
            });
        }
        drop(bank);
        let before = HEAP_CALLS.with(Cell::get);
        mixer.render(&mut out, 2);
        inside += HEAP_CALLS.with(Cell::get) - before;
    }
    assert_eq!(inside, 0);
}
