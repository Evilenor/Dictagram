//! Settings, clipboard, auto-paste, start with Windows.
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering::Relaxed};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

#[derive(Clone)]
pub struct Config {
    pub mods: u32,
    pub vk: u32,
    /// Empty: detect automatically.
    pub lang: String,
    pub mixed: bool,
    pub paragraphs: bool,
    pub paste: bool,
    pub enter: bool,
    pub autostart: bool,
    /// Look for new versions and download them; installing is still asked.
    pub auto_update: bool,
    /// Seconds of silence that end hands-free dictation; 0 keeps listening.
    pub auto_stop: u32,
    /// Microphone by name; empty: the Windows default.
    pub mic: String,
    /// Keep dictated text on this PC, so none is lost.
    pub history: bool,
    /// Subtitle style for files: standard, short or words.
    pub subtitles: String,
    pub file_langs: String,
    /// Languages put away: never picked unless chosen by hand.
    pub archived: String,
    pub formats: String,
    /// The key held to talk: rctrl, ralt, rshift, caps or off.
    pub talk_key: String,
    /// Size of the dictation panel: small, normal or large.
    pub panel: String,
    /// A soft tick when listening starts and ends.
    pub sounds: bool,
    /// Leave out the full stop at the end of what is pasted.
    pub no_period: bool,
    /// Write numbers as 0-9 whatever the language.
    pub latin_digits: bool,
    /// Seconds the models stay in memory when unused; 0 keeps them.
    pub keep_ready: u32,
    /// Folder for subtitles; empty: next to each file.
    pub out_dir: String,
}

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_else(|| ".".into())).join("Dictagram");
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Config {
    /// As installed: Right Ctrl and Ctrl+Shift+Space.
    pub fn new() -> Config {
        Config { mods: MOD_CONTROL | MOD_SHIFT, vk: VK_SPACE as u32, lang: String::new(), mixed: true, paragraphs: true, paste: true, enter: false, autostart: false, auto_update: true, auto_stop: 0, mic: String::new(), history: true, subtitles: String::new(), file_langs: String::new(), archived: String::new(), formats: "srt".into(), talk_key: "rctrl".into(), panel: "normal".into(), sounds: false, no_period: false, latin_digits: false, keep_ready: 30, out_dir: String::new() }
    }

    pub fn load() -> Config {
        let mut c = Config::new();
        for line in std::fs::read_to_string(data_dir().join("settings.txt")).unwrap_or_default().lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "mods" => c.mods = v.parse().unwrap_or(c.mods),
                "vk" => c.vk = v.parse().unwrap_or(c.vk),
                "lang" => c.lang = v.to_string(),
                "mixed" => c.mixed = v == "true",
                "paragraphs" => c.paragraphs = v == "true",
                "paste" => c.paste = v == "true",
                "enter" => c.enter = v == "true",
                "autostart" => c.autostart = v == "true",
                "auto_update" => c.auto_update = v == "true",
                "auto_stop" => c.auto_stop = v.parse().unwrap_or(0),
                "mic" => c.mic = v.to_string(),
                "history" => c.history = v == "true",
                "subtitles" => c.subtitles = v.to_string(),
            "file_langs" => c.file_langs = v.to_string(),
            "archived" => c.archived = v.to_string(),
            "formats" => c.formats = v.to_string(),
                "talk_key" => c.talk_key = v.to_string(),
                "panel" => c.panel = v.to_string(),
                "sounds" => c.sounds = v == "true",
                "no_period" => c.no_period = v == "true",
                "latin_digits" => c.latin_digits = v == "true",
                "keep_ready" => c.keep_ready = v.parse().unwrap_or(c.keep_ready),
                "out_dir" => c.out_dir = v.to_string(),
                _ => {}
            }
        }
        c
    }

    pub fn save(&self) {
        let c = self;
        let text = format!(
            "mods={}\nvk={}\nlang={}\nmixed={}\nparagraphs={}\npaste={}\nenter={}\nautostart={}\nauto_update={}\nauto_stop={}\nmic={}\nhistory={}\nsubtitles={}\narchived={}\nfile_langs={}\nformats={}\ntalk_key={}\npanel={}\nsounds={}\nno_period={}\nlatin_digits={}\nkeep_ready={}\nout_dir={}\n",
            c.mods, c.vk, c.lang, c.mixed, c.paragraphs, c.paste, c.enter, c.autostart, c.auto_update, c.auto_stop, c.mic, c.history, c.subtitles, c.archived, c.file_langs, c.formats, c.talk_key, c.panel, c.sounds, c.no_period, c.latin_digits, c.keep_ready, c.out_dir
        );
        let _ = std::fs::write(data_dir().join("settings.txt"), text);
    }

    pub fn panel_scale(&self) -> f32 {
        match self.panel.as_str() {
            "small" => 0.85,
            "large" => 1.2,
            _ => 1.0,
        }
    }

    pub fn shortcut_name(&self) -> String {
        let mut s = String::new();
        for (bit, name) in [(MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift"), (MOD_WIN, "Win")] {
            if self.mods & bit != 0 {
                s.push_str(name);
                s.push_str(" + ");
            }
        }
        match self.vk as u16 {
            VK_SPACE => s.push_str("Space"),
            v @ VK_F1..=VK_F24 => s.push_str(&format!("F{}", v - VK_F1 + 1)),
            v @ (0x30..=0x39 | 0x41..=0x5A) => s.push(v as u8 as char),
            v => s.push_str(&format!("key {v}")),
        }
        s
    }
}

