pub mod asr;
pub mod subs;
pub mod wav;

use std::path::{Path, PathBuf};

pub use tinyasr::Word;

/// Where the folder the user chose for the models is written down.
pub fn models_choice() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_else(|| ".".into())).join("Dictagram").join("models_path.txt")
}

/// DICTAGRAM_MODELS, else the folder chosen in Settings, else models/ next to the program
/// (portable), else %LOCALAPPDATA%\Dictagram\models.
pub fn models_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("DICTAGRAM_MODELS") {
        return d.into();
    }
    let chosen = std::fs::read_to_string(models_choice()).ok().map(|t| PathBuf::from(t.trim()));
    if let Some(d) = chosen.filter(|d| d.is_dir()) {
        return d;
    }
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("models")));
    if let Some(d) = beside.filter(|d| d.is_dir()) {
        return d;
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("Dictagram").join("models")
}

/// Transcribes an audio file: cut at its pauses, each stretch gets its own language and the
/// accurate pass, about fifteen times faster than replaying it as live speech. `step` is told how
/// far it is and the words so far, and answers whether to go on.
pub fn transcribe_file(e: &mut asr::Engine, path: &Path, forced: Option<&str>, step: &mut dyn FnMut(f32, &[tinyasr::Word]) -> bool) -> Result<(String, Vec<tinyasr::Word>), String> {
    transcribe(e, &wav::load(path)?, forced, "", step)
}

/// `transcribe_file` for sound already in memory at 16 kHz mono. `hint` is the language the
/// sound before this piece was in ("" to find out).
pub fn transcribe(e: &mut asr::Engine, audio: &[f32], forced: Option<&str>, hint: &str, step: &mut dyn FnMut(f32, &[tinyasr::Word]) -> bool) -> Result<(String, Vec<tinyasr::Word>), String> {
    let mut lang = match forced {
        Some(l) => l.to_string(),
        None if !hint.is_empty() => hint.to_string(),
        None => e.guess(audio)?,
    };
    let mut words: Vec<tinyasr::Word> = Vec::new();
    let mut heard_to = 0;
    for (a, b) in e.stretches(audio, true) {
        if !step(a as f32 / audio.len() as f32, &words) {
            return Err("stopped".into());
        }
        if forced.is_some_and(|l| e.foreign(&audio[a..b], l)) {
            continue;
        }
        let (now, mut found) = e.sentence(&audio[a..b], &lang, forced.is_some(), false)?;
        lang = now;
        let offset = a as f32 / asr::RATE as f32;
        for w in &mut found {
            w.start += offset;
            w.end += offset;
        }
        // a real pause starts a new line
        if let (Some(first), true) = (found.first_mut(), !words.is_empty() && a - heard_to >= asr::RATE * 3 / 2) {
            first.text.insert(0, '\n');
        }
        words.append(&mut found);
        heard_to = b;
    }
    Ok((lang, words))
}

pub const VIDEO: [&str; 12] = ["mp4", "mkv", "mov", "webm", "avi", "m4v", "wmv", "flv", "ts", "mpg", "mpeg", "3gp"];

/// Writes the transcript and subtitles beside the file (lyrics too for audio), and says where.
pub fn export(path: &Path, words: &[tinyasr::Word], style: subs::Style, formats: &str) -> Result<Vec<PathBuf>, String> {
    let cues = subs::cues(words, style);
    if cues.is_empty() {
        return Err("No speech was found in this file".into());
    }
    let mut files: Vec<_> = ["srt", "vtt", "txt", "lrc", "json"].into_iter().filter(|k| formats.split(',').any(|x| x == *k)).collect();
    if files.is_empty() {
        files.push("srt");
    }
    let mut written = Vec::new();
    for ext in files {
        // never overwrite a file that is already there (your own lyrics or subtitles)
        let mut out = path.with_extension(ext);
        let mut n = 1;
        while out.exists() {
            out = path.with_extension(if n == 1 { format!("dictagram.{ext}") } else { format!("dictagram{n}.{ext}") });
            n += 1;
        }
        let text = if ext == "txt" { asr::join(words) } else { dressed(ext, &cues) };
        std::fs::write(&out, text).map_err(|e| format!("{}: {e}", out.display()))?;
        written.push(out);
    }
    Ok(written)
}

/// The text of one output format: "srt", "vtt", "txt", "lrc" or "json".
pub fn render(ext: &str, words: &[tinyasr::Word], style: subs::Style) -> String {
    if ext == "txt" { asr::join(words) } else { dressed(ext, &subs::cues(words, style)) }
}

pub fn dressed(ext: &str, cues: &[subs::Cue]) -> String {
    match ext {
        "vtt" => subs::vtt(cues),
        "lrc" => subs::lrc(cues),
        "json" => subs::json(cues),
        // a line break after each finished sentence, else a space
        "txt" => cues.iter().map(|c| { let t = c.text(); let end = if t.ends_with(['.', '!', '?', '\u{61f}', '\u{3002}']) { '\n' } else { ' ' }; format!("{t}{end}") }).collect(),
        _ => format!("\u{feff}{}", subs::srt(cues).replace('\n', "\r\n")),
    }
}

/// Edited lines, written over the files a job made, or beside them as the next free version.
pub fn rewrite(files: &[PathBuf], cues: &[subs::Cue], copy: bool) -> Result<Vec<PathBuf>, String> {
    let ext = |p: &PathBuf| p.extension().map_or_else(String::new, |x| x.to_string_lossy().into_owned());
    let version = |n: u32| files.iter().map(|p| p.with_extension(format!("v{n}.{}", ext(p)))).collect::<Vec<_>>();
    let out = if copy { (2..).map(version).find(|v| v.iter().all(|p| !p.exists())).unwrap_or_default() } else { files.to_vec() };
    for p in &out {
        std::fs::write(p, dressed(&ext(p), cues)).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    Ok(out)
}

#[cfg(test)]
mod edits {
    #[test]
    fn export_never_writes_over_an_earlier_one() {
        let dir = std::env::temp_dir().join(format!("dictagram-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let words = [tinyasr::Word { text: "hello".into(), start: 0.0, end: 1.0, join: false }];
        let run = || super::export(&dir.join("a.wav"), &words, super::subs::Style::Standard, "srt").unwrap().remove(0);
        let (first, second) = (run(), run());
        std::fs::write(&second, "edited by hand").unwrap();
        let third = run();
        assert!(first != second && second != third && first != third);
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "edited by hand");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn apply_and_new_version() {
        let dir = std::env::temp_dir().join(format!("dictagram-edit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.srt");
        let cue = |t: &str| vec![super::subs::Cue { start: 1.0, end: 2.0, lines: vec![t.into()] }];
        super::rewrite(std::slice::from_ref(&file), &cue("old"), false).unwrap();
        let copy = super::rewrite(std::slice::from_ref(&file), &cue("new"), true).unwrap();
        assert!(copy[0].ends_with("a.v2.srt"));
        assert!(std::fs::read_to_string(&file).unwrap().contains("old"));
        assert!(std::fs::read_to_string(&copy[0]).unwrap().contains("00:00:01,000 --> 00:00:02,000\r\nnew"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
