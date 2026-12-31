//! `dictagram-cli translate`: text, subtitles and text files into another language, offline.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use dictagram::asr::language_name;
use dictagram::json::quote;
use dictagram::translate::{self, Engine, How};
use dictagram::{download, write_new};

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

/// Downloads what `codes` still lack, telling `step` the part done of the whole.
pub fn get(codes: &[String], step: &mut dyn FnMut(f32)) -> Result<(), Fail> {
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
                (step.borrow_mut())((before + done as f32) / total);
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
    let tone = if job.tone.is_empty() { setting(&app_file("settings.txt"), "tone") } else { job.tone.clone() };
    let how = How { beam: translate::beam(&job.quality), tone: translate::tone(&tone), keep };
    let mut engine = Engine::new(translate::dir());
    let mut done = Vec::new();
    if let Some(text) = &job.text {
        let from = source(job, text)?;
        let result = engine.translate(from, to, text, &how).map(|t| (t, None));
        done.push(Out { file: None, from, result });
    }
    let all = job.files.len() as f32;
    for (n, file) in job.files.iter().enumerate() {
        let mut from = "en";
        let result = one(&mut engine, job, file, to, &how, &mut from, &mut |part| step((n as f32 + part) / all));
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

fn one(engine: &mut Engine, job: &Job, file: &Path, to: &str, how: &How, from: &mut &'static str, step: &mut dyn FnMut(f32) -> bool) -> Result<(String, Option<PathBuf>), String> {
    let kind = file.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if !["srt", "vtt", "txt"].contains(&kind.as_str()) {
        return Err("only .srt, .vtt and .txt files are translated; transcribe audio and video first".into());
    }
    let bytes = std::fs::read(file).map_err(|e| format!("cannot be read: {e}"))?;
    let text = String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".to_string())?;
    let text = text.trim_start_matches('\u{feff}');
    let cues = (kind != "txt").then(|| translate::read_subtitles(text));
    if cues.as_ref().is_some_and(Vec::is_empty) {
        return Err("there are no subtitle lines in it".into());
    }
    let spoken = match &cues {
        Some(cues) => cues.iter().flat_map(|c| c.lines.iter()).take(200).cloned().collect::<Vec<_>>().join(" "),
        None => text.to_string(),
    };
    *from = source(job, &spoken).map_err(|e| match e {
        Fail::Usage(t) | Fail::Run(t) => t,
    })?;
    let from = *from;
    if translate::known(from) == translate::known(to) {
        return Err(format!("it is already {}; say --from if that is wrong", language_name(from)));
    }
    // talk.fa.srt becomes talk.en.srt, never talk.fa.en.srt
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = stem.strip_suffix(&format!(".{from}")).unwrap_or(&stem);
    let dir = match &job.out {
        Some(dir) => {
            std::fs::create_dir_all(dir).map_err(|e| format!("cannot write to {}: {e}", dir.display()))?;
            dir.clone()
        }
        None => file.parent().map(Path::to_path_buf).unwrap_or_default(),
    };
    let written = match cues {
        Some(cues) => {
            let cues = translate::cues(&cues, job.both, &mut |line| engine.translate(from, to, line, how), &mut |done, all| step(done as f32 / all.max(1) as f32))?;
            write_new(&dir.join(format!("{stem}.{to}.{kind}")), &cues, &kind, None)?.remove(0)
        }
        None => {
            // line by line, so a long file shows how far it is and keeps its lines
            let lines: Vec<&str> = text.lines().collect();
            let mut out = String::new();
            for (i, line) in lines.iter().enumerate() {
                if !step(i as f32 / lines.len() as f32) {
                    return Err("stopped".into());
                }
                if !line.trim().is_empty() {
                    out.push_str(&engine.translate(from, to, line, how)?);
                }
                out.push('\n');
            }
            let mut target = dir.join(format!("{stem}.{to}.txt"));
            let mut n = 1;
            while target.exists() {
                target = dir.join(format!("{stem}.{to}.dictagram{n}.txt"));
                n += 1;
            }
            std::fs::write(&target, out).map_err(|e| format!("{}: {e}", target.display()))?;
            target
        }
    };
    Ok((String::new(), Some(written)))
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
