//! Microphone, 16 kHz mono. The platform records (`platform::Capture`); what is heard is treated
//! the same on every system.
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use dictagram::platform::Capture;

use crate::worker::Cmd;

/// Loudness of the last 50 ms, 0..1, as f32 bits: drives the wave around the send button.
pub static LEVEL: AtomicU32 = AtomicU32::new(0);

#[cfg(feature = "uitest")]
const SAMPLES: usize = 800;

pub struct Mic {
    stop: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    started: Instant,
    health: Arc<Health>,
    _awake: dictagram::platform::Awake,
}

#[derive(Default)]
struct Health {
    /// Milliseconds after the start at which the last buffer arrived.
    heard_at: AtomicU64,
    /// Something other than pure zeros has arrived.
    sound: AtomicBool,
}

impl Mic {
    /// What is wrong with the microphone, if anything.
    pub fn trouble(&self) -> Option<&'static str> {
        let age = self.started.elapsed().as_millis() as u64;
        if age.saturating_sub(self.health.heard_at.load(Ordering::Relaxed)) > 2000 {
            return Some("The microphone stopped. Check that it is still connected.");
        }
        (age > 3000 && !self.health.sound.load(Ordering::Relaxed)).then_some("The microphone is silent. Is it muted?")
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            // some drivers hang while closing (a headset gone, after sleep): whoever waits for
            // this must not hang with them
            let until = Instant::now() + Duration::from_millis(1500);
            while !t.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            if t.is_finished() {
                let _ = t.join();
            } else {
                self.paused.store(true, Ordering::SeqCst); // what it still holds is not sent later
                crate::config::trouble("the microphone did not close within 1.5 seconds");
            }
        }
        LEVEL.store(0, Ordering::Relaxed);
    }
}

/// One piece of the recording, on every system: notes that the microphone is alive, moves the
/// wave, and hands the sound to the recognizer unless paused.
fn hear(samples: &[i16], paused: bool, started: Instant, health: &Health, tx: &Sender<Cmd>) {
    if !samples.is_empty() {
        health.heard_at.store(started.elapsed().as_millis() as u64, Ordering::Relaxed);
        if samples.iter().any(|&s| s != 0) {
            health.sound.store(true, Ordering::Relaxed);
        }
    }
    if !samples.is_empty() && !paused {
        let chunk: Vec<f32> = samples.iter().map(|&s| s as f32 / 32768.0).collect();
        let rms = (chunk.iter().map(|x| x * x).sum::<f32>() / samples.len() as f32).sqrt();
        LEVEL.store((rms * 8.0).min(1.0).to_bits(), Ordering::Relaxed);
        let _ = tx.send(Cmd::Audio(chunk));
    } else {
        LEVEL.store(0, Ordering::Relaxed);
    }
}

/// The microphones the system knows, by name.
pub fn devices() -> Vec<String> {
    Capture::devices()
}

/// `name`: the chosen microphone; empty, or gone, takes the system's default.
pub fn start(tx: Sender<Cmd>, name: &str) -> Result<Mic, String> {
    #[cfg(feature = "uitest")]
    if true {
        let _ = name;
        return Ok(from_file(tx));
    }
    let name = name.to_string();
    let stop = Arc::new(AtomicBool::new(false));
    let paused = Arc::new(AtomicBool::new(false));
    let (stopping, pausing) = (stop.clone(), paused.clone());
    let (ready_tx, ready_rx) = channel::<Result<(), String>>();
    let started = Instant::now();
    let health = Arc::new(Health::default());
    let report = health.clone();
    // the device is opened and closed on this thread: a driver that hangs takes nobody with it
    let thread = std::thread::spawn(move || {
        let mut capture = match Capture::open(&name) {
            Ok(capture) => capture,
            Err(error) => {
                let _ = ready_tx.send(Err(error));
                return;
            }
        };
        let _ = ready_tx.send(Ok(()));
        let mut heard = |samples: &[i16]| hear(samples, pausing.load(Ordering::Relaxed), started, &report, &tx);
        let mut since = None;
        loop {
            // what was said just before letting go is still on its way
            if stopping.load(Ordering::SeqCst) && (pausing.load(Ordering::Relaxed) || since.get_or_insert_with(Instant::now).elapsed().as_millis() >= 350) {
                capture.finish(&mut heard);
                break;
            }
            if !capture.read(&mut heard) {
                break;
            }
        }
    });
    ready_rx.recv_timeout(Duration::from_secs(4)).map_err(|_| {
        // it may still open later: then it closes again at once, and sends nothing
        paused.store(true, Ordering::SeqCst);
        stop.store(true, Ordering::SeqCst);
        crate::config::trouble("the microphone did not open within 4 seconds");
        "The microphone is not answering. Try again, or pick another one in Settings.".to_string()
    })??;
    Ok(Mic { stop, paused, thread: Some(thread), started, health, _awake: Default::default() })
}

/// A test build never opens a microphone: it hears the file named in DG_HITS\mic.txt, then silence.
#[cfg(feature = "uitest")]
fn from_file(tx: Sender<Cmd>) -> Mic {
    let dir = std::path::PathBuf::from(std::env::var_os("DG_HITS").unwrap_or_default());
    let named = std::fs::read_to_string(dir.join("mic.txt")).unwrap_or_default();
    let audio = dictagram::wav::load(std::path::Path::new(named.trim())).unwrap_or_default();
    let stop = Arc::new(AtomicBool::new(false));
    let paused = Arc::new(AtomicBool::new(false));
    let (stopping, pausing) = (stop.clone(), paused.clone());
    let started = Instant::now();
    let health = Arc::new(Health::default());
    let report = health.clone();
    let thread = std::thread::spawn(move || {
        let (mut at, mut since) = (0, None);
        for turn in 1u64.. {
            if stopping.load(Ordering::SeqCst) && (pausing.load(Ordering::Relaxed) || since.get_or_insert_with(Instant::now).elapsed().as_millis() >= 350) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50 * turn).saturating_sub(started.elapsed()));
            report.heard_at.store(started.elapsed().as_millis() as u64, Ordering::Relaxed);
            if pausing.load(Ordering::Relaxed) {
                LEVEL.store(0, Ordering::Relaxed);
                continue;
            }
            let chunk: Vec<f32> = (at..at + SAMPLES).map(|i| audio.get(i).copied().unwrap_or(0.0)).collect();
            at += SAMPLES;
            let rms = (chunk.iter().map(|x| x * x).sum::<f32>() / SAMPLES as f32).sqrt();
            if rms > 0.0 {
                report.sound.store(true, Ordering::Relaxed);
            }
            LEVEL.store((rms * 8.0).min(1.0).to_bits(), Ordering::Relaxed);
            let _ = tx.send(Cmd::Audio(chunk));
        }
    });
    Mic { stop, paused, thread: Some(thread), started, health, _awake: Default::default() }
}