const WORDS_HELP: &str = "# Dictagram: my words
# One name or term per line: recognition leans toward it (Evilenor, Dictagram, ...).
# Or  heard = written  : whenever the left side comes out, the right side is written instead.
# Lines starting with # are ignored. Saved changes apply to the next dictation.
#
# Examples (remove the # to use them):
# پرزنتیشن = presentation
# آپدیت = update
# گیت هاب = GitHub
";

pub fn words_file() -> PathBuf {
    let f = data_dir().join("words.txt");
    if !f.exists() {
        let _ = std::fs::write(&f, WORDS_HELP.replace('\n', "\r\n"));
    }
    f
}

/// Custom names and jargon, and "heard = written" pairs, from words.txt.
pub fn phrases() -> (Vec<String>, dictagram::asr::Rules) {
    let text = std::fs::read_to_string(data_dir().join("words.txt")).unwrap_or_default();
    let (mut words, mut rules) = (Vec::new(), Vec::new());
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        match line.split_once('=') {
            Some((heard, written)) => rules.extend(dictagram::asr::rule(heard, written)),
            None => words.push(line.to_string()),
        }
    }
    (words, rules)
}

fn set_clipboard_once(owner: HWND, text: &str) -> bool {
    let w = wide(text);
    unsafe {
        if OpenClipboard(owner) == 0 {
            return false;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2);
        let mut ok = false;
        if !mem.is_null() {
            let p = GlobalLock(mem) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                GlobalUnlock(mem);
                ok = !SetClipboardData(13, mem as _).is_null(); // CF_UNICODETEXT
            }
        }
        CloseClipboard();
        ok
    }
}

/// Another program may hold the clipboard for a moment, so try a few times.
fn set_clipboard(owner: HWND, text: &str) -> bool {
    #[cfg(feature = "uitest")]
    return { let _ = owner; probe("clipboard.txt", text); note("delivered.txt", &format!("[{}]\n", text.replace('\n', "|"))); true };
    (0..8).any(|attempt| {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        set_clipboard_once(owner, text)
    })
}

fn key(vk: u16, up: bool) {
    #[cfg(feature = "uitest")]
    if true {
        return note("keys.txt", &format!("{vk}{} ", if up { '-' } else { '+' }));
    }
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } },
    };
    unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
}

/// Windows silently drops keys a normal program types into one that runs as administrator.
pub fn out_of_reach(window: HWND) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

    // None: Windows would not even let us look, which is how it treats an elevated program
    let elevated = |process: HANDLE| unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut info = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size = 0;
        let ok = GetTokenInformation(token, TokenElevation, (&raw mut info).cast(), size_of::<TOKEN_ELEVATION>() as u32, &mut size);
        CloseHandle(token);
        (ok != 0).then_some(info.TokenIsElevated != 0)
    };
    unsafe {
        if elevated(GetCurrentProcess()) == Some(true) {
            return false;
        }
        let mut id = 0;
        GetWindowThreadProcessId(window, &mut id);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id);
        if process.is_null() {
            return false;
        }
        let state = elevated(process);
        CloseHandle(process);
        state != Some(false)
    }
}

