//! Plays one kept recording with pause and seek, and knows which History card is open.
use std::sync::Mutex;
use std::time::Instant;
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

struct Track { key: String, head: Vec<u8>, data: Vec<u8>, rate: f32, block: usize, at: f32, since: Option<Instant>, sound: Vec<u8> }
static TRACK: Mutex<Option<Track>> = Mutex::new(None);
static OPEN: Mutex<Option<(String, Instant)>> = Mutex::new(None);

impl Track {
    fn length(&self) -> f32 { self.data.len() as f32 / self.rate }
    fn now(&self) -> f32 { (self.at + self.since.map_or(0.0, |t| t.elapsed().as_secs_f32())).min(self.length()) }
    fn halt(&mut self) {
        self.at = self.now();
        self.since = None;
        unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
    }
    fn start(&mut self) {
        self.halt();
        if self.at >= self.length() - 0.05 { self.at = 0.0; }
        let from = (self.at * self.rate) as usize / self.block * self.block;
        let rest = &self.data[from.min(self.data.len())..];
        let mut wav = self.head.clone();
        wav.extend_from_slice(&(rest.len() as u32).to_le_bytes());
        wav.extend_from_slice(rest);
        let size = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&size.to_le_bytes());
        self.sound = wav;
        self.since = Some(Instant::now());
        #[cfg(not(feature = "uitest"))]
        unsafe { PlaySoundW(self.sound.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    }
}

fn load(key: &str, path: &std::path::Path) -> Option<Track> {
    let wav = std::fs::read(path).ok()?;
    let word = |i: usize| wav.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let (rate, block) = (word(28)? as f32, (word(32)? & 0xFFFF).max(1));
    let mut i = 12;
    while wav.get(i..i + 4)? != b"data" { i += 8 + word(i + 4)?.next_multiple_of(2); }
    let end = (i + 8 + word(i + 4)?).min(wav.len());
    Some(Track { key: key.into(), head: wav[..i + 4].to_vec(), data: wav[i + 8..end].to_vec(), rate: rate.max(1.0), block, at: 0.0, since: None, sound: Vec::new() })
}

/// Makes `key` the loaded recording, then lets `act` work on it.
fn with(key: &str, path: &std::path::Path, act: impl FnOnce(&mut Track)) {
    #[cfg(feature = "uitest")]
    crate::sys::play(path);
    let mut slot = TRACK.lock().unwrap();
    if slot.as_ref().is_none_or(|t| t.key != key) {
        if let Some(old) = slot.as_mut() { old.halt(); }
        *slot = load(key, path);
    }
    if let Some(t) = slot.as_mut() { act(t) }
}

pub fn toggle(key: &str, path: &std::path::Path) {
    with(key, path, |t| if t.since.is_some() && t.now() < t.length() { t.halt() } else { t.start() });
}

pub fn seek(key: &str, path: &std::path::Path, part: f32) {
    with(key, path, |t| { t.halt(); t.at = part.clamp(0.0, 0.98) * t.length(); t.start() });
}

pub fn pause() {
    if let Some(t) = TRACK.lock().unwrap().as_mut() && t.since.is_some() { t.halt(); }
}

/// (playing, seconds in, length) when `key` is the loaded recording.
pub fn state(key: &str) -> Option<(bool, f32, f32)> {
    let slot = TRACK.lock().unwrap();
    let t = slot.as_ref().filter(|t| t.key == key)?;
    Some((t.since.is_some() && t.now() < t.length(), t.now(), t.length()))
}

pub fn open(key: &str) {
    pause();
    let mut open = OPEN.lock().unwrap();
    *open = match open.take() { Some((k, _)) if k == key => None, _ => Some((key.into(), Instant::now())) };
}

/// How far `key`'s card has opened, 0 to 1.
pub fn opened(key: &str) -> f32 {
    let open = OPEN.lock().unwrap();
    let Some((_, since)) = open.as_ref().filter(|(k, _)| k == key) else { return 0.0 };
    let t = (since.elapsed().as_secs_f32() / 0.28).min(1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Something is still moving, so the page keeps drawing.
pub fn busy() -> bool {
    OPEN.lock().unwrap().as_ref().is_some_and(|o| o.1.elapsed().as_secs_f32() < 0.35)
        || TRACK.lock().unwrap().as_ref().is_some_and(|t| t.since.is_some() && t.now() < t.length())
}
