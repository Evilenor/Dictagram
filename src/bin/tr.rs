//! `dictagram-cli translate`: text, subtitles and text files into another language, offline.
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use dictagram::json::quote;
use dictagram::translate::{self, Engine, How};
use dictagram::download;

use super::{Fail, app_file, setting};

pub struct Job {
    pub files: Vec<PathBuf>,
    pub text: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub quality: String,
    pub tone: String,
    pub both: bool,
    pub out: Option<PathBuf>,
    pub names: Vec<String>,
}

impl Default for Job {
    fn default() -> Job {
        Job { files: Vec::new(), text: None, from: None, to: None, quality: "best".into(), tone: String::new(), both: false, out: None, names: Vec::new() }
    }
}

pub struct Out {
    /// The file it came from; none for plain text.
    pub file: Option<PathBuf>,
    pub from: &'static str,
    /// The translated text, or the file it was written to.
    pub result: Result<(String, Option<PathBuf>), String>,
}

fn code(given: &str) -> Result<&'static str, Fail> {
    translate::known(given).ok_or_else(|| Fail::Usage(format!("there is no translation for '{given}', see: dictagram-cli translate --languages")))
}

/// The languages whose translation files are here, and all there are.
pub fn languages() -> (Vec<&'static str>, Vec<&'static str>) {
    (translate::installed(&translate::dir()), translate::languages().collect())
}

/// Downloads what `codes` still lack, telling `step` the part done of the whole; false stops it.
pub fn get(codes: &[String], step: &mut dyn FnMut(f32) -> bool) -> Result<(), Fail> {
    let dir = translate::dir();
    let codes = codes.iter().map(|c| code(c)).collect::<Result<Vec<_>, _>>()?;
    let mut files: Vec<translate::Pack> = Vec::new();
    for f in codes.iter().flat_map(|c| translate::lacking(&dir, c)) {
        if !files.iter().any(|x| x.0 == f.0) {
            files.push(f);
        }
    }
    let total: f32 = files.iter().map(|f| f.1 as f32).sum();
    let (stop, mut before) = (AtomicBool::new(false), 0.0);
    let step = RefCell::new(step);
    for f in files {
        download::fetch_from(&download::TRANSLATE_SOURCES, &dir, f, &stop, &|news| {
            if let download::News::Have(done) = news {
                if !(step.borrow_mut())((before + done as f32) / total) {
                    stop.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
        })?;
        before += f.1 as f32;
    }
    Ok(())
}

/// Translates the text or each file. `step` hears the part done and stops it by answering false.
pub fn run(job: &Job, step: &mut dyn FnMut(f32) -> bool) -> Result<Vec<Out>, Fail> {
    let to = job.to.as_deref().ok_or_else(|| Fail::Usage("say the language to translate into with --to".into()))?;
    code(to)?;
    if job.files.is_empty() && job.text.is_none() {
        return Err(Fail::Usage("give a file (.srt, .vtt, .txt) or --text".into()));
    }
    let mut keep = translate::names(&app_file("words.txt"));
    keep.extend(job.names.iter().cloned());
    let settings = app_file("settings.txt");
    let tone = if job.tone.is_empty() { setting(&settings, "translate_tone") } else { job.tone.clone() };
    let address = translate::address(&setting(&settings, "translate_speaker"), &setting(&settings, "translate_listener"));
    let how = How { beam: translate::beam(&job.quality), tone: translate::tone(&tone) | address, keep };
    let mut engine = Engine::new(translate::dir());
    let mut done = Vec::new();
    if let Some(text) = &job.text {
        let from = source(job, text)?;
        let result = engine.translate(from, to, text, &how).map(|t| (t, None));
        done.push(Out { file: None, from, result });
    }
    let all = job.files.len() as f32;
    for (n, file) in job.files.iter().enumerate() {
        let made = translate::file(&mut engine, file, job.from.as_deref(), to, job.both, &how, job.out.as_deref(), &mut |part| step((n as f32 + part) / all));
        let from = made.as_ref().map_or_else(|_| job.from.as_deref().and_then(translate::known).unwrap_or("en"), |m| m.0);
        let result = made.map(|(_, written)| (String::new(), Some(written)));
        let stopped = result.as_ref().is_err_and(|e| e == "stopped");
        done.push(Out { file: Some(file.clone()), from, result });
        if stopped {
            break;
        }
    }
    Ok(done)
}

fn source(job: &Job, text: &str) -> Result<&'static str, Fail> {
    match job.from.as_deref() {
        Some(given) => code(given),
        None => Ok(translate::guess(text)),
    }
}

/// The results as one JSON object.
pub fn json(done: &[Out], to: &str) -> String {
    let rows: Vec<String> = done
        .iter()
        .map(|d| {
            let mut row = vec![format!("\"from\":{}", quote(d.from)), format!("\"to\":{}", quote(to))];
            if let Some(f) = &d.file {
                row.push(format!("\"file\":{}", quote(&f.display().to_string())));
            }
            match &d.result {
                Ok((_, Some(written))) => row.push(format!("\"ok\":true,\"written\":{}", quote(&written.display().to_string()))),
                Ok((text, None)) => row.push(format!("\"ok\":true,\"text\":{}", quote(text))),
                Err(why) => row.push(format!("\"ok\":false,\"error\":{}", quote(why))),
            }
            format!("{{{}}}", row.join(","))
        })
        .collect();
    format!("{{\"results\":[{}]}}", rows.join(","))
}