/// Puts the text on the clipboard and, if asked, types Ctrl+V into the window that has the focus.
pub fn deliver(owner: HWND, text: &str, paste: bool, enter: bool) -> bool {
    if !set_clipboard(owner, text) {
        return false;
    }
    if paste {
        // keys of the shortcut that are still held would turn Ctrl+V into something else
        for vk in [VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN, VK_CONTROL] {
            if unsafe { GetAsyncKeyState(vk as i32) } < 0 {
                key(vk, true);
            }
        }
        key(VK_CONTROL, false);
        key(0x56, false);
        key(0x56, true);
        key(VK_CONTROL, true);
        if enter {
            std::thread::sleep(std::time::Duration::from_millis(120));
            key(VK_RETURN, false);
            key(VK_RETURN, true);
        }
    }
    true
}

/// The name this copy goes by. A test build keeps to its own, so it never touches yours.
pub const APP: &str = if cfg!(feature = "uitest") { "Dictagram-uitest" } else { "Dictagram" };

#[cfg(feature = "uitest")]
pub fn probe(file: &str, text: &str) {
    if let Some(d) = std::env::var_os("DG_HITS") {
        let _ = std::fs::write(PathBuf::from(d).join(file), text);
    }
}

/// Like probe, but adds to the file: for things that happen more than once.
#[cfg(feature = "uitest")]
pub fn note(file: &str, text: &str) {
    use std::io::Write;
    if let Some(d) = std::env::var_os("DG_HITS") {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(PathBuf::from(d).join(file)) {
            let _ = f.write_all(text.as_bytes());
        }
    }
}

#[cfg(feature = "uitest")]
pub fn picked() -> Vec<PathBuf> {
    let file = PathBuf::from(std::env::var_os("DG_HITS").unwrap_or_default()).join("pick.txt");
    std::fs::read_to_string(file).unwrap_or_default().lines().map(PathBuf::from).collect()
}

static BUSY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// While one of these is alive the screen stays on, the PC stays awake and no screen saver starts.
pub struct Awake;

impl Default for Awake {
    fn default() -> Awake {
        BUSY.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        keeper().unpark();
        Awake
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        BUSY.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
        keeper().unpark();
    }
}

/// The one thread that holds the request: Windows ties it to the thread that made it.
fn keeper() -> &'static std::thread::Thread {
    use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
    static KEEPER: std::sync::OnceLock<std::thread::JoinHandle<()>> = std::sync::OnceLock::new();
    KEEPER.get_or_init(|| std::thread::spawn(|| {
        let mut held = false;
        loop {
            let busy = BUSY.load(std::sync::atomic::Ordering::SeqCst) > 0;
            if busy != held {
                held = busy;
                unsafe { SetThreadExecutionState(if busy { ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS }) };
                #[cfg(feature = "uitest")]
                note("awake.txt", if busy { "on " } else { "off " });
            }
            if busy {
                nudge();
                std::thread::park_timeout(std::time::Duration::from_secs(30));
            } else {
                std::thread::park();
            }
        }
    })).thread()
}

/// A mouse move of no distance: the pointer stays put, and the screen saver's idle clock starts over.
fn nudge() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT};
    if cfg!(feature = "uitest") {
        return;
    }
    let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } };
    unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
}

const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

/// True when Task Manager's Startup page has switched us off.
pub fn autostart_blocked() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_BINARY};
    let (mut data, mut len) = ([0u8; 12], 12u32);
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(APPROVED).as_ptr(), wide(APP).as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), data.as_mut_ptr() as _, &mut len) };
    read == 0 && data[0] & 1 == 1
}

/// Writes the startup entry again when the switch is on: the program may have moved, or the entry been cleared.
pub fn heal_autostart(wanted: bool) {
    if wanted && !autostart_blocked() {
        set_autostart(true);
    }
}

