//! File transcription on its own thread and engine: it never blocks dictation and steps aside while you speak.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dictagram::asr::{Engine, Kind, join};
use dictagram::subs::{self, Style};
use dictagram::{export, models_dir, transcribe_file};

use crate::worker::Shared;

pub static DICTATING: AtomicBool = AtomicBool::new(false);
pub static STOP: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum JobState { Running, Waiting, Done, Stopped, Failed }

#[derive(Clone)]
pub struct Job {
    pub path: PathBuf,
    pub progress: f32,
    pub text: String,
    pub state: JobState,
    pub error: String,
    /// The subtitles as written: when each starts, and its text.
    pub cues: Vec<(f32, String)>,
    /// The kinds of file saved, as ".srt .vtt".
    pub saved: String,
}

pub struct Request { pub path: PathBuf, pub forced: Option<String>, pub mixed: bool, pub style: Style, pub only: Vec<String>, pub formats: String }

pub fn plain(words: &[(String, Kind, bool)]) -> String {
    let mut s = String::new();
    for (t, _, joined) in words {
        if !s.is_empty() && !joined && !s.ends_with('\n') && !t.starts_with('\n') {
            s.push(' ');
        }
        s.push_str(t);
    }
    s
}

pub fn spawn(shared: Arc<Mutex<Shared>>, notify: impl Fn() + Send + 'static) -> Sender<Request> {
    let (tx, rx) = channel::<Request>();
    std::thread::spawn(move || {
        let mut engine: Option<Engine> = None;
        loop {
            let r = match rx.recv_timeout(Duration::from_secs(10)) {
                Ok(r) => r,
                Err(RecvTimeoutError::Timeout) => {
                    if engine.take().is_some() {
                    crate::sys::trim_memory(); // give the model memory back
                }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };
            STOP.store(false, SeqCst);
            let set = |f: &dyn Fn(&mut Job)| {
                if let Some(j) = shared.lock().unwrap().job.as_mut() {
                    f(j);
                }
                notify();
            };
            {
                let mut s = shared.lock().unwrap();
                if let Some(i) = s.queue.iter().position(|p| *p == r.path) {
                    s.queue.remove(i);
                }
                s.job = Some(Job { path: r.path.clone(), progress: 0.0, text: String::new(), state: JobState::Running, error: String::new(), cues: Vec::new(), saved: String::new() });
            }
            notify();
            let out = (|| -> Result<(String, Vec<(f32, String)>, String), String> {
                if engine.is_none() {
                    engine = Some(Engine::open(models_dir())?);
                }
                let e = engine.as_mut().ok_or("engine")?;
                (e.mixed, e.only) = (r.mixed, if r.only.is_empty() { crate::sys::languages() } else { r.only.clone() });
                (e.phrases, e.rules) = crate::sys::phrases();
                let (_, words) = transcribe_file(e, &r.path, r.forced.as_deref(), &mut |p, words| {
                    let text = join(words);
                    if DICTATING.load(SeqCst) {
                        set(&|j| (j.progress, j.state, j.text) = (p, JobState::Waiting, text.clone()));
                        while DICTATING.load(SeqCst) && !STOP.load(SeqCst) {
                            std::thread::sleep(Duration::from_millis(40));
                        }
                    }
                    set(&|j| (j.progress, j.state, j.text) = (p, JobState::Running, text.clone()));
                    !STOP.load(SeqCst)
                })?;
                let written = export(&r.path, &words, r.style, &r.formats)?;
                let saved: Vec<String> = written.iter().filter_map(|p| p.extension()).map(|x| format!(".{}", x.to_string_lossy())).collect();
                let cues = subs::cues(&words, r.style).iter().map(|c| (c.start, c.text())).collect();
                Ok((join(&words), cues, saved.join(" ")))
            })();
            match out {
                Ok((text, cues, saved)) => {
                    let name = r.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    shared.lock().unwrap().notice = Some(format!("{name}: saved {saved} next to it"));
                    set(&|j| {
                        (j.progress, j.state, j.text) = (1.0, JobState::Done, text.clone());
                        (j.cues, j.saved) = (cues.clone(), saved.clone());
                    });
                }
                Err(_) if STOP.load(SeqCst) => set(&|j| j.state = JobState::Stopped),
                Err(e) => set(&|j| (j.state, j.error) = (JobState::Failed, e.clone())),
            }
        }
    });
    tx
}

/// `--selftest audio report`: priority and cancel, without a window.
pub fn selftest(audio: PathBuf, report: PathBuf) {
    let shared = Arc::new(Mutex::new(Shared::default()));
    let tx = spawn(shared.clone(), || {});
    let get = || shared.lock().unwrap().job.as_ref().map(|j| (j.state, j.progress, j.text.len(), j.error.clone()));
    let send = || drop(tx.send(Request { path: audio.clone(), forced: Some("en".into()), mixed: false, style: Style::Standard, only: Vec::new(), formats: "srt".into() }));
    let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
    let finish = || {
        for _ in 0..600 {
            wait(100);
            if matches!(get(), Some((JobState::Done | JobState::Failed | JobState::Stopped, ..))) { break; }
        }
    };
    let mb = || crate::sys::private_mb();
    let before = mb();
    DICTATING.store(true, SeqCst);
    send();
    wait(3000);
    let mut log = format!("while dictating: {:?}\n", get());
    DICTATING.store(false, SeqCst);
    finish();
    log += &format!("after release: {:?}\n", get());
    let loaded = mb();
    wait(14_000);
    log += &format!("memory MB: start {before}, models loaded {loaded}, after idle {}\n", mb());
    DICTATING.store(true, SeqCst);
    send();
    wait(1500);
    STOP.store(true, SeqCst);
    finish();
    log += &format!("stop while waiting: {:?}\n", get());
    let _ = std::fs::write(report, log);
}
