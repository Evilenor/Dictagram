pub mod asr;
pub mod subs;
pub mod wav;

use std::path::{Path, PathBuf};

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
    let audio = wav::load(path)?;
    let mut lang = match forced {
        Some(l) => l.to_string(),
        None => e.guess(&audio)?,
    };
    let mut words: Vec<tinyasr::Word> = Vec::new();
    let mut heard_to = 0;
    for (a, b) in e.stretches(&audio, true) {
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
    let all = [("srt", subs::srt(&cues)), ("vtt", subs::vtt(&cues)), ("txt", asr::join(words)), ("lrc", subs::lrc(&cues)), ("json", subs::json(&cues))];
    let mut files: Vec<_> = all.into_iter().filter(|f| formats.split(',').any(|x| x == f.0)).collect();
    if files.is_empty() {
        files.push(("srt", subs::srt(&cues)));
    }
    let mut written = Vec::new();
    for (ext, text) in files {
        // never overwrite a file that is already there (your own lyrics or subtitles)
        let mut out = path.with_extension(ext);
        if out.exists() {
            out = path.with_extension(format!("dictagram.{ext}"));
        }
        let text = if ext == "srt" { format!("\u{feff}{}", text.replace('\n', "\r\n")) } else { text };
        std::fs::write(&out, text).map_err(|e| format!("{}: {e}", out.display()))?;
        written.push(out);
    }
    Ok(written)
}
