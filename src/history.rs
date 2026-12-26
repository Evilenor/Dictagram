//! What was dictated, newest last, kept in one small file on this PC so no text is ever lost.
use std::path::PathBuf;

use windows_sys::Win32::System::SystemInformation::GetLocalTime;

use crate::sys::data_dir;

const KEEP: usize = 300;

#[derive(Clone)]
pub struct Entry {
    /// "12-27 14:05", local time.
    pub when: String,
    pub text: String,
}

fn file() -> PathBuf {
    data_dir().join("history.tsv")
}

pub fn load() -> Vec<Entry> {
    std::fs::read_to_string(file())
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(when, text)| Entry { when: when.into(), text: unescape(text) })
        .collect()
}

pub fn save(list: &[Entry]) {
    let text: String = list.iter().map(|e| format!("{}\t{}\n", e.when, escape(&e.text))).collect();
    let _ = std::fs::write(file(), text);
}

pub fn add(list: &mut Vec<Entry>, text: &str) {
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    list.push(Entry { when: format!("{:02}-{:02} {:02}:{:02}", t.wMonth, t.wDay, t.wHour, t.wMinute), text: text.into() });
    let extra = list.len().saturating_sub(KEEP);
    list.drain(..extra);
    save(list);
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
