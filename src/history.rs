//! What was dictated, newest last, kept on this PC so no text is ever lost: the words in one
//! small file and, for the latest few, the recording beside it.
use std::path::PathBuf;

use windows_sys::Win32::System::SystemInformation::GetLocalTime;

use crate::sys::data_dir;

const KEEP: usize = 300;
/// The longest recording that is kept, in samples at 16 kHz: ten minutes.
pub const LONGEST: usize = 16_000 * 600;

#[derive(Clone, Default)]
pub struct Entry {
    /// "12-27 14:05", local time.
    pub when: String,
    /// Empty: the recognizer failed, and only the recording is left to try again.
    pub text: String,
    /// The recording's file name; empty when none is kept.
    pub audio: String,
    /// Starred: it stays, and so does its recording.
    pub star: bool,
    /// What was said, when `text` is its translation; empty otherwise.
    pub said: String,
}

fn file() -> PathBuf {
    data_dir().join("history.tsv")
}

pub fn recordings() -> PathBuf {
    data_dir().join("recordings")
}

pub fn load() -> Vec<Entry> {
    std::fs::read_to_string(file()).unwrap_or_default().lines().filter_map(parse).collect()
}

fn parse(line: &str) -> Option<Entry> {
    let mut parts = line.split('\t');
    let (when, text) = (parts.next()?, parts.next()?);
    let audio = parts.next().unwrap_or_default();
    // only a plain file name of ours is ever opened or deleted
    let audio = if audio.contains(['\\', '/', ':']) { "" } else { audio };
    let star = parts.next() == Some("*");
    let said = unescape(parts.next().unwrap_or_default());
    Some(Entry { when: when.into(), text: unescape(text), audio: audio.into(), star, said })
}

fn written(e: &Entry) -> String {
    let mut line = format!("{}\t{}", e.when, escape(&e.text));
    if !e.audio.is_empty() || e.star || !e.said.is_empty() {
        line += &format!("\t{}\t{}", e.audio, if e.star { "*" } else { "" });
    }
    if !e.said.is_empty() {
        line += &format!("\t{}", escape(&e.said));
    }
    line + "\n"
}

pub fn save(list: &[Entry]) {
    let text: String = list.iter().map(written).collect();
    // written beside and then swapped in, so a power cut leaves the old list rather than half of one
    let new = file().with_extension("new");
    if std::fs::write(&new, text).is_ok() {
        let _ = std::fs::rename(new, file());
    }
}

/// "12-27", as entries are dated.
pub fn today() -> String {
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    format!("{:02}-{:02}", t.wMonth, t.wDay)
}

impl Entry {
    /// What a History card is known by: its recording, which stays when the words change.
    pub fn key(&self) -> String {
        if self.audio.is_empty() { format!("{}|{}", self.when, self.text) } else { self.audio.clone() }
    }
}

pub fn add(list: &mut Vec<Entry>, text: &str, said: &str, audio: &str, keep_audio: usize) {
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    let when = format!("{:02}-{:02} {:02}:{:02}", t.wMonth, t.wDay, t.wHour, t.wMinute);
    list.push(Entry { when, text: text.into(), audio: audio.into(), star: false, said: said.into() });
    trim(list, keep_audio);
    save(list);
}

/// Keeps the newest few recordings and every starred one, and the list at a sensible length.
pub fn trim(list: &mut Vec<Entry>, keep_audio: usize) {
    let mut kept = 0;
    for e in list.iter_mut().rev().filter(|e| !e.audio.is_empty() && !e.star) {
        if kept < keep_audio {
            kept += 1;
        } else {
            discard(&e.audio);
            e.audio.clear();
        }
    }
    // an entry with no words is only there for its recording
    list.retain(|e| !e.text.is_empty() || !e.audio.is_empty());
    while list.len() > KEEP {
        let Some(i) = list.iter().position(|e| !e.star) else { break };
        discard(&list.remove(i).audio);
    }
}

pub fn forget(list: &mut Vec<Entry>, i: usize) {
    if i < list.len() {
        discard(&list.remove(i).audio);
        save(list);
    }
}

/// Clears everything but the starred: those go only by their own Delete.
pub fn clear(list: &mut Vec<Entry>) {
    drop_unstarred(list);
    save(list);
}

fn drop_unstarred(list: &mut Vec<Entry>) {
    list.retain(|e| {
        if !e.star {
            discard(&e.audio);
        }
        e.star
    });
}

pub fn discard(audio: &str) {
    if !audio.is_empty() {
        let _ = std::fs::remove_file(recordings().join(audio));
    }
}

/// How long a recording is, in whole seconds.
pub fn seconds(audio: &str) -> u32 {
    std::fs::metadata(recordings().join(audio)).map_or(0, |m| (m.len().saturating_sub(44) / 32_000) as u32)
}

/// Writes what was heard as a WAV file and returns its name.
pub fn keep_recording(samples: &[i16]) -> Option<String> {
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    let name = format!("{:04}{:02}{:02}-{:02}{:02}{:02}-{:03}.wav", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds);
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    for half in [1u16, 1] {
        out.extend_from_slice(&half.to_le_bytes()); // PCM, mono
    }
    out.extend_from_slice(&16_000u32.to_le_bytes());
    out.extend_from_slice(&32_000u32.to_le_bytes());
    for half in [2u16, 16] {
        out.extend_from_slice(&half.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    samples.iter().for_each(|s| out.extend_from_slice(&s.to_le_bytes()));
    std::fs::create_dir_all(recordings()).ok()?;
    std::fs::write(recordings().join(&name), out).ok()?;
    Some(name)
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "").replace('\t', " ")
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(text: &str, audio: &str, star: bool) -> Entry {
        Entry { when: "12-30 10:00".into(), text: text.into(), audio: audio.into(), star, said: String::new() }
    }

    #[test]
    fn old_and_new_lines_read_back() {
        let old = parse("12-30 10:00\thello\\nthere").unwrap();
        assert_eq!((old.text.as_str(), old.audio.as_str(), old.star), ("hello\nthere", "", false));
        for e in [entry("a\tb", "x.wav", false), entry("", "y.wav", true), entry("plain", "", false)] {
            let back = parse(written(&e).trim_end_matches('\n')).unwrap();
            assert_eq!((back.text, back.audio, back.star), (e.text.replace('\t', " "), e.audio, e.star));
        }
        assert_eq!(parse("w\tt\t..\\secret.txt\t").unwrap().audio, "");
        // a translation keeps what was said, with or without a recording
        let both = Entry { said: "سلام\nخوبی".into(), ..entry("Hello", "", false) };
        let back = parse(written(&both).trim_end_matches('\n')).unwrap();
        assert_eq!((back.text, back.audio, back.star, back.said), (both.text, both.audio, false, both.said));
    }

    #[test]
    fn clearing_leaves_the_starred() {
        let mut list = vec![entry("1", "none-1.wav", false), entry("2", "none-2.wav", true), entry("3", "", true), entry("4", "", false)];
        drop_unstarred(&mut list);
        assert_eq!(list.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["2", "3"]);
    }

    #[test]
    fn only_the_newest_and_the_starred_keep_their_recording() {
        let mut list = vec![entry("1", "none-1.wav", true), entry("2", "none-2.wav", false), entry("", "none-3.wav", false), entry("4", "none-4.wav", false)];
        trim(&mut list, 1);
        let left: Vec<_> = list.iter().map(|e| (e.text.as_str(), e.audio.as_str())).collect();
        assert_eq!(left, [("1", "none-1.wav"), ("2", ""), ("4", "none-4.wav")]);
    }
}