pub fn set_autostart(on: bool) {
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = wide(APP);
    unsafe {
        if on {
            // switching it on here also lifts a Task Manager block
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(APPROVED).as_ptr(), name.as_ptr());
            let exe = std::env::current_exe().unwrap_or_default();
            let cmd = wide(&format!("\"{}\"", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr(), REG_SZ, cmd.as_ptr() as _, (cmd.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr());
        }
    }
}

static TARGET: AtomicIsize = AtomicIsize::new(0);
static ID: AtomicI32 = AtomicI32::new(0);
static HELD: AtomicBool = AtomicBool::new(false);

static TOUCHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static PASTED: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// True when the last paste went into `window` and nothing was typed or clicked since.
pub fn follows_on(window: HWND) -> bool {
    !TOUCHED.load(Relaxed) && PASTED.load(Relaxed) == window as isize
}

pub fn pasted(window: HWND) {
    PASTED.store(window as isize, Relaxed);
    TOUCHED.store(false, Relaxed);
}

/// Both hooks live on a thread of their own, so no key or click ever waits for drawing, and
/// Windows never drops the talk key for answering late. Clicks elsewhere may move the caret.
fn watch_input() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    std::thread::spawn(|| unsafe {
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(right_ctrl), null_mut(), 0);
        SetWindowsHookExW(WH_MOUSE_LL, Some(clicked), null_mut(), 0);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {}
    });
}

unsafe extern "system" fn clicked(code: i32, wp: usize, lp: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if code >= 0 && matches!(wp as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        let at = unsafe { &*(lp as *const MSLLHOOKSTRUCT) }.pt;
        let mut owner = 0u32;
        unsafe { GetWindowThreadProcessId(WindowFromPoint(at), &mut owner) };
        if owner != std::process::id() {
            TOUCHED.store(true, Relaxed);
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wp, lp) }
}

/// The key held to talk (a virtual key code); 0 for none.
static TALK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0xA3);

/// What the chosen talk key is called; None when holding a key is switched off.
pub fn talk_label(name: &str) -> Option<&'static str> {
    match name {
        "ralt" => Some("Right Alt"),
        "caps" => Some("Caps Lock"),
        "off" => None,
        _ => Some("Right Ctrl"),
    }
}

pub fn set_talk_key(name: &str) {
    let key = match name {
        "ralt" => 0xA5,
        "caps" => 0x14,
        "off" => 0,
        _ => 0xA3,
    };
    TALK.store(key, std::sync::atomic::Ordering::Relaxed);
    // as the talk key Caps Lock can no longer be switched off by hand, so it must not stay on
    if key == 0x14 && unsafe { GetKeyState(0x14) } & 1 != 0 {
        self::key(VK_CAPITAL, false);
        self::key(VK_CAPITAL, true);
    }
}

