//! What the window and the app need from a Linux desktop: the same functions as
//! `windows/desktop.rs`. Shared code calls only these.
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;

use sha2::Digest;
use tiny_skia::Pixmap;

use crate::platform::LocalTime;

pub fn local_time() -> LocalTime {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let seconds = now.as_secs() as _;
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    unsafe { libc::localtime_r(&seconds, &mut t) };
    LocalTime {
        year: (t.tm_year + 1900) as u16,
        month: (t.tm_mon + 1) as u16,
        day: t.tm_mday as u16,
        hour: t.tm_hour as u16,
        minute: t.tm_min as u16,
        second: t.tm_sec as u16,
        millis: now.subsec_millis() as u16,
    }
}

/// No system icon font to rely on: the one carried in the program draws the symbols.
pub fn icon_family() -> Option<&'static str> {
    None
}

/// The language tag from the locale variables; it decides which Han shapes are shown.
pub fn locale() -> String {
    let set = ["LC_ALL", "LC_CTYPE", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default();
    let tag = set.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    if tag.len() < 2 || tag == "POSIX" { "en-US".into() } else { tag }
}

/// Only Windows' own text boxes need a font lent to them.
pub fn lend_font(_data: &[u8]) -> Option<usize> {
    None
}

pub fn return_font(_handle: usize) {}

static PLAYING: Mutex<Option<Child>> = Mutex::new(None);

/// Plays a WAV held in memory, through the sound server's own player.
pub fn play_wave(wav: &[u8]) {
    stop_sound();
    let folder = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let file = folder.join(format!("dictagram-play-{}.wav", std::process::id()));
    if std::fs::write(&file, wav).is_ok() {
        *PLAYING.lock().unwrap() = Command::new("paplay").arg(&file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok();
    }
}

pub fn stop_sound() {
    if let Some(mut child) = PLAYING.lock().unwrap().take() {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// The dictation window itself is the next step (docs/linux/PLAN.md); nothing is shown yet.
pub fn present(_window: *mut core::ffi::c_void, _rgba: &[u8], _width: u32, _height: u32, _x: i32, _y: i32, _alpha: u8) {}

/// No screen is read until there is a window to put its blur behind.
pub fn grab_screen(_x: i32, _y: i32, _width: i32, _height: i32) -> Option<Vec<u8>> {
    None
}

/// Agents are shown with their letters until their Linux icons are read.
pub fn app_icon(_id: &str, _side: u32) -> Option<(Pixmap, bool)> {
    None
}

pub fn update_asset(portable: bool) -> &'static str {
    if portable { "Dictagram-Linux-x86_64-Portable.tar.gz" } else { "Dictagram-Linux-x86_64-Setup.run" }
}

/// There is no installer to start yet: 0 is a refusal.
pub fn run_installer(_file: &Path) -> isize {
    0
}

/// The most an update file may weigh.
const MOST: u64 = 200 << 20;

pub fn fetch_all(url: &str) -> Result<(u32, Vec<u8>), String> {
    use std::io::Read;
    let (host, path) = url.strip_prefix("https://").and_then(|u| u.split_once('/')).ok_or("bad address")?;
    let answer = super::get(host, &format!("/{path}"), 0)?;
    let mut body = Vec::new();
    answer.body.take(MOST + 1).read_to_end(&mut body).map_err(|e| format!("network error: {e}"))?;
    if body.len() as u64 > MOST {
        return Err("The download is far too large".into());
    }
    Ok((answer.status, body))
}

pub fn sha256(data: &[u8]) -> String {
    sha2::Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// Held while long work runs, as on Windows; keeping the computer awake comes with the window.
#[derive(Default)]
pub struct Awake;

/// Megabytes of memory that are this program's own.
pub fn private_mb() -> usize {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kb = status.lines().find_map(|l| l.strip_prefix("RssAnon:")).and_then(|v| v.trim().trim_end_matches(" kB").parse::<usize>().ok());
    kb.unwrap_or(0) >> 10
}

pub fn trim_memory() {}

/// The languages of the keyboards set up here, the first one first.
pub fn keyboard_languages() -> Vec<&'static str> {
    const LAYOUTS: [(&str, &str); 38] = [
        ("us", "en"), ("gb", "en"), ("ir", "fa"), ("ru", "ru"), ("ua", "uk"), ("de", "de"), ("fr", "fr"), ("es", "es"),
        ("latam", "es"), ("it", "it"), ("pt", "pt"), ("br", "pt"), ("tr", "tr"), ("ara", "ar"), ("cn", "zh"), ("jp", "ja"),
        ("kr", "ko"), ("in", "hi"), ("pk", "ur"), ("il", "he"), ("gr", "el"), ("pl", "pl"), ("nl", "nl"), ("se", "sv"),
        ("no", "no"), ("dk", "da"), ("fi", "fi"), ("cz", "cs"), ("ro", "ro"), ("hu", "hu"), ("az", "az"), ("am", "hy"),
        ("ge", "ka"), ("kz", "kk"), ("th", "th"), ("vn", "vi"), ("by", "be"), ("rs", "sr"),
    ];
    let mut found = Vec::new();
    for layout in crate::platform::keyboard_layouts() {
        if let Some((_, language)) = LAYOUTS.iter().find(|(l, _)| *l == layout)
            && !found.contains(language)
        {
            found.push(*language);
        }
    }
    found
}
