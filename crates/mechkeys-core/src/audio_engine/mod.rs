//! Low-latency playback.
//!
//! A control thread owns the output stream: it opens it on demand, closes it
//! after a period of silence and reopens it after errors. Callers only push
//! small `Trigger`s into a bounded ring that the audio callback drains.

mod mixer;

pub use mixer::{Mixer, MixerHandle, MAX_VOICES};

use crate::sound_profiles::Sample;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig};
use serde::Serialize;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// A key sound that could not start within this time is dropped, not played late.
const STALE: Duration = Duration::from_millis(250);
/// Minimum pause between attempts to open a failing device.
const RETRY: Duration = Duration::from_secs(1);
const OPEN_TIMEOUT: Duration = Duration::from_secs(3);

pub struct Trigger {
    pub sample: Sample,
    /// Playback speed; 1.0 is the original pitch.
    pub rate: f32,
    pub left: f32,
    pub right: f32,
    pub key: u16,
    pub pressed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngineConfig {
    /// A device id from `output_devices`, or `None` for the system default.
    pub device: Option<String>,
    pub buffer_frames: u32,
    /// Close the stream after this much silence. `None` keeps it open.
    pub suspend_after: Option<Duration>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EngineState {
    /// No stream is open; the next key opens one.
    Idle,
    Running,
    Error,
}

#[derive(Debug, Clone, Serialize)]
pub struct EngineStatus {
    pub state: EngineState,
    pub device: String,
    pub sample_rate: u32,
    pub buffer_frames: u32,
    /// Set when something needs attention, even if sound still works.
    pub message: Option<String>,
    pub underruns: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutputDevice {
    pub id: String,
    pub name: String,
}

enum Control {
    /// Play this, opening the stream first.
    Wake(Trigger, Instant),
    Configure(EngineConfig),
    /// A stream reported an error. The number identifies which stream.
    Failed(u64, cpal::Error),
    Shutdown,
}

struct Shared {
    mixer: Mutex<Option<MixerHandle>>,
    volume: Arc<AtomicU32>,
    status: Mutex<EngineStatus>,
    epoch: Instant,
    last_play_ms: AtomicU64,
    underruns: AtomicU64,
}

pub struct AudioEngine {
    shared: Arc<Shared>,
    control: mpsc::Sender<Control>,
    thread: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn new(config: EngineConfig, volume: f32) -> Self {
        let shared = Arc::new(Shared {
            mixer: Mutex::new(None),
            volume: Arc::new(AtomicU32::new(volume.to_bits())),
            status: Mutex::new(EngineStatus {
                state: EngineState::Idle,
                device: String::new(),
                sample_rate: 0,
                buffer_frames: config.buffer_frames,
                message: None,
                underruns: 0,
            }),
            epoch: Instant::now(),
            last_play_ms: AtomicU64::new(0),
            underruns: AtomicU64::new(0),
        });
        let (tx, rx) = mpsc::channel();
        let worker = Worker {
            shared: shared.clone(),
            config,
            control: tx.clone(),
            stream: None,
            generation: 0,
            last_failure: None,
        };
        let thread = std::thread::Builder::new()
            .name("mechkeys-audio".into())
            .spawn(move || worker.run(rx))
            .expect("spawn audio control thread");
        Self { shared, control: tx, thread: Some(thread) }
    }

    pub fn play(&self, trigger: Trigger) {
        self.shared.last_play_ms.store(self.shared.epoch.elapsed().as_millis() as u64, Relaxed);
        if let Some(mixer) = self.shared.mixer.lock().unwrap().as_mut() {
            // A full queue means dozens of keys in one buffer; dropping is fine.
            mixer.push(trigger);
            return;
        }
        let _ = self.control.send(Control::Wake(trigger, Instant::now()));
    }

    pub fn set_volume(&self, volume: f32) {
        self.shared.volume.store(volume.clamp(0.0, 1.0).to_bits(), Relaxed);
    }

    pub fn configure(&self, config: EngineConfig) {
        let _ = self.control.send(Control::Configure(config));
    }

    pub fn status(&self) -> EngineStatus {
        let mut s = self.shared.status.lock().unwrap().clone();
        s.underruns = self.shared.underruns.load(Relaxed);
        s
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        let _ = self.control.send(Control::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Worker {
    shared: Arc<Shared>,
    config: EngineConfig,
    control: mpsc::Sender<Control>,
    stream: Option<cpal::Stream>,
    generation: u64,
    last_failure: Option<Instant>,
}

impl Worker {
    fn run(mut self, rx: mpsc::Receiver<Control>) {
        loop {
            // With no stream open there is nothing to time, so sleep fully.
            let message = match (self.stream.is_some(), self.config.suspend_after) {
                (true, Some(limit)) => {
                    let left = limit.saturating_sub(self.silence());
                    if left.is_zero() {
                        self.close(EngineState::Idle, None);
                        continue;
                    }
                    match rx.recv_timeout(left) {
                        Ok(m) => m,
                        Err(RecvTimeoutError::Timeout) => continue,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
                _ => match rx.recv() {
                    Ok(m) => m,
                    Err(_) => break,
                },
            };
            match message {
                Control::Wake(trigger, at) => {
                    if self.stream.is_none() && !self.cooling_down() {
                        self.open();
                    }
                    if at.elapsed() < STALE {
                        if let Some(m) = self.shared.mixer.lock().unwrap().as_mut() {
                            m.push(trigger);
                        }
                    }
                }
                Control::Configure(config) => {
                    let reopen = config.device != self.config.device
                        || config.buffer_frames != self.config.buffer_frames;
                    self.config = config;
                    if reopen {
                        self.close(EngineState::Idle, None);
                        self.last_failure = None;
                        // Open now so a bad device is reported right away.
                        self.shared
                            .last_play_ms
                            .store(self.shared.epoch.elapsed().as_millis() as u64, Relaxed);
                        self.open();
                    }
                }
                Control::Failed(generation, error) if generation == self.generation => {
                    log::warn!("audio stream failed: {error}");
                    self.close(EngineState::Error, Some(error.to_string()));
                    if !self.cooling_down() {
                        self.last_failure = Some(Instant::now());
                        self.open();
                    }
                }
                Control::Failed(..) => {}
                Control::Shutdown => break,
            }
        }
        self.close(EngineState::Idle, None);
    }

    fn silence(&self) -> Duration {
        let last = self.shared.last_play_ms.load(Relaxed);
        self.shared.epoch.elapsed().saturating_sub(Duration::from_millis(last))
    }

    fn cooling_down(&self) -> bool {
        self.last_failure.is_some_and(|t| t.elapsed() < RETRY)
    }

    fn close(&mut self, state: EngineState, message: Option<String>) {
        // Take the handle first so new keys wake us instead of a dead stream.
        *self.shared.mixer.lock().unwrap() = None;
        self.stream = None;
        let mut s = self.shared.status.lock().unwrap();
        s.state = state;
        s.message = message;
    }

    fn open(&mut self) {
        let mut note = None;
        let mut result = self.try_open(self.config.device.clone());
        if self.config.device.is_some() {
            if let Err(e) = &result {
                note = Some(format!("Chosen output is unavailable ({e}). Using the system default."));
                result = self.try_open(None);
            }
        }
        match result {
            Ok((stream, handle, device, rate)) => {
                self.stream = Some(stream);
                *self.shared.mixer.lock().unwrap() = Some(handle);
                let mut s = self.shared.status.lock().unwrap();
                *s = EngineStatus {
                    state: EngineState::Running,
                    device,
                    sample_rate: rate,
                    buffer_frames: self.config.buffer_frames,
                    message: note,
                    underruns: 0,
                };
            }
            Err(e) => {
                log::error!("cannot open audio output: {e}");
                self.last_failure = Some(Instant::now());
                self.close(EngineState::Error, Some(format!("Cannot open audio output: {e}")));
            }
        }
    }

    #[allow(clippy::type_complexity)]
    fn try_open(
        &mut self,
        device_id: Option<String>,
    ) -> Result<(cpal::Stream, MixerHandle, String, u32), cpal::Error> {
        let (device, name) = find_device(device_id.as_deref())?;
        let supported = device.default_output_config()?;
        let config = StreamConfig {
            channels: supported.channels(),
            sample_rate: supported.sample_rate(),
            buffer_size: BufferSize::Fixed(self.config.buffer_frames),
        };
        self.generation += 1;
        let format = supported.sample_format();
        let built = match format {
            SampleFormat::I16 => self.build::<i16>(&device, config),
            SampleFormat::I32 => self.build::<i32>(&device, config),
            _ => self.build::<f32>(&device, config),
        };
        let (stream, handle) = match built {
            Ok(ok) => ok,
            Err(e) => {
                // Some devices reject fixed buffers; let them choose.
                log::info!("retrying with the device's own buffer size: {e}");
                let config = StreamConfig { buffer_size: BufferSize::Default, ..config };
                self.build::<f32>(&device, config)?
            }
        };
        stream.play()?;
        Ok((stream, handle, name, config.sample_rate))
    }

    fn build<T>(
        &self,
        device: &cpal::Device,
        config: StreamConfig,
    ) -> Result<(cpal::Stream, MixerHandle), cpal::Error>
    where
        T: SizedSample + FromSample<f32> + Send + 'static,
    {
        let channels = config.channels.max(1) as usize;
        let (mut mixer, handle) = Mixer::new(config.sample_rate, self.shared.volume.clone());
        // Fixed scratch space: the callback must not allocate.
        let mut scratch = vec![0.0f32; 512 * channels];
        let (control, generation, shared) =
            (self.control.clone(), self.generation, self.shared.clone());
        let stream = device.build_output_stream(
            config,
            move |data: &mut [T], _| {
                for chunk in data.chunks_mut(scratch.len()) {
                    let mixed = &mut scratch[..chunk.len()];
                    mixer.render(mixed, channels);
                    for (out, s) in chunk.iter_mut().zip(mixed) {
                        *out = T::from_sample(*s);
                    }
                }
            },
            move |error: cpal::Error| match error.kind() {
                ErrorKind::Xrun => {
                    shared.underruns.fetch_add(1, Relaxed);
                }
                // Rerouted by the system, and real-time priority being refused,
                // both leave the stream working.
                ErrorKind::DeviceChanged => {}
                ErrorKind::RealtimeDenied => log::info!("no real-time priority: {error}"),
                _ => {
                    let _ = control.send(Control::Failed(generation, error));
                }
            },
            Some(OPEN_TIMEOUT),
        )?;
        Ok((stream, handle))
    }
}

/// The host used to enumerate and open specific devices. On Linux the
/// PulseAudio protocol (also spoken by PipeWire) reports real outputs, whereas
/// ALSA lists dozens of virtual ones.
fn device_host() -> cpal::Host {
    #[cfg(target_os = "linux")]
    if let Ok(host) = cpal::host_from_id(cpal::HostId::PulseAudio) {
        return host;
    }
    cpal::default_host()
}

/// The host whose default device follows the system's current output. On Linux
/// that is ALSA's `default`, which the sound server keeps routed.
fn default_output() -> Option<cpal::Device> {
    #[cfg(target_os = "linux")]
    if let Some(d) =
        cpal::host_from_id(cpal::HostId::Alsa).ok().and_then(|h| h.default_output_device())
    {
        if d.default_output_config().is_ok() {
            return Some(d);
        }
    }
    device_host().default_output_device()
}

fn find_device(id: Option<&str>) -> Result<(cpal::Device, String), cpal::Error> {
    let missing = || cpal::Error::with_message(ErrorKind::DeviceNotAvailable, "device not found");
    match id {
        None => Ok((default_output().ok_or_else(missing)?, "System default".into())),
        Some(id) => {
            let id = id.parse()?;
            let device = device_host().device_by_id(&id).ok_or_else(missing)?;
            let name = display_name(&device);
            Ok((device, name))
        }
    }
}

fn display_name(device: &cpal::Device) -> String {
    device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "Unknown device".into())
}

pub fn output_devices() -> Result<Vec<OutputDevice>, String> {
    let devices = device_host().output_devices().map_err(|e| e.to_string())?;
    Ok(devices
        .filter_map(|d| Some(OutputDevice { id: d.id().ok()?.to_string(), name: display_name(&d) }))
        .collect())
}