/// A soft two-note tick: rising when listening starts, falling when it ends.
pub fn tick(start: bool) {
    #[cfg(feature = "uitest")]
    if true {
        return note("ticks.txt", if start { "start " } else { "end " });
    }
    use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    static SOUNDS: std::sync::OnceLock<[Vec<u8>; 2]> = std::sync::OnceLock::new();
    let sounds = SOUNDS.get_or_init(|| [chime(587.0, 880.0), chime(880.0, 587.0)]);
    let wav = &sounds[usize::from(!start)];
    unsafe { PlaySoundW(wav.as_ptr().cast(), std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

fn chime(first: f32, second: f32) -> Vec<u8> {
    const RATE: u32 = 22_050;
    let half = RATE as usize * 45 / 1000;
    let data: Vec<u8> = (0..half * 2)
        .flat_map(|i| {
            let note = if i < half { first } else { second };
            let soft = ((i % half) as f32 / half as f32 * std::f32::consts::PI).sin().powi(2);
            let x = (i as f32 / RATE as f32 * note * std::f32::consts::TAU).sin() * soft * 0.16;
            ((x * i16::MAX as f32) as i16).to_le_bytes()
        })
        .collect();
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    // 16 bytes: PCM mono, the rate, bytes a second, 2-byte blocks of 16 bits
    for v in [16u32, 0x0001_0001, RATE, RATE * 2, 0x0010_0002] {
        wav.extend_from_slice(&v.to_le_bytes());
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    wav
}

/// Presses and releases of the talk key are posted to `hwnd` as message `id`.
pub fn hook_right_ctrl(hwnd: HWND, id: i32) {
    
    ID.store(id, Relaxed);
    if TARGET.swap(hwnd as isize, Relaxed) == 0 {
        watch_input();
    }
}

unsafe extern "system" fn right_ctrl(code: i32, wp: usize, lp: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if code >= 0 {
        let key = unsafe { &*(lp as *const KBDLLHOOKSTRUCT) };
        let down = wp as u32 == WM_KEYDOWN || wp as u32 == WM_SYSKEYDOWN;
        if key.flags & LLKHF_INJECTED == 0 {
            // 1 press, 0 release, 2 used as a normal Ctrl, 3 pressed with Shift down, 4 keep it open (hands-free)
            let send = |what: usize| unsafe { PostMessageW(TARGET.load(Relaxed) as HWND, ID.load(Relaxed) as u32, what, 0); };
            // a real key (not a modifier, not the Ctrl+Shift+Space shortcut) ends the run of pastes
            let modifier = matches!(key.vkCode, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5);
            let shortcut = key.vkCode == 0x20 && unsafe { GetAsyncKeyState(0x11) < 0 && GetAsyncKeyState(0x10) < 0 };
            let talk = TALK.load(Relaxed);
            if down && !modifier && !shortcut && key.vkCode != talk {
                TOUCHED.store(true, Relaxed);
            }
            if talk != 0 && key.vkCode == talk {
                if down {
                    if !HELD.swap(true, Relaxed) {
                        let shift = unsafe { GetAsyncKeyState(0x10) } < 0;
                        send(if shift { 3 } else { 1 });
                    }
                } else if HELD.swap(false, Relaxed) {
                    send(0);
                }
                // Alt would open the app's menu and Caps Lock would change case: neither gets through
                if matches!(talk, 0xA5 | 0x14) {
                    return 1;
                }
            } else if HELD.load(Relaxed) && !(talk == 0xA5 && key.vkCode == 0xA2) {
                // (AltGr keyboards send a Left Ctrl of their own with Right Alt: not a key of the user's)
                match key.vkCode {
                    // Print Screen keeps the panel up (hands-free) so it can be in the picture;
                    // some keyboards only report its release
                    0x2C => send(4),
                    // Shift: hands-free, also the middle of Win+Shift+S
                    0xA0 | 0xA1 if down => send(4),
                    // Win by itself is not a Ctrl shortcut
                    0x5B | 0x5C => {}
                    _ if down => send(2),
                    _ => {}
                }
            }
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wp, lp) }
}

/// Private memory of this process, in MB.
pub fn private_mb() -> usize {
    use windows_sys::Win32::System::ProcessStatus::*;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut c).cast(), size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32);
        c.PrivateUsage >> 20
    }
}

/// Hands pages that are no longer in use back to Windows.
pub fn trim_memory() {
    use windows_sys::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe { EmptyWorkingSet(GetCurrentProcess()) };
}

/// The languages of the keyboards on this PC, in their order.
pub fn keyboard_languages() -> Vec<&'static str> {
    // Windows primary language ids
    const IDS: [(usize, &str); 68] = [
        (0x36, "af"), (0x5e, "am"), (0x01, "ar"), (0x4d, "as"), (0x2c, "az"), (0x6d, "ba"), (0x23, "be"), (0x02, "bg"), (0x45, "bn"), (0x1a, "hr"),
        (0x05, "cs"), (0x06, "da"), (0x07, "de"), (0x08, "el"), (0x09, "en"), (0x0a, "es"), (0x25, "et"), (0x29, "fa"), (0x0b, "fi"), (0x0c, "fr"),
        (0x47, "gu"), (0x0d, "he"), (0x39, "hi"), (0x0e, "hu"), (0x2b, "hy"), (0x21, "id"), (0x0f, "is"), (0x10, "it"), (0x11, "ja"), (0x37, "ka"),
        (0x3f, "kk"), (0x53, "km"), (0x4b, "kn"), (0x12, "ko"), (0x92, "ku"), (0x40, "ky"), (0x54, "lo"), (0x27, "lt"), (0x26, "lv"), (0x2f, "mk"),
        (0x4c, "ml"), (0x50, "mn"), (0x4e, "mr"), (0x3e, "ms"), (0x55, "my"), (0x14, "no"), (0x13, "nl"), (0x48, "or"), (0x46, "pa"), (0x15, "pl"),
        (0x16, "pt"), (0x18, "ro"), (0x19, "ru"), (0x5b, "si"), (0x1b, "sk"), (0x24, "sl"), (0x1c, "sq"), (0x1d, "sv"), (0x49, "ta"), (0x4a, "te"),
        (0x28, "tg"), (0x1e, "th"), (0x42, "tk"), (0x1f, "tr"), (0x44, "tt"), (0x22, "uk"), (0x20, "ur"), (0x04, "zh"),
    ];
    let mut layouts = [null_mut(); 32];
    let n = unsafe { GetKeyboardLayoutList(32, layouts.as_mut_ptr()) }.max(0) as usize;
    let mut out = Vec::new();
    for &h in &layouts[..n] {
        if let Some(&(_, code)) = IDS.iter().find(|x| x.0 == h as usize & 0x3ff) {
            if !out.contains(&code) {
                out.push(code);
            }
        }
    }
    out
}

