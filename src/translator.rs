//! The one thread that translates while the app runs: words still being spoken, the finished
//! dictation, the Translate page and the clipboard share one copy of the models, which is let go
//! after the same idle time as the speech models.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dictagram::translate::{self as tr, How};

use crate::worker::Shared;

pub enum Ask {
    /// Words still being spoken in dictation `id`; only the newest matters.
    Live { id: u64, spoken: Option<&'static str>, text: String, to: String, how: How },
    /// The finished dictation, waited for by the thread that wrote it.
    Final { from: &'static str, to: String, text: String, how: How, reply: Sender<Result<String, String>> },
    /// The Translate page's request `id`; only the newest matters.
    Page { id: u64, from: Option<&'static str>, to: String, text: String, how: How },
    /// Text taken from the clipboard.
    Clip { from: &'static str, to: String, text: String, how: How },
    /// Language files are about to be deleted: let go of the models.
    Unload,
}

/// What came out, for the window to pick up.
#[derive(Default)]
pub struct Mail {
    /// The dictation and its translation so far.
    pub live: (u64, String),
    /// The Translate page: request, what is translated so far, and whether that is all of it.
    pub page: Option<(u64, Result<String, String>, bool)>,
    /// The clipboard: from, to, what was there, and its translation.
    pub clip: Option<(&'static str, String, String, Result<String, String>)>,
}

static SENDER: Mutex<Option<Sender<Ask>>> = Mutex::new(None);
/// Numbers of the newest live and page requests, and how many finished dictations wait: work
/// that is no longer wanted stops at its next step.
static LIVE: AtomicU64 = AtomicU64::new(0);
static PAGE: AtomicU64 = AtomicU64::new(0);
static FINALS: AtomicU64 = AtomicU64::new(0);

/// False when no translator is running (a test, or the program is closing).
pub fn ask(what: Ask) -> bool {
    let sender = SENDER.lock().unwrap_or_else(|e| e.into_inner());
    let Some(sender) = sender.as_ref() else { return false };
    match &what {
        Ask::Live { .. } => _ = LIVE.fetch_add(1, SeqCst),
        Ask::Page { .. } => _ = PAGE.fetch_add(1, SeqCst),
        Ask::Final { .. } => _ = FINALS.fetch_add(1, SeqCst),
        _ => {}
    }
    sender.send(what).is_ok()
}

/// The finished dictation, translated with whatever the preview already has in memory.
pub fn finished(from: &'static str, to: &str, text: &str, how: How) -> Result<String, String> {
    let (reply, answer) = channel();
    if !ask(Ask::Final { from, to: to.to_string(), text: text.to_string(), how: how.clone(), reply }) {
        return tr::Engine::new(tr::dir()).translate(from, to, text, &how);
    }
    answer.recv().unwrap_or_else(|_| Err("The translator stopped unexpectedly".into()))
}

pub fn spawn(shared: Arc<Mutex<Shared>>, notify: impl Fn() + Send + 'static) {
    let (tx, rx) = channel();
    *SENDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
    std::thread::spawn(move || run(rx, shared, notify));
}

#[derive(Default)]
struct Pending {
    finals: VecDeque<Ask>,
    clip: Option<Ask>,
    page: Option<Ask>,
    live: Option<Ask>,
}

impl Pending {
    fn take(&mut self, what: Ask, engine: &mut tr::Engine) {
        match what {
            Ask::Final { .. } => self.finals.push_back(what),
            Ask::Clip { .. } => self.clip = Some(what),
            Ask::Page { .. } => self.page = Some(what),
            Ask::Live { .. } => self.live = Some(what),
            Ask::Unload => engine.unload(),
        }
    }

    fn next(&mut self) -> Option<Ask> {
        self.finals.pop_front().or_else(|| self.clip.take()).or_else(|| self.page.take()).or_else(|| self.live.take())
    }
}

/// Sentences already translated while dictating, by what was asked of them.
type Seen = HashMap<(&'static str, String, u16, String), String>;

fn run(rx: Receiver<Ask>, shared: Arc<Mutex<Shared>>, notify: impl Fn()) {
    let mut engine = tr::Engine::new(tr::dir());
    let mut pending = Pending::default();
    let mut seen = Seen::new();
    loop {
        while let Ok(what) = rx.try_recv() {
            pending.take(what, &mut engine);
        }
        let Some(what) = pending.next() else {
            let keep = crate::worker::KEEP_READY.load(SeqCst);
            let got = if engine.loaded() && keep > 0 {
                match rx.recv_timeout(Duration::from_secs(keep.into())) {
                    Err(RecvTimeoutError::Timeout) => {
                        engine.unload();
                        seen.clear();
                        dictagram::platform::trim_memory();
                        continue;
                    }
                    other => other.ok(),
                }
            } else {
                rx.recv().ok()
            };
            let Some(what) = got else { return };
            pending.take(what, &mut engine);
            continue;
        };
        // the folder may have been moved in Settings meanwhile
        engine.follow(tr::dir());
        match what {
            Ask::Final { from, to, text, how, reply } => {
                let _ = reply.send(engine.translate(from, &to, &text, &how));
                FINALS.fetch_sub(1, SeqCst);
            }
            Ask::Clip { from, to, text, how } => {
                let out = engine.translate(from, &to, &text, &how);
                shared.lock().unwrap().translated.clip = Some((from, to, text, out));
                notify();
            }
            Ask::Page { id, from, to, text, how } => {
                let serial = PAGE.load(SeqCst);
                let post = |out: Result<String, String>, done: bool| {
                    shared.lock().unwrap().translated.page = Some((id, out, done));
                    notify();
                };
                let lines: Vec<&str> = text.lines().collect();
                let mut out = String::new();
                let mut failed = false;
                let mut at = 0;
                while at < lines.len() && !failed {
                    if PAGE.load(SeqCst) != serial {
                        break;
                    }
                    // a finished dictation goes first; this starts again after it
                    if FINALS.load(SeqCst) > 0 {
                        pending.page = Some(Ask::Page { id, from, to: to.clone(), text: text.clone(), how: how.clone() });
                        break;
                    }
                    let line = lines[at];
                    at += 1;
                    if !line.trim().is_empty() {
                        match engine.translate(from.unwrap_or_else(|| tr::guess(line)), &to, line, &how) {
                            Ok(piece) => out.push_str(&piece),
                            Err(e) => {
                                failed = true;
                                post(Err(e), true);
                                continue;
                            }
                        }
                    }
                    if at < lines.len() {
                        out.push('\n');
                        post(Ok(out.clone()), false);
                    }
                }
                if !failed && at == lines.len() && PAGE.load(SeqCst) == serial && pending.page.is_none() {
                    post(Ok(out), true);
                }
            }
            Ask::Live { id, spoken, text, to, how } => {
                let serial = LIVE.load(SeqCst);
                // a sentence being translated is finished even if newer words arrive, or speaking
                // without a pause would never show anything; only the finished dictation cuts in
                let stale = || FINALS.load(SeqCst) > 0;
                let Some(target) = tr::known(&to) else { continue };
                if seen.len() > 400 {
                    seen.clear();
                }
                let dir = tr::dir();
                let mut out = String::new();
                let mut any = false;
                for part in tr::sentences(&text) {
                    let sentence = part.trim();
                    if sentence.is_empty() {
                        continue;
                    }
                    let from = tr::of_sentence(sentence, spoken);
                    let key = (from, to.clone(), how.tone, sentence.to_string());
                    let piece = match seen.get(&key) {
                        Some(known) => known.clone(),
                        // what is already in the target language, or cannot be translated, stays
                        None if from == target || !tr::has(&dir, from) => sentence.to_string(),
                        None => match engine.preview(from, &to, sentence, &how, &stale) {
                            Some(piece) => {
                                // the last one may still grow: only finished sentences are kept
                                if sentence.ends_with(['.', '!', '?', '\u{61f}', '\u{3002}', '\u{ff1f}', '\u{ff01}']) {
                                    seen.insert(key, piece.clone());
                                }
                                piece
                            }
                            None => break,
                        },
                    };
                    any |= from != target;
                    if !out.is_empty() && !out.ends_with('\n') {
                        out.push(' ');
                    }
                    out.push_str(&piece);
                    if part.ends_with('\n') {
                        out.push('\n');
                    }
                    // words already in the target language need no second copy of themselves
                    if any {
                        shared.lock().unwrap().translated.live = (id, out.clone());
                        notify();
                    }
                    if LIVE.load(SeqCst) != serial || stale() {
                        break;
                    }
                }
            }
            Ask::Unload => engine.unload(),
        }
    }
}
