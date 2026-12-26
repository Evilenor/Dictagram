//! Downloads in progress: one at a time, each can be paused, resumed or thrown away.
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dictagram::models_dir;

use crate::download::{self, News, Pack};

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

pub type Board = Arc<Mutex<HashMap<&'static str, Transfer>>>;

/// Starts or resumes `pack`. `ended` gets a message worth telling: done, or why not.
pub fn start(board: &Board, pack: Pack, notify: impl Fn() + Send + 'static, ended: impl FnOnce(Result<(), String>) + Send + 'static) {
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut b = board.lock().unwrap();
        if b.get(pack.0).is_some_and(|t| !matches!(t.phase, Phase::Failed(_))) {
            return;
        }
        let done = download::partial(&models_dir(), pack.0);
        b.insert(pack.0, Transfer { done, total: pack.1 as u64, speed: 0.0, phase: Phase::Queued, core: false, stop: stop.clone(), drop: false });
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
        let dir = models_dir();
        let result = if turn.is_none() {
            Err(download::STOPPED.to_string())
        } else {
            download::BASE.iter().chain([&pack]).try_for_each(|&file| {
                let core = file.0 != pack.0;
                let sample = Cell::new((Instant::now(), download::partial(&dir, file.0)));
                let shown = Cell::new(Instant::now() - Duration::from_secs(1));
                download::fetch(&dir, file, &stop, &|news| {
                    let mut b = board.lock().unwrap();
                    let Some(t) = b.get_mut(pack.0) else { return };
                    (t.core, t.total) = (core, file.1 as u64);
                    match news {
                        News::Have(done) => {
                            let (since, had) = sample.get();
                            let secs = since.elapsed().as_secs_f32();
                            if secs >= 1.0 {
                                let now = done.saturating_sub(had) as f32 / secs;
                                t.speed = if t.speed > 0.0 { t.speed * 0.7 + now * 0.3 } else { now };
                                sample.set((Instant::now(), done));
                            }
                            (t.done, t.phase) = (done, Phase::Active);
                        }
                        News::Waiting(left) => (t.speed, t.phase) = (0.0, Phase::Waiting(left)),
                    }
                    drop(b);
                    if shown.get().elapsed() >= Duration::from_millis(200) || matches!(news, News::Waiting(_)) {
                        shown.set(Instant::now());
                        notify();
                    }
                })
            })
        };
        {
            let mut b = board.lock().unwrap();
            match &result {
                Err(e) if e != download::STOPPED => {
                    if let Some(t) = b.get_mut(pack.0) {
                        (t.speed, t.phase) = (0.0, Phase::Failed(e.clone()));
                    }
                }
                _ => {
                    if b.remove(pack.0).is_some_and(|t| t.drop) {
                        download::discard(&dir, pack.0);
                    }
                }
            }
        }
        drop(turn);
        ended(result);
        notify();
    });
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
            download::discard(&models_dir(), name);
        }
    }
}