/// Every language of the installed packs: the ones you have a keyboard for first.
pub fn installed() -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dictagram::models_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".tzf")?.to_string()))
        .flat_map(|n| n.split('-').map(String::from).collect::<Vec<_>>())
        .collect();
    all.sort();
    all.dedup();
    let keys = keyboard_languages();
    // the English layout is usually only the default one, so your other keyboards lead
    all.sort_by_key(|c| if c == "en" { 50 } else { keys.iter().position(|k| *k == c.as_str()).unwrap_or(99) });
    all
}

/// Installed languages, without the Russian and Ukrainian that ride along in the English pack
/// unless this PC has a keyboard for them.
impl Config {
    pub fn parked(&self, code: &str) -> bool {
        self.archived.split(',').any(|c| c == code)
    }

    /// Installed languages that may be picked without being asked for.
    pub fn active(&self) -> Vec<String> {
        let all = languages();
        let on: Vec<String> = all.iter().filter(|c| !self.parked(c)).cloned().collect();
        if on.is_empty() { all } else { on }
    }

    /// The active ones, and the one chosen by hand even if it is archived.
    pub fn usable(&self) -> Vec<String> {
        let mut list = self.active();
        if !self.lang.is_empty() && !list.contains(&self.lang) {
            list.push(self.lang.clone());
        }
        list
    }
}

pub fn languages() -> Vec<String> {
    let keys = keyboard_languages();
    installed().into_iter().filter(|c| !matches!(c.as_str(), "ru" | "uk") || keys.contains(&c.as_str())).collect()
}

/// The desktop or the taskbar has the focus, so there is nowhere to type.
fn shell_has_focus() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow};
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(GetForegroundWindow(), name.as_mut_ptr(), name.len() as i32) }.max(0) as usize;
    let class = String::from_utf16_lossy(&name[..n]);
    ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "NotifyIconOverflowWindow", "TopLevelWindowForOverflowXamlIsland"].contains(&class.as_str())
}

/// Asks once on a side thread when dictation starts: browsers build their accessibility tree on
/// the first question, so the answer is right by the time the text is ready.
pub fn warm_up() {
    std::thread::spawn(accepts_text);
}

/// `accepts_text` on a thread of its own: a program that has stopped answering must not freeze this one.
pub fn takes_text() -> bool {
    #[cfg(feature = "uitest")]
    if true {
        return !std::env::var_os("DG_HITS").is_some_and(|d| PathBuf::from(d).join("no_target").exists());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(accepts_text());
    });
    rx.recv_timeout(std::time::Duration::from_millis(400)).unwrap_or(true)
}

