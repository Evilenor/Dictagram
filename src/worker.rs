//! The one thread that owns the models: dictation and file transcription.
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use dictagram::asr::{Dictation, Engine, Kind, RATE, join};
use dictagram::{export, models_dir, transcribe_file};

pub enum Cmd {
    Start { forced: Option<String>, mixed: bool, phrases: Vec<String> },
    Audio(Vec<f32>),
    Stop(u64),
    Language(Option<String>),
    Cancel,
    Flush,
    File { path: PathBuf, forced: Option<String>, mixed: bool },
}

#[derive(Default)]
pub struct Shared {
    /// The accurate pass is running (the panel shimmers).
    pub polishing: bool,
    pub words: Vec<(String, Kind, bool)>,
    pub lang: String,
    pub result: Option<(u64, String)>,
    pub error: String,
    pub notice: Option<String>,
}

pub fn spawn(shared: Arc<Mutex<Shared>>, notify: impl Fn() + Send + 'static) -> Sender<Cmd> {
    let (tx, rx) = channel();
    std::thread::spawn(move || run(rx, shared, notify));
    tx
}

fn ready(engine: &mut Option<Engine>) -> Result<&mut Engine, String> {
    if engine.is_none() {
        *engine = Some(Engine::open(models_dir()).map_err(|_| "Models are missing. Open Settings and download a language.")?);
    }
    engine.as_mut().ok_or_else(|| "engine".into())
}

fn run(rx: Receiver<Cmd>, shared: Arc<Mutex<Shared>>, notify: impl Fn()) {
    let mut engine: Option<Engine> = None;
    let mut dictation: Option<Dictation> = None;
    let mut last = String::from("fa");
    let mut waiting: Option<Cmd> = None;
    loop {
        let Some(cmd) = waiting.take().or_else(|| rx.recv().ok()) else { return };
        let outcome: Result<(), String> = (|| {
            match cmd {
                Cmd::Start { forced, mixed, phrases } => {
                    let e = ready(&mut engine)?;
                    e.mixed = mixed;
                    e.phrases = phrases;
                    let d = Dictation::start(e, forced.as_deref(), &last)?;
                    let mut s = shared.lock().unwrap();
                    s.words.clear();
                    s.lang = d.lang.clone();
                    drop(s);
                    dictation = Some(d);
                }
                Cmd::Audio(mut chunk) => {
                    // catch up in one go if the last pass took a while
                    while chunk.len() < RATE * 2 {
                        match rx.try_recv() {
                            Ok(Cmd::Audio(more)) => chunk.extend(more),
                            Ok(other) => {
                                waiting = Some(other);
                                break;
                            }
                            Err(_) => break,
                        }
                    }
                    if let (Some(d), Some(e)) = (dictation.as_mut(), engine.as_mut()) {
                        d.push(e, &chunk)?;
                        let mut s = shared.lock().unwrap();
                        s.words = d.words();
                        s.lang = d.lang.clone();
                    }
                }
                Cmd::Stop(id) => {
                    let mut text = String::new();
                    if let (Some(d), Some(e)) = (dictation.take(), engine.as_mut()) {
                        let (lang, words) = d.finish(e)?;
                        last = lang;
                        text = join(&words);
                    }
                    shared.lock().unwrap().result = Some((id, text));
                }
                Cmd::Flush => {
                    if let (Some(d), Some(e)) = (dictation.as_mut(), engine.as_mut()) {
                        d.flush(e)?;
                        shared.lock().unwrap().words = d.words();
                    }
                    shared.lock().unwrap().polishing = false;
                }
                Cmd::Cancel => dictation = None,
                Cmd::Language(forced) => {
                    if let (Some(d), Some(e)) = (dictation.as_mut(), engine.as_mut()) {
                        d.set_forced(e, forced.as_deref())?;
                        let mut s = shared.lock().unwrap();
                        s.words = d.words();
                        s.lang = d.lang.clone();
                    }
                }
                Cmd::File { path, forced, mixed } => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let e = ready(&mut engine)?;
                    e.mixed = mixed;
                    let (_, words) = transcribe_file(e, &path, forced.as_deref())?;
                    export(&path, &words)?;
                    shared.lock().unwrap().notice = Some(format!("{name}: saved .txt, .srt and .lrc next to it"));
                }
            }
            Ok(())
        })();
        if let Err(e) = outcome {
            dictation = None;
            shared.lock().unwrap().error = e;
        }
        notify();
    }
}
