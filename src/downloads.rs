//! Downloads in progress: one at a time, each can be paused, resumed or thrown away.
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dictagram::{models_dir, translate};

use crate::download::{self, News, Pack};
use crate::settings::State;

#[derive(Clone, PartialEq)]
pub enum Phase {
    Queued,
    Active,
    /// No connection; seconds until the next try.
    Waiting(u64),
    Failed(String),
}

pub struct Transfer {
    pub done: u64,
    pub total: u64,
    /// Bytes per second, smoothed.
    pub speed: f32,
    pub phase: Phase,
    /// The shared core files are on their way before the language itself.
    pub core: bool,
    stop: Arc<AtomicBool>,
    /// Delete the half-finished file once stopped.
    drop: bool,
}

impl Transfer {
    /// What a row says about it.
    pub fn state(&self) -> State {
        match &self.phase {
            Phase::Failed(e) => State::Failed(e.clone()),
            phase => State::Loading {
                done: self.done,
                total: self.total,
                speed: self.speed,
                core: self.core,
                waiting: match phase {
                    Phase::Waiting(s) => Some(*s),
                    _ => None,
                },
                queued: *phase == Phase::Queued,
            },
        }
    }
}

pub type Board = Arc<Mutex<HashMap<&'static str, Transfer>>>;

/// Starts or resumes `pack`. `ended` gets a message worth telling: done, or why not.
pub fn start(board: &Board, pack: Pack, notify: impl Fn() + Send + 'static, ended: impl FnOnce(Result<(), String>) + Send + 'static) {
    let done = download::partial(&models_dir(), pack.0);
    let files: Vec<Pack> = download::BASE.iter().copied().chain([pack]).collect();
    begin(board, pack.0, pack.1 as u64, done, notify, ended, move |stop, report| {
        files.iter().try_for_each(|&file| {
            download::fetch(&models_dir(), file, stop, &|news| {
                let done = match news {
                    News::Have(done) => Ok(done),
                    News::Waiting(left) => Err(left),
                };
                report(done, file.1 as u64, file.0 != pack.0);
            })
        })
    });
}

/// The name a language's translation download goes by on the board.
pub fn translation_key(code: &str) -> Option<&'static str> {
    translate::parts(code).last().map(|p| p.0)
}

/// What a language still needs for translation, as one download with one bar.
pub fn start_translation(board: &Board, code: &str, notify: impl Fn() + Send + 'static, ended: impl FnOnce(Result<(), String>) + Send + 'static) {
    let Some(key) = translation_key(code) else { return };
    let dir = translate::dir();
    let files = translate::lacking(&dir, code);
    let total = files.iter().map(|f| f.1 as u64).sum();
    let done = files.iter().map(|f| download::partial(&dir, f.0)).sum();
    begin(board, key, total, done, notify, ended, move |stop, report| {
        let mut before = 0;
        files.iter().try_for_each(|&file| {
            let result = download::fetch_from(&download::TRANSLATE_SOURCES, &dir, file, stop, &|news| {
                let done = match news {
                    News::Have(done) => Ok(before + done),
                    News::Waiting(left) => Err(left),
                };
                report(done, total, file.0 == translate::ENGINE);
            });
            before += file.1 as u64;
            result
        })
    });
}

/// What a download says as it goes: bytes on disk, or seconds until the next try; the size of
/// what is being fetched; and whether that is the part every language shares.
type Report<'a> = dyn Fn(Result<u64, u64>, u64, bool) + 'a;

fn begin(
    board: &Board,
    key: &'static str,
    total: u64,
    done: u64,
    notify: impl Fn() + Send + 'static,
    ended: impl FnOnce(Result<(), String>) + Send + 'static,
    job: impl FnOnce(&AtomicBool, &Report) -> Result<(), String> + Send + 'static,
) {
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut b = board.lock().unwrap();
        if b.get(key).is_some_and(|t| !matches!(t.phase, Phase::Failed(_))) {
            return;
        }
        b.insert(key, Transfer { done, total, speed: 0.0, phase: Phase::Queued, core: false, stop: stop.clone(), drop: false });
    }
    let board = board.clone();
    std::thread::spawn(move || {
        static ONE: Mutex<()> = Mutex::new(());
        let turn = loop {
            if stop.load(Relaxed) {
                break None;
            }
            match ONE.try_lock() {
                Ok(t) => break Some(t),
                Err(std::sync::TryLockError::Poisoned(p)) => break Some(p.into_inner()),
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        };
        let result = if turn.is_none() {
            Err(download::STOPPED.to_string())
        } else {
            let sample = Cell::new(None::<(Instant, u64)>);
            let shown = Cell::new(Instant::now() - Duration::from_secs(1));
            job(&stop, &|news, total, core| {
                let mut b = board.lock().unwrap();
                let Some(t) = b.get_mut(key) else { return };
                (t.core, t.total) = (core, total);
                match news {
                    Ok(done) => {
                        match sample.get() {
                            // a new file starts its own count
                            Some((since, had)) if done >= had => {
                                let secs = since.elapsed().as_secs_f32();
                                if secs >= 1.0 {
                                    let now = (done - had) as f32 / secs;
                                    t.speed = if t.speed > 0.0 { t.speed * 0.7 + now * 0.3 } else { now };
                                    sample.set(Some((Instant::now(), done)));
                                }
                            }
                            _ => sample.set(Some((Instant::now(), done))),
                        }
                        (t.done, t.phase) = (done, Phase::Active);
                    }
                    Err(left) => (t.speed, t.phase) = (0.0, Phase::Waiting(left)),
                }
                drop(b);
                if shown.get().elapsed() >= Duration::from_millis(200) || news.is_err() {
                    shown.set(Instant::now());
                    notify();
                }
            })
        };
        {
            let mut b = board.lock().unwrap();
            match &result {
                Err(e) if e != download::STOPPED => {
                    if let Some(t) = b.get_mut(key) {
                        (t.speed, t.phase) = (0.0, Phase::Failed(e.clone()));
                    }
                }
                _ => {
                    if b.remove(key).is_some_and(|t| t.drop) {
                        discard(key);
                    }
                }
            }
        }
        drop(turn);
        ended(result);
        notify();
    });
}

/// Deletes what has arrived of a download.
fn discard(key: &str) {
    match key.strip_suffix("_out.ttpack") {
        Some(code) => {
            let dir = translate::dir();
            translate::lacking(&dir, code).iter().filter(|f| f.0 != translate::ENGINE).for_each(|f| download::discard(&dir, f.0));
        }
        None => download::discard(&models_dir(), key),
    }
}

/// Stops and keeps what has arrived.
pub fn pause(board: &Board, name: &str) {
    if let Some(t) = board.lock().unwrap().get(name) {
        t.stop.store(true, Relaxed);
    }
}

/// Stops and deletes what has arrived.
pub fn cancel(board: &Board, name: &str) {
    let mut b = board.lock().unwrap();
    match b.get_mut(name) {
        Some(t) if !matches!(t.phase, Phase::Failed(_)) => {
            t.drop = true;
            t.stop.store(true, Relaxed);
        }
        _ => {
            b.remove(name);
            discard(name);
        }
    }
}