/// Whether the focused control takes typing, asked through UI Automation.
/// Only a confident "no" counts: when unsure, the text is typed.
pub fn accepts_text() -> bool {
    use windows_sys::Win32::System::Com::*;
    use windows_sys::core::GUID;
    type Obj = *mut core::ffi::c_void;
    /// The n-th method of a COM interface.
    unsafe fn method<T>(object: Obj, n: usize) -> T {
        unsafe { std::mem::transmute_copy(&*(*(object as *const *const usize)).add(n)) }
    }
    const CLASS: GUID = GUID::from_u128(0xff48dba4_60ef_4201_aa87_54103eef594e);
    const IFACE: GUID = GUID::from_u128(0x30cbe57d_d9d0_452a_ab13_7ac5ac4825ee);
    if shell_has_focus() {
        return false;
    }
    unsafe {
        CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
        let mut uia: Obj = null_mut();
        if CoCreateInstance(&CLASS, null_mut(), CLSCTX_INPROC_SERVER, &IFACE, &mut uia) < 0 {
            return true;
        }
        let release = |o: Obj| {
            if !o.is_null() {
                method::<unsafe extern "system" fn(Obj) -> u32>(o, 2)(o);
            }
        };
        let mut el: Obj = null_mut();
        method::<unsafe extern "system" fn(Obj, *mut Obj) -> i32>(uia, 8)(uia, &mut el); // GetFocusedElement
        let mut takes = true;
        if !el.is_null() {
            let mut kind = 0i32;
            method::<unsafe extern "system" fn(Obj, *mut i32) -> i32>(el, 21)(el, &mut kind); // ControlType
            takes = match kind {
                // buttons, links, lists, trees, tabs, sliders and the like
                50000 | 50002 | 50005..=50008 | 50012..=50015 | 50018 | 50019 | 50023 | 50024 | 50031 => false,
                // a page you are only reading says so
                50030 => {
                    let mut value: Obj = null_mut();
                    method::<unsafe extern "system" fn(Obj, i32, *mut Obj) -> i32>(el, 16)(el, 10002, &mut value); // ValuePattern
                    let mut read_only = 0i32;
                    if !value.is_null() {
                        method::<unsafe extern "system" fn(Obj, *mut i32) -> i32>(value, 5)(value, &mut read_only);
                    }
                    release(value);
                    read_only == 0
                }
                _ => true,
            };
            release(el);
        }
        release(uia);
        takes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    /// Feeds one key to the hook: what it told the app, and whether the key was kept from other programs.
    fn press(vk: u32, down: bool) -> (Vec<usize>, bool) {
        let key = KBDLLHOOKSTRUCT { vkCode: vk, scanCode: 0, flags: 0, time: 0, dwExtraInfo: 0 };
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_NOREMOVE) };
        let what = if down { WM_KEYDOWN } else { WM_KEYUP };
        let kept = unsafe { right_ctrl(0, what as usize, (&raw const key) as isize) } == 1;
        let mut sent = Vec::new();
        while unsafe { PeekMessageW(&mut msg, null_mut(), WM_APP, WM_APP, PM_REMOVE) } != 0 {
            sent.push(msg.wParam);
        }
        (sent, kept)
    }

    #[test]
    fn talk_key_choices() {
        // no window: what the hook posts lands in this thread's own queue
        ID.store(WM_APP as i32, Relaxed);
        TARGET.store(0, Relaxed);
        for (vk, swallowed) in [(0xA3, false), (0xA5, true), (0x14, true)] {
            TALK.store(vk, Relaxed);
            assert_eq!(press(vk, true), (vec![1], swallowed));
            assert_eq!(press(vk, true), (vec![], swallowed)); // the key repeating
            assert_eq!(press(vk, false), (vec![0], swallowed));
        }
        // AltGr keyboards add a Left Ctrl to Right Alt: it must not cancel the dictation
        TALK.store(0xA5, Relaxed);
        press(0xA5, true);
        assert_eq!(press(0xA2, true), (vec![], false));
        assert_eq!(press(0x41, true), (vec![2], false)); // a real key still does
        press(0xA5, false);
        // Shift while holding: hands-free
        TALK.store(0xA3, Relaxed);
        press(0xA3, true);
        assert_eq!(press(0xA0, true), (vec![4], false));
        press(0xA3, false);
        // taking a picture of the panel must not cancel it: Print Screen, and Win+Shift+S
        press(0xA3, true);
        assert_eq!(press(0x2C, true), (vec![4], false));
        assert_eq!(press(0x2C, false), (vec![4], false));
        assert_eq!(press(0x5B, true), (vec![], false));
        assert_eq!(press(0x5B, false), (vec![], false));
        press(0xA3, false);
        // switched off: the key is nobody's business
        TALK.store(0, Relaxed);
        assert_eq!(press(0xA3, true), (vec![], false));
    }
}
