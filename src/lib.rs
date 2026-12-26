pub mod asr;
pub mod subs;
pub mod wav;

use std::path::{Path, PathBuf};

/// models/ next to the program (portable), else %LOCALAPPDATA%\Dictagram\models.
pub fn models_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("DICTAGRAM_MODELS") {
        return d.into();
    }
    let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("models")));
    if let Some(d) = beside.filter(|d| d.is_dir()) {
        return d;
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("Dictagram").join("models")
}

/// Transcribes an audio file the way live dictation hears it: sentence by sentence.
pub fn transcribe_file(e: &mut asr::Engine, path: &Path, forced: Option<&str>, step: &mut dyn FnMut(f32, &asr::Dictation) -> bool) -> Result<(String, Vec<tinyasr::Word>), String> {
    let audio = wav::load(path)?;
    let mut d = asr::Dictation::start(e, forced, "fa")?;
    let parts = audio.len().div_ceil(asr::RATE / 2).max(1);
    for (i, chunk) in audio.chunks(asr::RATE / 2).enumerate() {
        if !step(i as f32 / parts as f32, &d) { return Err("stopped".into()); }
        d.push(e, chunk)?;
    }
    d.finish(e)
}

/// Writes .txt, .srt and .lrc beside the audio file.
pub fn export(path: &Path, words: &[tinyasr::Word]) -> Result<(), String> {
    let cues = subs::cues(words);
    for (ext, text) in [("txt", asr::join(words)), ("srt", subs::srt(&cues)), ("lrc", subs::lrc(&cues))] {
        // never overwrite a file that is already there (your own lyrics or subtitles)
        let mut out = path.with_extension(ext);
        if out.exists() {
            out = path.with_extension(format!("dictagram.{ext}"));
        }
        std::fs::write(&out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    Ok(())
}
