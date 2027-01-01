//! File transcription on its own thread and engine: it never blocks dictation and steps aside while you speak.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dictagram::asr::{Engine, Kind, join, language_name};
use dictagram::subs::{self, Style};
use dictagram::translate as tr;
use dictagram::{export, models_dir, transcribe_file, write_new};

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
    /// Where they were saved.
    pub folder: PathBuf,
    /// When each line ends, and the files written, for saving edited lines.
    pub ends: Vec<f32>,
    pub files: Vec<PathBuf>,
    /// 0 as saved, 1 edited, 2 edited and kept only as a new version.
    pub dirty: u8,
    /// The language being translated into, while that runs.
    pub translating: String,
    /// What the translation did, said after the file is done.
    pub note: String,
    /// The translated lines with their times, and their language.
    pub other: Vec<(f32, String)>,
    pub other_name: String,
    /// The translation's line ends, the spoken lines kept under each one, and its files.
    pub other_ends: Vec<f32>,
    pub other_under: Vec<Vec<String>>,
    pub other_files: Vec<PathBuf>,
    /// Edits the files do not hold yet: [what was said, its translation].
    pub changed: [bool; 2],
}

impl Job {
    /// Whether the translated lines are the ones on screen.
    pub fn second(&self) -> bool {
        !self.other.is_empty() && crate::settings::SECOND.load(SeqCst)
    }

    pub fn shown(&self) -> &[(f32, String)] {
        if self.second() { &self.other } else { &self.cues }
    }

    pub fn set(&mut self, line: usize, text: String) {
        let second = self.second();
        let lines = if second { &mut self.other } else { &mut self.cues };
        let Some(c) = lines.get_mut(line).filter(|c| c.1 != text) else { return };
        c.1 = text;
        self.changed[second as usize] = true;
        self.dirty = 1;
        if !second {
            // "Copy text" gives the corrected words
            self.text = self.cues.iter().filter(|c| !c.1.is_empty()).map(|c| c.1.as_str()).collect::<Vec<_>>().join(" ");
        }
    }

    pub fn save(&mut self, copy: bool) -> Result<String, String> {
        let mut out = Vec::new();
        if self.changed[0] {
            let cues: Vec<_> = self.cues.iter().zip(&self.ends).filter(|(c, _)| !c.1.is_empty()).map(|((start, text), end)| dictagram::subs::Cue { start: *start, end: *end, lines: vec![text.clone()] }).collect();
            out.extend(dictagram::rewrite(&self.files, &cues, copy)?);
        }
        if self.changed[1] {
            let lines = self.other.iter().zip(&self.other_ends).zip(&self.other_under);
            let cues: Vec<_> = lines.filter(|((c, _), _)| !c.1.is_empty()).map(|(((start, text), end), under)| {
                let mut lines = tr::wrapped(text);
                lines.extend(under.iter().cloned());
                dictagram::subs::Cue { start: *start, end: *end, lines }
            }).collect();
            out.extend(dictagram::rewrite(&self.other_files, &cues, copy)?);
        }
        self.dirty = if copy { 2 } else { 0 };
        if !copy {
            self.changed = [false; 2];
        }
        let names: Vec<_> = out.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy()).collect();
        Ok(if names.is_empty() { "Nothing was changed".into() } else { format!("Saved {}", names.join(", ")) })
    }
}

/// Also write the result in this language; `both` keeps the original line under each one.
pub struct Translate { pub to: String, pub both: bool, pub how: tr::How }

pub struct Request { pub path: PathBuf, pub forced: Option<String>, pub mixed: bool, pub style: Style, pub only: Vec<String>, pub formats: String, pub out: Option<PathBuf>, pub translate: Option<Translate> }

