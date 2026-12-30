//! Microphone, 16 kHz mono, through the Windows wave API (Windows resamples for us).
use std::ptr::null_mut;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows_sys::Win32::Media::Audio::*;

use crate::worker::Cmd;

/// Loudness of the last 50 ms, 0..1, as f32 bits: drives the wave around the send button.
pub static LEVEL: AtomicU32 = AtomicU32::new(0);

const BUFFERS: usize = 8;
const SAMPLES: usize = 800;

pub struct Mic {
    stop: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    started: Instant,
    health: Arc<Health>,
    _awake: crate::sys::Awake,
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
                crate::sys::trouble("the microphone did not close within 1.5 seconds");
            }
        }
        LEVEL.store(0, Ordering::Relaxed);
    }
}

/// The microphones Windows knows, by name.
pub fn devices() -> Vec<String> {
    (0..unsafe { waveInGetNumDevs() }).filter_map(name_of).collect()
}

fn name_of(id: u32) -> Option<String> {
    let mut caps: WAVEINCAPSW = unsafe { std::mem::zeroed() };
    let ok = unsafe { waveInGetDevCapsW(id as usize, &mut caps, size_of::<WAVEINCAPSW>() as u32) } == 0;
    let name = unsafe { std::ptr::addr_of!(caps.szPname).read_unaligned() };
    let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
    ok.then(|| String::from_utf16_lossy(&name[..len]))
}

/// `name`: the chosen microphone; empty, or gone, takes the Windows default.
pub fn start(tx: Sender<Cmd>, name: &str) -> Result<Mic, String> {
    #[cfg(feature = "uitest")]
    if true {
        let _ = name;
        return Ok(from_file(tx));
    }
    let device = (0..unsafe { waveInGetNumDevs() }).find(|&i| !name.is_empty() && name_of(i).as_deref() == Some(name)).unwrap_or(WAVE_MAPPER);
    let stop = Arc::new(AtomicBool::new(false));
    let paused = Arc::new(AtomicBool::new(false));
    let (stopping, pausing) = (stop.clone(), paused.clone());
    let (ready_tx, ready_rx) = channel::<Result<(), String>>();
    let started = Instant::now();
    let health = Arc::new(Health::default());
    let report = health.clone();
    let thread = std::thread::spawn(move || unsafe {
        let format = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 16_000, nAvgBytesPerSec: 32_000, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let mut wave: HWAVEIN = null_mut();
        let code = waveInOpen(&mut wave, device, &format, 0, 0, CALLBACK_NULL);
        if code != 0 {
            let _ = ready_tx.send(Err(format!("Microphone is not available (error {code})")));
            return;
        }
        let size = size_of::<WAVEHDR>() as u32;
        let mut data = vec![[0i16; SAMPLES]; BUFFERS];
        let mut headers: Vec<WAVEHDR> = (0..BUFFERS).map(|_| std::mem::zeroed()).collect();
        for (h, d) in headers.iter_mut().zip(data.iter_mut()) {
            h.lpData = d.as_mut_ptr().cast();
            h.dwBufferLength = (SAMPLES * 2) as u32;
            waveInPrepareHeader(wave, h, size);
            waveInAddBuffer(wave, h, size);
        }
        let code = waveInStart(wave);
        if code != 0 {
            waveInReset(wave);
            for h in headers.iter_mut() {
                waveInUnprepareHeader(wave, h, size);
            }
            waveInClose(wave);
            let _ = ready_tx.send(Err(format!("Microphone is not available (error {code})")));
            return;
        }
        let _ = ready_tx.send(Ok(()));
        let mut next = 0;
        let mut since = None;
        loop {
            let ending = stopping.load(Ordering::SeqCst) && (pausing.load(Ordering::Relaxed) || since.get_or_insert_with(std::time::Instant::now).elapsed().as_millis() >= 350);
            if ending {
                waveInReset(wave); // hands back every buffer, with what it holds
            }
            for _ in 0..BUFFERS {
                if headers[next].dwFlags & WHDR_DONE == 0 {
                    break;
                }
                let n = headers[next].dwBytesRecorded as usize / 2;
                if n > 0 {
                    report.heard_at.store(started.elapsed().as_millis() as u64, Ordering::Relaxed);
                    if data[next][..n].iter().any(|&s| s != 0) {
                        report.sound.store(true, Ordering::Relaxed);
                    }
                }
                if n > 0 && !pausing.load(Ordering::Relaxed) {
                    let chunk: Vec<f32> = data[next][..n].iter().map(|&s| s as f32 / 32768.0).collect();
                    let rms = (chunk.iter().map(|x| x * x).sum::<f32>() / n as f32).sqrt();
                    LEVEL.store((rms * 8.0).min(1.0).to_bits(), Ordering::Relaxed);
                    let _ = tx.send(Cmd::Audio(chunk));
                } else {
                    LEVEL.store(0, Ordering::Relaxed);
                }
                if !ending {
                    headers[next].dwBytesRecorded = 0;
                    waveInAddBuffer(wave, &mut headers[next], size);
                }
                next = (next + 1) % BUFFERS;
            }
            if ending {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        for h in headers.iter_mut() {
            waveInUnprepareHeader(wave, h, size);
        }
        waveInClose(wave);
    });
    ready_rx.recv_timeout(Duration::from_secs(4)).map_err(|_| {
        // it may still open later: then it closes again at once, and sends nothing
        paused.store(true, Ordering::SeqCst);
        stop.store(true, Ordering::SeqCst);
        crate::sys::trouble("the microphone did not open within 4 seconds");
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
