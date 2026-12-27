//! Measures the time from `play` to sound arriving at a sink's monitor.
//!
//! latency <sink-name> <default|direct> <buffer frames> [presses]
//!
//! `direct` opens the sink by id; `default` uses the system default route.
//! The result includes the capture side's own delay, so it is an upper bound.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use mechkeys_core::audio_engine::{AudioEngine, EngineConfig, Trigger};
use mechkeys_core::sound_profiles::{find, KeyClass, SoundBank};
use std::sync::mpsc;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [sink, route, frames, rest @ ..] = &args[..] else {
        eprintln!("usage: latency <sink> <default|direct> <frames> [presses]");
        std::process::exit(2);
    };
    let presses: usize = rest.first().map_or(40, |n| n.parse().unwrap());
    let pulse = cpal::host_from_id(cpal::HostId::PulseAudio).unwrap();
    let device = pulse
        .devices()
        .unwrap()
        .find(|d| d.id().unwrap().to_string() == format!("pulseaudio:{sink}.monitor"))
        .expect("monitor source");
    let mut config: cpal::StreamConfig = device.default_input_config().unwrap().into();
    config.buffer_size = cpal::BufferSize::Fixed(64);
    let (tx, rx) = mpsc::channel();
    let capture = device
        .build_input_stream(
            config,
            move |data: &[f32], _| {
                let peak = data.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                let _ = tx.send((Instant::now(), peak));
            },
            |e| eprintln!("capture: {e}"),
            None,
        )
        .unwrap();
    capture.play().unwrap();
    std::thread::sleep(Duration::from_millis(400));

    let engine = AudioEngine::new(
        EngineConfig {
            device: (route == "direct").then(|| format!("pulseaudio:{sink}")),
            buffer_frames: frames.parse().unwrap(),
            suspend_after: None,
        },
        1.0,
    );
    let bank = SoundBank::render(find("azure").unwrap());
    let mut times = Vec::new();
    let mut peak = 0.0f32;
    let mut missed = 0;
    for n in 0..presses {
        while rx.try_recv().is_ok() {}
        let start = Instant::now();
        engine.play(Trigger {
            sample: bank.sample(KeyClass::Normal, true, n).clone(),
            rate: 1.0,
            left: 1.0,
            right: 1.0,
            key: 30,
            pressed: true,
        });
        let mut heard = None;
        while start.elapsed() < Duration::from_millis(500) {
            if let Ok((at, p)) = rx.recv_timeout(Duration::from_millis(50)) {
                peak = peak.max(p);
                if p > 0.02 && heard.is_none() {
                    heard = Some(at - start);
                }
            }
            if heard.is_some() && start.elapsed() > Duration::from_millis(200) {
                break;
            }
        }
        match heard {
            Some(t) => times.push(t.as_secs_f32() * 1000.0),
            None => missed += 1,
        }
        std::thread::sleep(Duration::from_millis(37 + (n as u64 * 7) % 23));
    }
    let first = times.first().copied().unwrap_or(f32::NAN);
    let mut warm = times.split_off(1.min(times.len()));
    warm.sort_by(f32::total_cmp);
    let at = |q: f32| warm.get(((warm.len() as f32 - 1.0) * q) as usize).copied().unwrap_or(f32::NAN);
    let s = engine.status();
    println!(
        "{route:7} {frames:>4} frames | first {first:5.1} ms | median {:5.1} | p95 {:5.1} | max {:5.1} | missed {missed} | peak {peak:.2} | underruns {} | {:?} {} {}",
        at(0.5), at(0.95), at(1.0), s.underruns, s.state, s.device, s.message.unwrap_or_default()
    );
}