/// The spoken lines inside a translated line's time, as they are written under it.
fn under(source: &[subs::Cue], start: f32, end: f32) -> Vec<String> {
    let said = source.iter().filter(|c| c.start >= start - 0.001 && c.start < end - 0.001).map(subs::Cue::text).collect::<Vec<_>>().join(" ");
    if said.is_empty() { Vec::new() } else { tr::wrapped(&said) }
}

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
                    dictagram::platform::trim_memory(); // give the model memory back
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
                // taken off the list while it waited
                let Some(i) = s.queue.iter().position(|p| *p == r.path) else { continue };
                s.queue.remove(i);
                let folder = r.out.clone().unwrap_or_else(|| r.path.parent().map(PathBuf::from).unwrap_or_default());
                // edits nobody saved are kept beside the files before the next file takes over
                if let Some(old) = s.job.as_mut().filter(|j| j.dirty == 1) {
                    let _ = old.save(true);
                }
                s.job = Some(Job { folder, path: r.path.clone(), progress: 0.0, text: String::new(), state: JobState::Running, error: String::new(), cues: Vec::new(), saved: String::new(), ends: Vec::new(), files: Vec::new(), dirty: 0, translating: String::new(), note: String::new(), other: Vec::new(), other_name: String::new(), other_ends: Vec::new(), other_under: Vec::new(), other_files: Vec::new(), changed: [false; 2] });
            }
            notify();
            // a panic fails this file only: without this the thread died and no later file ever ran
            // a line of the translation is done: step aside while the person speaks, stop when asked
            let step = |p: f32| {
                if DICTATING.load(SeqCst) {
                    set(&|j| j.state = JobState::Waiting);
                    while DICTATING.load(SeqCst) && !STOP.load(SeqCst) {
                        std::thread::sleep(Duration::from_millis(40));
                    }
                }
                set(&|j| (j.progress, j.state) = (p, JobState::Running));
                !STOP.load(SeqCst)
            };
            let out = catch_unwind(AssertUnwindSafe(|| -> Result<(String, Vec<(f32, String)>, String), String> {
                let kind = r.path.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                // subtitles and text are translated as they are; there is nothing to listen to
                if tr::TEXTS.contains(&kind.as_str()) {
                    let t = r.translate.as_ref().ok_or("Choose a language under Translate to, then press Redo")?;
                    let _awake = dictagram::platform::Awake::default();
                    let name = language_name(tr::known(&t.to).unwrap_or("en")).to_string();
                    set(&|j| j.translating = name.clone());
                    let mut translator = tr::Engine::new(tr::dir());
                    let (_, written) = tr::file(&mut translator, &r.path, None, &t.to, t.both, &t.how, r.out.as_deref(), &mut |p| step(p))?;
                    let folder = written.parent().map(PathBuf::from).unwrap_or_default();
                    set(&|j| j.folder = folder.clone());
                    let file = written.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    return Ok((std::fs::read_to_string(&written).unwrap_or_default().trim_start_matches('\u{feff}').to_string(), Vec::new(), file));
                }
                if engine.is_none() {
                    let mut new = Engine::open(models_dir())?;
                    new.prefer(&dictagram::platform::keyboard_languages());
                    engine = Some(new);
                }
                let e = engine.as_mut().ok_or("engine")?;
                (e.mixed, e.only) = (r.mixed, if r.only.is_empty() { crate::config::languages() } else { r.only.clone() });
                let _awake = dictagram::platform::Awake::default();
                (e.phrases, e.rules) = crate::config::phrases();
                e.set_paragraphs(crate::config::Config::load().paragraphs);
                let (lang, words) = transcribe_file(e, &r.path, r.forced.as_deref(), &mut |p, words| {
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
                let target = match &r.out {
                    Some(dir) => {
                        std::fs::create_dir_all(dir).map_err(|e| format!("Cannot write to {}: {e}", dir.display()))?;
                        dir.join(r.path.file_name().ok_or("The file has no name")?)
                    }
                    None => r.path.clone(),
                };
                let written = export(&target, &words, r.style, &r.formats)?;
                let saved: Vec<String> = written.iter().filter_map(|p| p.extension()).map(|x| format!(".{}", x.to_string_lossy())).collect();
                let cues = subs::cues(&words, r.style).iter().map(|c| (c.start, c.text())).collect();
                let ends: Vec<f32> = subs::cues(&words, r.style).iter().map(|c| c.end).collect();
                set(&|j| (j.ends, j.files) = (ends.clone(), written.clone()));
                if let Some(t) = &r.translate {
                    // the transcript is saved already: a translation that fails or is stopped says so
                    // and takes nothing with it
                    let name = language_name(tr::known(&t.to).unwrap_or("en")).to_string();
                    set(&|j| (j.translating, j.progress) = (name.clone(), 0.0));
                    let main = tr::of_sentence(&join(&words), tr::known(&lang).filter(|_| !lang.contains('-')));
                    let target_code = tr::known(&t.to);
                    // whole sentences translate far better than the few words of a vertical video
                    let source = subs::cues(&words, Style::Standard);
                    // each sentence is read in its own language
                    let heard = |line: &str| tr::of_sentence(line, Some(main));
                    let note = if source.iter().all(|c| Some(heard(&c.text())) == target_code) {
                        format!(". It is already {name}, so nothing was translated")
                    } else {
                        let dir = tr::dir();
                        let mut translator = tr::Engine::new(dir.clone());
                        // languages met on the way that cannot be translated from: their lines stay
                        let mut kept = std::collections::BTreeSet::new();
                        // with both, every translation stays on its line's own time
                        let most = if t.both { 0 } else { r.style.translated_columns(&t.to) };
                        let made = tr::cues(&source, false, most, &mut |line| {
                            let from = heard(line);
                            if from != main && Some(from) != target_code && !tr::has(&dir, from) {
                                kept.insert(language_name(from).to_string());
                                return Ok(line.to_string());
                            }
                            translator.translate(from, &t.to, line, &t.how)
                        }, &mut |done, all| step(done as f32 / all.max(1) as f32))
                            .and_then(|mut lines| {
                                let shown: Vec<(f32, String)> = lines.iter().map(|c| (c.start, c.lines.join(" "))).collect();
                                let ends: Vec<f32> = lines.iter().map(|c| c.end).collect();
                                let under: Vec<Vec<String>> = lines.iter().map(|c| if t.both { under(&source, c.start, c.end) } else { Vec::new() }).collect();
                                for (c, said) in lines.iter_mut().zip(&under) {
                                    c.lines.extend(said.iter().cloned());
                                }
                                let stem = target.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                                let dir = target.parent().map(PathBuf::from).unwrap_or_default();
                                let files = write_new(&dir.join(format!("{stem}.{}.srt", t.to)), &lines, &r.formats, None)?;
                                set(&|j| {
                                    (j.other, j.other_name) = (shown.clone(), name.clone());
                                    (j.other_ends, j.other_under, j.other_files) = (ends.clone(), under.clone(), files.clone());
                                });
                                Ok(files)
                            });
                        match made {
                            Ok(files) => {
                                let names = files.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect::<Vec<_>>().join(", ");
                                let left = if kept.is_empty() { String::new() } else { format!(". Lines in {} stayed as spoken: add it under Languages, Translation", kept.iter().cloned().collect::<Vec<_>>().join(", ")) };
                                format!(", and the {name} translation as {names}{left}")
                            }
                            Err(e) if e == "stopped" => ". The translation was stopped".into(),
                            Err(e) => format!(". Not translated: {e}"),
                        }
                    };
                    set(&|j| j.note = note.clone());
                }
                Ok((join(&words), cues, saved.join(" ")))
            }))
            .unwrap_or_else(|_| {
                engine = None; // the next file loads the models afresh
                Err("This file could not be transcribed: the recognizer stopped unexpectedly".into())
            });
            match out {
                Ok((text, cues, saved)) => {
                    let name = r.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let place = r.out.as_ref().map_or_else(|| "next to it".to_string(), |d| format!("in {}", d.display()));
                    shared.lock().unwrap().notice = Some(format!("{name}: saved {saved} {place}"));
                    set(&|j| {
                        (j.progress, j.state, j.text) = (1.0, JobState::Done, text.clone());
                        (j.cues, j.saved) = (cues.clone(), saved.clone());
                        j.translating.clear();
                    });
                }
                Err(_) if STOP.load(SeqCst) => set(&|j| j.state = JobState::Stopped),
                Err(e) => {
                    #[cfg(feature = "uitest")]
                    crate::config::note("errors.txt", &format!("{e}\n"));
                    set(&|j| (j.state, j.error) = (JobState::Failed, e.clone()))
                }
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
    let send = || {
        shared.lock().unwrap().queue.push(audio.clone());
        drop(tx.send(Request { path: audio.clone(), forced: Some("en".into()), mixed: false, style: Style::Standard, only: Vec::new(), formats: "srt".into(), out: None, translate: None }));
    };
    let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
    let finish = || {
        for _ in 0..600 {
            wait(100);
            if matches!(get(), Some((JobState::Done | JobState::Failed | JobState::Stopped, ..))) { break; }
        }
    };
    let mb = || dictagram::platform::private_mb();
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

    // into a chosen folder, with a second file taken off the list before its turn
    STOP.store(false, SeqCst);
    let folder = std::env::temp_dir().join("dictagram-selftest");
    let _ = std::fs::remove_dir_all(&folder);
    let other = audio.with_file_name("taken-off.wav");
    DICTATING.store(true, SeqCst);
    for path in [&audio, &other] {
        shared.lock().unwrap().queue.push(path.clone());
        drop(tx.send(Request { path: path.clone(), forced: Some("en".into()), mixed: false, style: Style::Standard, only: Vec::new(), formats: "srt,txt".into(), out: Some(folder.clone()), translate: None }));
    }
    wait(1000);
    shared.lock().unwrap().queue.retain(|p| p != &other);
    DICTATING.store(false, SeqCst);
    finish();
    wait(1500);
    let mut made: Vec<String> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    made.sort();
    let s = shared.lock().unwrap();
    let job = s.job.as_ref().map(|j| (j.state, j.path == audio, j.folder == folder));
    log += &format!("chosen folder: {made:?} job(state, first file, folder) {job:?} left in queue {}\n", s.queue.len());
    let _ = std::fs::remove_dir_all(&folder);
    let _ = std::fs::write(report, log);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_translation_reaches_its_own_file() {
        let dir = std::env::temp_dir().join(format!("dictagram-edit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (said, into) = (dir.join("a.srt"), dir.join("a.en.srt"));
        std::fs::write(&said, "old").unwrap();
        std::fs::write(&into, "old").unwrap();
        let mut job = Job {
            folder: dir.clone(), path: dir.join("a.mp4"), progress: 1.0, text: "salam".into(), state: JobState::Done, error: String::new(),
            cues: vec![(0.0, "salam".into())], saved: ".srt".into(), ends: vec![1.0], files: vec![said.clone()], dirty: 0,
            translating: String::new(), note: String::new(), other: vec![(0.0, "Hi".into())], other_name: "English".into(),
            other_ends: vec![1.0], other_under: vec![vec!["salam".into()]], other_files: vec![into.clone()], changed: [false; 2],
        };
        let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap();
        crate::settings::SECOND.store(true, SeqCst);
        job.set(0, "Hello".into());
        job.save(true).unwrap();
        assert_eq!(read(&into), "old", "a new version leaves the file alone");
        let second = read(&dir.join("a.en.v2.srt"));
        assert!(second.contains("Hello") && second.contains("salam"), "the spoken line stays under it");
        job.save(false).unwrap();
        assert!(read(&into).contains("Hello"));
        assert_eq!(read(&said), "old", "what was said was not edited");
        crate::settings::SECOND.store(false, SeqCst);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window's whole path on a real recording: set DICTAGRAM_E2E to a media file and
    /// DICTAGRAM_E2E_OUT to a folder, then
    /// cargo test --release --bin Dictagram translated_subtitles -- --ignored --nocapture
    #[test]
    #[ignore]
    fn translated_subtitles() {
        let (Ok(audio), Ok(out)) = (std::env::var("DICTAGRAM_E2E"), std::env::var("DICTAGRAM_E2E_OUT")) else { return };
        let shared = Arc::new(Mutex::new(Shared::default()));
        let tx = spawn(shared.clone(), || {});
        let audio = PathBuf::from(audio);
        shared.lock().unwrap().queue.push(audio.clone());
        let how = tr::How { beam: 4, tone: 0, keep: Vec::new() };
        let translate = Some(Translate { to: "en".into(), both: false, how });
        tx.send(Request { path: audio, forced: None, mixed: false, style: Style::Standard, only: Vec::new(), formats: "srt".into(), out: Some(out.into()), translate }).unwrap();
        for _ in 0..12000 {
            std::thread::sleep(Duration::from_millis(100));
            let s = shared.lock().unwrap();
            let Some(j) = s.job.as_ref() else { continue };
            if matches!(j.state, JobState::Done | JobState::Failed | JobState::Stopped) {
                println!("done={} error={:?} note={:?}", j.state == JobState::Done, j.error, j.note);
                for c in &j.cues {
                    println!("SPOKEN {:6.2} {}", c.0, c.1);
                }
                for c in &j.other {
                    println!("OTHER  {:6.2} {}", c.0, c.1);
                }
                assert!(j.state == JobState::Done && !j.other.is_empty());
                return;
            }
        }
        panic!("not finished");
    }
}
