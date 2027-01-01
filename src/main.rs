#![windows_subsystem = "windows"]
#![allow(non_snake_case)] // the program is called Dictagram
//! Dictagram: hold the key, speak, and the text lands where you were typing.
mod audio;
mod canvas;
mod changelog;
mod config;
mod keys;
mod edit;
mod downloads;
mod field;
mod folders;
mod fonts;
mod history;
mod jobs;
mod mark;
mod mute;
mod glow;
mod overlay;
mod page;
mod player;
mod popup;
mod render;
mod settings;
mod sys;
mod translator;
mod unpack;
mod update;
mod words;
mod worker;

use dictagram::download;

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU32, Ordering};
static TAIL: std::sync::Mutex<()> = std::sync::Mutex::new(());
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use dictagram::asr::language_name;

use crate::canvas::{Area, Backdrop, Painter, inside};
use crate::overlay::Hit;
use crate::settings::{Item, Tab};
use crate::sys::{Config, wide};
use crate::worker::{Cmd, Shared};

/// Tells the windows that something about an update changed.
pub(crate) fn update_news(hwnd: isize) -> impl Fn() + Clone + Send + 'static {
    move || {
        PAGE_NEWS.store(true, Ordering::SeqCst);
        news(hwnd);
    }
}

/// What the tray icon is showing about updates, and whether the last notice was about one.
static TRAY_NEWS: Mutex<Option<(String, bool)>> = Mutex::new(None);
static UPDATE_NOTICE: AtomicBool = AtomicBool::new(false);

const WM_ENGINE: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_SHOW: u32 = WM_APP + 3;
const WM_CTRL: u32 = WM_APP + 4;
/// A press shorter than this is a tap, not a hold.
const TAP_MS: u32 = 350;
/// How long a press of the talk key waits for another key before the panel shows.
const QUIET_MS: u32 = 200;
const WM_FIELD: u32 = WM_APP + 5;
/// The timer that brings back news that found the window busy.
const RETRY: usize = 90;
// no key is registered for this: the test scripts post it, the keyboard goes through the hook
const TOGGLE: i32 = 1;
const ESCAPE: i32 = 2;
/// The key chosen for throwing a dictation away (Esc unless changed).
const CANCEL: i32 = 3;
const AGAIN: i32 = 4;
/// The shortcut that translates the clipboard, when it is not Right Ctrl + →.
const CLIP: i32 = 5;
/// The talk key is still down from a press that went hands-free with Shift: a letter now means it was a shortcut.
static FRESH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The top of the screen the panel opened on.
static WORK_TOP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Windows hands out posted messages before mouse clicks, so a backlog of them leaves every
/// button dead. Only one "there is news" message is ever waiting.
static NEWS: AtomicBool = AtomicBool::new(false);
/// A download, a file or a folder move changed what the settings window shows.
pub(crate) static PAGE_NEWS: AtomicBool = AtomicBool::new(false);
/// A repaint of the settings window is already on its way.
pub(crate) static PAGE_DUE: AtomicBool = AtomicBool::new(false);

pub(crate) fn news(hwnd: isize) {
    if !NEWS.swap(true, Ordering::SeqCst) && unsafe { PostMessageW(hwnd as HWND, WM_ENGINE, 0, 0) } == 0 {
        NEWS.store(false, Ordering::SeqCst);
    }
}

/// Closing a microphone can take a while on some devices, so the window never waits for it.
fn release(mic: Option<audio::Mic>) {
    mute::back();
    if let Some(m) = mic {
        m.paused.store(true, Ordering::Relaxed); // nothing more of it is sent
        std::thread::spawn(move || drop(m));
    }
}
/// Explorer sends this when it restarts, and the tray icon has to come back.
static TASKBAR: AtomicU32 = AtomicU32::new(0);

/// Work that runs a message loop of its own, so it happens outside the borrow of the app.
enum After {
    OpenFile,
    Subtitles,
    FontFile,
    Import,
    ChooseFolder,
    ChooseOut,
    ExportHistory,
    SaveAudio(String),
}

/// Which list the floating menu shows.
#[derive(Clone, Copy)]
enum Menu { Tray, Language, Mic, Silence, Files, Translate, From, To, Into }

/// Set by "All languages" in the translation menu.
static EVERY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Offered without asking for all of them.
const COMMON: [&str; 10] = ["en", "fa", "ar", "tr", "az", "ru", "de", "fr", "es", "zh"];

/// Choices for "stop after silence", in seconds; 0 never stops.
const SILENCE: [u32; 5] = [0, 3, 5, 10, 20];

fn silence_name(seconds: u32) -> String {
    if seconds == 0 { "Off".into() } else { format!("After {seconds} seconds") }
}

struct App {
    main: HWND,
    page: HWND,
    popup: HWND,
    painter: Painter,
    cfg: Config,
    shared: Arc<Mutex<Shared>>,
    tx: Sender<Cmd>,
    files: Sender<jobs::Request>,
    /// Files picked or dropped that wait for Start.
    staged: Vec<PathBuf>,
    status: String,

    // the panel
    mic: Option<audio::Mic>,
    visible: bool,
    finishing: bool,
    /// Counts dictations: a new one may start while the last is still being written.
    utterance: u64,
    /// Where each dictation that is being written has to go.
    pending: HashMap<u64, HWND>,
    target: HWND,
    since: Instant,
    spoken: Duration,
    message: String,
    centre: i32,
    bottom: i32,
    /// Scale of the monitor the panel is on.
    ps: f32,
    hits: Vec<(Area, Hit)>,
    born: Instant,
    /// The picture behind the panel, the window that was in front then, and when to take it again.
    back: Option<Backdrop>,
    back_of: HWND,
    regrab: Option<Instant>,
    /// The language recognised last (automatic mode).
    heard: String,
    /// The spoken commands of this dictation's languages.
    commands: dictagram::asr::Spoken,
    /// The language whose commands Settings lists.
    /// "What you can say" is open, and its list of languages.
    say_open: bool,
    say_picking: bool,
    /// The Font page is open.
    fonts_open: bool,
    /// The language in the pill: (the one before, the one now).
    pill: (String, String),
    swapped: Instant,
    copied: Option<Instant>,

    // the talk key
    /// The talk key is down since (Windows' milliseconds): its release says what was meant.
    down: Option<u32>,
    /// Pressed while hands-free: its release finishes, unless it turns out to be a shortcut.
    stopping: bool,
    /// The mouse was used with the key down.
    spoiled: bool,
    /// Recording already, but not yet shown: the press may still turn out to be a shortcut.
    quiet: bool,
    /// One short tap happened, waiting for the second.
    tap: bool,
    /// Hands-free: stays open until the next press.
    latched: bool,

    // the menu
    menu: Vec<popup::Entry>,
    menu_kind: Menu,
    menu_hits: Vec<(Area, usize)>,
    menu_back: Option<Backdrop>,
    menu_at: (i32, i32),
    menu_born: Instant,
    menu_closed: Option<Instant>,
    menu_open: bool,
    menu_s: f32,
    /// The settings row that opened it.
    menu_from: Option<Item>,
    hover: usize,

    // the settings window
    s: f32,
    glass: bool,
    tab: Tab,
    scroll: f32,
    full: f32,
    /// The Languages page's last reading of the disk.
    listed: std::cell::RefCell<Option<(Instant, page::Listing)>>,
    /// Which AI agents are here and connected, read when their page is opened.
    agents: Vec<(u8, dictagram::agents::State)>,
    /// "Other key" is waiting for one.
    capturing_talk: bool,
    capturing_cancel: bool,
    capturing_again: bool,
    capturing_clip: bool,
    /// The Translate page's text and answer.
    desk: settings::translate_ui::Desk,
    /// The downloaded translation languages, as last read from the disk.
    translations: std::cell::RefCell<Option<(Instant, Vec<(&'static str, String, u64)>)>>,
    /// What the words being said mean in the other language: (dictation, text).
    translated: (u64, String),
    /// The words last sent to be translated while speaking.
    asked: (u64, String),
    /// The last words dictated, for pasting them again.
    last: String,
    page_hits: Vec<(Area, Item)>,
    page_hover: Option<Item>,
    /// A switch on its way to the other side.
    flip: Option<(Item, Instant)>,
    entered: Instant,
    onboard: Option<settings::onboard::Onboard>,
    query: String,
    words: words::Sheet,
    board: downloads::Board,
    history: Vec<history::Entry>,
    /// When something was last heard, and how long the text was then (for stop after silence).
    heard_at: (Instant, usize),
    /// When the panel was last put back in front.
    raised: Instant,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

fn with(f: impl FnOnce(&mut App) -> Option<After>) -> Option<After> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().and_then(f)))
}

fn paused(mic: &Option<audio::Mic>) -> bool {
    mic.as_ref().is_some_and(|m| m.paused.load(Ordering::Relaxed))
}

/// The short name of the model that writes a language, such as "en-fa".
fn model_name(code: &str) -> String {
    let pack = dictagram::asr::pack_for(&dictagram::models_dir(), code);
    pack.and_then(|p| p.file_stem().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default()
}

/// Under a language that has several models: each one, to choose right there.
fn model_entries(list: &mut Vec<popup::Entry>, i: usize, code: &str, parked: bool) {
    let dir = dictagram::models_dir();
    let own: Vec<(usize, &str)> = download::PACKS.iter().enumerate()
        .filter(|(_, p)| dir.join(p.0).exists() && p.0.trim_end_matches(".tzf").split('-').any(|c| c == code))
        .map(|(n, p)| (n, p.0))
        .collect();
    if own.len() < 2 {
        return;
    }
    let used = model_name(code);
    for (n, file) in own {
        let stem = file.trim_end_matches(".tzf");
        let names: Vec<&str> = stem.split('-').map(language_name).collect();
        let label = if names.len() == 1 { format!("{} only", names[0]) } else { names.join(" + ") };
        let mut e = popup::entry(1000 + i as u32 * 100 + n as u32, &label, stem == used);
        (e.indent, e.dim, e.tag) = (true, parked, stem.into());
        list.push(e);
    }
}

fn scale_of(monitor: HMONITOR) -> f32 {
    let (mut x, mut y) = (96u32, 96u32);
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x as f32 / 96.0
}

/// The work area of the monitor that holds the point.
fn work_area(x: i32, y: i32) -> RECT {
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<MONITORINFO>() as u32;
    unsafe { GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut info) };
    info.rcWork
}

impl App {
    fn forced(&self) -> Option<String> {
        (!self.cfg.lang.is_empty()).then(|| self.cfg.lang.clone())
    }

    fn register(&mut self) {
        sys::set_talk_key(&self.cfg.talk_key);
        sys::hook_right_ctrl(self.main, WM_CTRL as i32);
        self.bind_again();
        self.bind_clip();
        overlay::look(&self.cfg.panel_style, self.cfg.panel_top, self.cfg.motion);
        worker::KEEP_READY.store(self.cfg.keep_ready, Ordering::SeqCst);
        worker::RECORD.store(self.cfg.history && self.cfg.keep_audio > 0, Ordering::SeqCst);
    }

    /// False when another program already holds the combination.
    fn bind_again(&self) -> bool {
        // Right Ctrl + ← is the hook's to watch; anything else is a shortcut Windows holds for us
        let arrow = (self.cfg.again_mods, self.cfg.again_vk) == (0, sys::AGAIN_ARROW);
        sys::arrow_again(arrow);
        unsafe {
            UnregisterHotKey(self.main, AGAIN);
            arrow || self.cfg.again_vk == 0 || RegisterHotKey(self.main, AGAIN, self.cfg.again_mods | MOD_NOREPEAT, self.cfg.again_vk) != 0
        }
    }

    /// False when another program already holds the combination.
    fn bind_clip(&self) -> bool {
        let arrow = (self.cfg.clip_mods, self.cfg.clip_vk) == (0, sys::CLIP_ARROW);
        sys::arrow_clip(arrow);
        unsafe {
            UnregisterHotKey(self.main, CLIP);
            arrow || self.cfg.clip_vk == 0 || RegisterHotKey(self.main, CLIP, self.cfg.clip_mods | MOD_NOREPEAT, self.cfg.clip_vk) != 0
        }
    }

    /// What was copied, in the other language, back on the clipboard.
    fn clip_translate(&mut self) {
        use dictagram::translate as tr;
        if self.visible {
            return;
        }
        let Some(text) = sys::clipboard_text(self.main).map(|t| t.replace('\r', "")).filter(|t| !t.trim().is_empty()) else {
            return self.toast("Copy some text first, then translate it.");
        };
        if text.chars().count() > 20_000 {
            return self.toast("That is too long. Paste it on the Translate page.");
        }
        // into the page's language; what is already in it goes back into your own
        let from = tr::guess(&text);
        let mut to = tr::known(&self.cfg.tab_to).unwrap_or("en");
        if to == from {
            to = self.spoken().into_iter().find(|c| *c != from).unwrap_or(if from == "en" { "fa" } else { "en" });
        }
        let dir = tr::dir();
        if !tr::has(&dir, from) || !tr::has(&dir, to) {
            self.fetch_translation(&[from, to]);
            return self.toast(&format!("Downloading {} and {}. Try again when they are ready.", language_name(from), language_name(to)));
        }
        let how = worker::how(&self.cfg, "best");
        let to = tr::localized(to, &self.cfg.translate_variant).to_string();
        if translator::ask(translator::Ask::Clip { from, to, text, how }) {
            self.toast("Translating\u{2026}");
        }
    }

    fn clip_done(&mut self, said: &str, out: Result<String, String>) {
        let note = match out {
            Ok(text) if sys::deliver(self.main, &text, false, false) => {
                if self.cfg.history {
                    history::add(&mut self.history, &text, said, "", self.cfg.keep_audio as usize);
                    self.refresh();
                }
                "Translated. Press Ctrl + V to paste it.".to_string()
            }
            Ok(_) => "The clipboard is busy, the translation was not copied.".into(),
            Err(e) => format!("Not translated: {e}"),
        };
        if self.visible { self.balloon(&note) } else { self.toast(&note) }
    }

    /// What the words on screen say in the chosen language; asks again as they change.
    fn live_translation(&mut self, words: &[(String, dictagram::asr::Kind, bool)]) -> String {
        use dictagram::translate as tr;
        if !self.cfg.translate_live || self.cfg.translate_to.is_empty() || words.is_empty() {
            return String::new();
        }
        let said = jobs::plain(words);
        if self.asked.0 != self.utterance || self.asked.1 != said {
            let spoken = if self.heard.contains('-') { None } else { tr::known(&self.heard) };
            let to = tr::localized(&self.cfg.translate_to, &self.cfg.translate_variant).to_string();
            translator::ask(translator::Ask::Live { id: self.utterance, spoken, text: said.clone(), to, how: worker::how(&self.cfg, "balanced") });
            self.asked = (self.utterance, said);
        }
        if self.translated.0 == self.utterance { self.translated.1.clone() } else { String::new() }
    }

    fn again(&mut self) {
        if self.visible {
            return;
        }
        let kept = || self.history.iter().rev().find(|e| !e.text.is_empty()).map(|e| e.text.clone());
        let Some(text) = Some(self.last.clone()).filter(|t| !t.is_empty()).or_else(kept) else {
            return self.toast("Nothing dictated yet.");
        };
        let window = unsafe { GetForegroundWindow() };
        if window == self.page || sys::out_of_reach(window) {
            if sys::deliver(self.main, &text, false, false) {
                self.toast("Copied. Press Ctrl + V.");
            }
        } else {
            // a space after the last paste, as between two dictations
            let spaced = sys::follows_on(window) && text.starts_with(char::is_alphanumeric);
            let text = if spaced { format!(" {text}") } else { text };
            if sys::put(self.main, &text, &self.cfg.paste_way, self.cfg.keep_clipboard, false, field::missed) {
                sys::pasted(window);
            } else {
                self.toast("The clipboard is busy, the text was not copied.");
            }
        }
    }

    /// One repaint of the settings window, after any mouse or key that is waiting.
    fn refresh(&self) {
        self.listed.borrow_mut().take();
        if !PAGE_DUE.swap(true, Ordering::SeqCst) {
            unsafe { SetTimer(self.page, 7, 1, None) };
        }
    }

    /// Starts listening, also while the previous dictation is still being written.
    fn start(&mut self) {
        drop(TAIL.lock()); // the previous sentence is queued first
        if self.visible && !self.finishing {
            return;
        }
        let open = self.visible;
        self.close_menu();
        // a chosen language whose model has gone falls back to Auto-Detect, rather than failing every time
        if !self.cfg.lang.is_empty() && !sys::installed().contains(&self.cfg.lang) {
            self.cfg.lang.clear();
        }
        self.utterance += 1;
        {
            let mut s = self.shared.lock().unwrap();
            s.words.clear();
            s.lang.clear();
            (s.sure, s.polishing, s.words_of) = (false, false, self.utterance);
        }
        self.commands = dictagram::asr::Spoken::new(&self.cfg.command_langs());
        let _ = self.tx.send(Cmd::Start { id: self.utterance, forced: self.forced(), mixed: self.cfg.mixed, paragraphs: self.cfg.paragraphs, words: sys::phrases(), langs: self.cfg.usable() });
        self.message.clear();
        self.heard_at = (Instant::now(), 0);
        match audio::start(self.tx.clone(), &self.cfg.mic) {
            Ok(m) => {
                self.mic = Some(m);
                if !self.quiet {
                    self.announce();
                }
            }
            Err(e) => self.message = e,
        }
        (self.visible, self.finishing, self.since, self.spoken) = (true, false, Instant::now(), Duration::ZERO);
        (self.latched, self.tap, self.down, self.stopping, self.spoiled) = (true, false, None, false, false);
        (self.pill, self.copied) = (Default::default(), None);
        self.heard.clear();
        (self.translated, self.asked) = Default::default();
        jobs::DICTATING.store(true, Ordering::SeqCst);
        field::warm_up(if self.cfg.paste { self.seek() } else { field::Seek::Off });
        unsafe {
            self.target = GetForegroundWindow();
            for timer in [2, 3, 4] {
                KillTimer(self.main, timer);
            }
            if !open {
                self.aim(self.target);
                // take the picture of what is behind before the panel covers it
                if IsWindowVisible(self.main) != 0 {
                    ShowWindow(self.main, SW_HIDE);
                    DwmFlush();
                }
                self.grab();
                self.born = Instant::now();
            }
            if self.cfg.cancel_vk != 0 {
                RegisterHotKey(self.main, CANCEL, self.cfg.cancel_mods | MOD_NOREPEAT, self.cfg.cancel_vk);
            }
            SetTimer(self.main, 1, 16, None);
            if self.quiet {
                SetTimer(self.main, 8, QUIET_MS, None);
                return;
            }
            self.paint();
            if !self.unseen() {
                ShowWindow(self.main, SW_SHOWNOACTIVATE);
            }
        }
        sys::raise(self.main);
        self.raised = Instant::now();
    }

    /// Where the panel and its notes stand: the foot of the screen that holds `window`.
    fn aim(&mut self, window: HWND) {
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<MONITORINFO>() as u32;
        let monitor = unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) };
        unsafe { GetMonitorInfoW(monitor, &mut info) };
        self.ps = scale_of(monitor) * self.cfg.panel_scale();
        self.centre = (info.rcWork.left + info.rcWork.right) / 2;
        WORK_TOP.store(info.rcWork.top, Ordering::SeqCst);
        self.bottom = info.rcWork.bottom - (24.0 * self.ps) as i32;
    }

    /// The sound and the hush that say listening has begun.
    fn announce(&self) {
        if self.cfg.sounds {
            sys::tick(true);
        }
        if self.cfg.mute {
            mute::quiet(if self.cfg.sounds { 180 } else { 0 });
        }
    }

    /// The talk key turned out to be meant for talking: show the panel now.
    fn reveal(&mut self) {
        unsafe { KillTimer(self.main, 8) };
        if !std::mem::take(&mut self.quiet) || !self.visible {
            return;
        }
        if self.mic.is_some() {
            self.announce();
        }
        self.born = Instant::now();
        self.paint();
        if self.unseen() {
            return;
        }
        unsafe { ShowWindow(self.main, SW_SHOWNOACTIVATE) };
        sys::raise(self.main);
        self.raised = Instant::now();
    }

    /// The picture behind the panel, for the glass.
    fn grab(&mut self) {
        let k = |v: f32| (v * self.ps).ceil() as i32;
        let (w, h) = (k(overlay::WIDTH), k(overlay::TALLEST));
        self.back = Backdrop::grab(self.centre - w / 2, self.bottom - h, w, h + k(24.0));
        self.back_of = unsafe { GetForegroundWindow() };
        self.regrab = None;
    }

    /// Another window came forward while the panel is open: the glass has to show that one.
    fn follow(&mut self) {
        let front = unsafe { GetForegroundWindow() };
        // it stays in front of everything, also of windows that put themselves there after it
        if !self.menu_open && (front != self.back_of || self.raised.elapsed() >= Duration::from_millis(400)) {
            self.raised = Instant::now();
            sys::raise(self.main);
        }
        if front != self.back_of {
            self.back_of = front;
            self.regrab = Some(Instant::now() + Duration::from_millis(350));
        }
        if self.regrab.is_some_and(|t| Instant::now() >= t) {
            self.regrab = None;
            // left out of captures for one frame, so it can see what is under itself
            unsafe {
                if SetWindowDisplayAffinity(self.main, WDA_EXCLUDEFROMCAPTURE) != 0 {
                    DwmFlush();
                    self.grab();
                    SetWindowDisplayAffinity(self.main, WDA_NONE);
                }
            }
        }
    }

    /// The talk key. What a tap and a hold do is the person's choice (`cfg.talk_mode`); `at` is
    /// when it happened, so that a slow start never turns a hold into a tap.
    fn ctrl(&mut self, what: usize, at: u32) {
        let at = if at == 0 { unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() } } else { at };
        match what {
            0 => {
                FRESH.store(false, Ordering::SeqCst);
                if std::mem::take(&mut self.stopping) {
                    return self.finish();
                }
                let Some(since) = self.down.take() else { return };
                let brief = at.wrapping_sub(since) < TAP_MS;
                let mode = self.cfg.talk_mode.clone();
                // Ctrl + click or Ctrl + wheel: nothing was meant to be said
                if std::mem::take(&mut self.spoiled) && (brief || mode == "tap") && self.shared.lock().unwrap().words.is_empty() {
                    return self.cancel();
                }
                // a first tap of "tap twice" stays unseen until the second one
                if brief && mode == "double" {
                    unsafe { KillTimer(self.main, 8) };
                } else if !(brief && mode == "hold") {
                    self.reveal();
                }
                match mode.as_str() {
                    "tap" => self.latched = true,
                    "hold" if brief => self.cancel(),
                    "double" if brief => {
                        self.tap = true;
                        unsafe { SetTimer(self.main, 3, 400, None) };
                    }
                    "tap-hold" if brief => self.latched = true,
                    _ => self.finish(),
                }
            }
            2 => {
                self.stopping = false;
                if FRESH.swap(false, Ordering::SeqCst) && self.shared.lock().unwrap().words.is_empty() {
                    return self.cancel();
                }
                if self.down.take().is_some() {
                    self.cancel();
                }
            }
            // while holding: Shift or Print Screen; repeats find nothing left to do
            4 => {
                self.stopping = false;
                if self.down.take().is_some() {
                    self.latched = true;
                    FRESH.store(true, Ordering::SeqCst);
                    self.reveal();
                }
            }
            5 => (self.stopping, self.spoiled) = (false, true),
            // Right Ctrl + ←
            7 => self.again(),
            // Right Ctrl + →
            8 => self.clip_translate(),
            _ if !self.visible || self.finishing => {
                self.quiet = what == 1 && !self.visible;
                self.start();
                if what == 3 {
                    FRESH.store(true, Ordering::SeqCst);
                }
                if what == 1 {
                    (self.latched, self.down) = (false, Some(at));
                }
            }
            _ if self.tap => {
                (self.tap, self.latched) = (false, true);
                unsafe { KillTimer(self.main, 3) };
                self.reveal();
            }
            _ if self.latched => self.stopping = true,
            _ => {}
        }
    }

    fn finish(&mut self) {
        if !self.visible || self.finishing {
            return;
        }
        if !paused(&self.mic) {
            self.spoken += self.since.elapsed();
        }
        self.since = Instant::now();
                self.finishing = true;
        self.pending.insert(self.utterance, self.target);
        let sounds = self.cfg.sounds && self.mic.is_some();
        let (mic, tx, id) = (self.mic.take(), self.tx.clone(), self.utterance);
        // off the UI thread: the microphone hears the last syllable before it closes
        std::thread::spawn(move || { let tail = TAIL.lock(); drop(mic); mute::back(); let _ = tx.send(Cmd::Stop(id)); drop(tail); if sounds { sys::tick(false); } });
        self.paint();
    }

    /// Hands-free ends by itself once nothing new has been heard for the chosen time.
    fn auto_stop(&mut self) {
        if self.cfg.auto_stop == 0 || !self.latched || self.finishing || self.mic.is_none() || paused(&self.mic) {
            self.heard_at.0 = Instant::now();
            return;
        }
        let length: usize = self.shared.lock().unwrap().words.iter().map(|w| w.0.len()).sum();
        if length != self.heard_at.1 || f32::from_bits(audio::LEVEL.load(Ordering::Relaxed)) > 0.25 {
            self.heard_at = (Instant::now(), length);
        } else if self.heard_at.0.elapsed() >= Duration::from_secs(self.cfg.auto_stop as u64) {
            self.finish();
        }
    }

    /// Says so in the panel when nothing can be coming from the microphone.
    fn check_mic(&mut self) {
        let Some(mic) = self.mic.as_ref().filter(|_| !self.finishing) else { return };
        match mic.trouble() {
            Some(trouble) => self.message = trouble.into(),
            None if self.message.starts_with("The microphone") => self.message.clear(),
            None => {}
        }
    }

    fn cancel(&mut self) {
        worker::CANCELLED.store(self.utterance, Ordering::SeqCst); // the engine drops what is left of it
        release(self.mic.take());
        self.pending.remove(&self.utterance);
        let _ = self.tx.send(Cmd::Cancel);
        self.hide();
    }

    /// The screen locks or the PC goes to sleep: the key's release will not arrive, and nobody
    /// should stay recorded behind a locked screen.
    fn away(&mut self) {
        sys::drop_hold();
        self.down = None;
        self.finish();
    }

    fn hide(&mut self) {
        release(self.mic.take());
        (self.visible, self.finishing) = (false, false);
        FRESH.store(false, Ordering::SeqCst);
        (self.down, self.tap, self.stopping, self.back) = (None, false, false, None);
        self.quiet = false;
        self.close_menu();
        jobs::DICTATING.store(false, Ordering::SeqCst);
        unsafe {
            for timer in [1, 2, 3, 8] {
                KillTimer(self.main, timer);
            }
            UnregisterHotKey(self.main, ESCAPE);
            UnregisterHotKey(self.main, CANCEL);
            ShowWindow(self.main, SW_HIDE);
        }
    }

    /// The panel is switched off; it still comes up to say that something is wrong.
    fn unseen(&self) -> bool {
        self.cfg.panel_style == "off" && self.message.is_empty()
    }

    fn paint(&mut self) {
        if self.unseen() {
            return;
        }
        if self.cfg.panel_style == "off" && !self.quiet {
            unsafe { ShowWindow(self.main, SW_SHOWNOACTIVATE) };
        }
        let (words, lang, sure, polishing) = {
            let s = self.shared.lock().unwrap();
            if s.words_of == self.utterance { (s.words.clone(), s.lang.clone(), s.sure, s.polishing) } else { Default::default() }
        };
        if !lang.is_empty() && (sure || !words.is_empty()) {
            self.heard = lang;
        }
        let name = match (self.cfg.lang.as_str(), self.heard.as_str()) {
            ("", "") => "Detecting\u{2026}",
            ("", heard) => language_name(heard),
            (chosen, _) => language_name(chosen),
        };
        if name != self.pill.1 {
            let name = name.to_string();
            self.pill = (std::mem::take(&mut self.pill.1), name);
            self.swapped = Instant::now();
        }
        let is_paused = paused(&self.mic);
        // spoken commands, carried out while you are still talking
        let live = if self.cfg.voice_commands && self.cfg.live_commands {
            dictagram::asr::live(&words, self.cfg.latin_digits, &self.commands)
        } else {
            dictagram::asr::Live { words, ..Default::default() }
        };
        let translated = self.live_translation(&live.words);
        let view = overlay::View {
            translated,
            made: live.made,
            commands: live.commands,
            language: self.pill.1.clone(),
            was: self.pill.0.clone(),
            swap: if self.cfg.motion { (self.swapped.elapsed().as_secs_f32() / 0.35).min(1.0) } else { 1.0 },
            age: self.born.elapsed().as_secs_f32(),
            copied: self.copied.is_some_and(|t| t.elapsed() < Duration::from_millis(1400)),
            words: live.words,
            ms: if self.finishing || is_paused { self.spoken.as_millis() } else { (self.spoken + self.since.elapsed()).as_millis() },
            level: f32::from_bits(audio::LEVEL.load(Ordering::Relaxed)),
            paused: is_paused,
            finishing: self.finishing,
            polishing,
            clock: self.since.elapsed().as_secs_f32(),
            message: self.message.clone(),
            into: self.into_label(),
            update: update::waiting().is_some(),
        };
        // slides up into place when it opens
        let left = if self.cfg.motion { 1.0 - (self.born.elapsed().as_secs_f32() / 0.22).min(1.0) } else { 0.0 };
        let drop = (left * left * left * 28.0 * self.ps) as i32;
        let behind = self.back.as_ref().map(|b| (b, self.centre, self.bottom + drop));
        let (pix, hits) = overlay::draw(&mut self.painter, &view, self.ps, behind);
        self.hits = hits;
        #[cfg(feature = "uitest")]
        sys::probe("panel.txt", &self.hits.iter().map(|(a, h)| format!("{h:?}\t{}\t{}\n", a[0] + a[2] / 2.0, a[1] + a[3] / 2.0)).collect::<String>());
        let y = if self.cfg.panel_top {
            WORK_TOP.load(Ordering::SeqCst) + ((8.0 - overlay::empty_above()) * self.ps) as i32 - drop
        } else {
            self.bottom - pix.height() as i32 + drop
        };
        canvas::present(self.main, &pix, self.centre - pix.width() as i32 / 2, y, (255.0 * (1.0 - left * left)) as u8);
    }

    /// Puts a language away, or brings it back.
    pub(crate) fn archive(&mut self, code: &'static str) {
        let mut list: Vec<String> = self.cfg.archived.split(',').filter(|c| !c.is_empty()).map(String::from).collect();
        if let Some(i) = list.iter().position(|c| c == code) {
            list.remove(i);
        } else if self.cfg.active().len() <= 1 {
            self.status = "Keep at least one language active".into();
            return;
        } else {
            list.push(code.into());
            self.cfg.file_langs = self.cfg.file_langs.split(',').filter(|c| *c != code).collect::<Vec<_>>().join(",");
            if self.cfg.lang == code {
                self.cfg.lang.clear();
            }
        }
        self.cfg.archived = list.join(",");
        self.set_language(self.cfg.lang.clone());
    }

    fn set_language(&mut self, code: String) {
        self.cfg.lang = code;
        self.cfg.save();
        if self.visible {
            self.commands = dictagram::asr::Spoken::new(&self.cfg.command_langs());
            let _ = self.tx.send(Cmd::Language(self.forced()));
            self.paint();
        }
        self.refresh();
    }

    /// The small note that says where the text went; gone after a moment.
    fn toast(&mut self, message: &str) {
    #[cfg(feature = "uitest")]
    sys::note("toast.txt", &format!("{message}\n"));
        self.hits.clear();
        // a note may come before the first dictation, or for a window on another screen
        if !self.visible {
            self.aim(unsafe { GetForegroundWindow() });
        }
        unsafe {
            ShowWindow(self.main, SW_HIDE);
            DwmFlush();
        }
        let size = overlay::toast(&mut self.painter, message, self.ps, None);
        let (w, h) = (size.width() as i32, size.height() as i32);
        let back = Backdrop::grab(self.centre - w / 2, self.bottom - h, w, h);
        let behind = back.as_ref().map(|b| (b, self.centre, self.bottom));
        let pix = overlay::toast(&mut self.painter, message, self.ps, behind);
        canvas::present(self.main, &pix, self.centre - w / 2, self.bottom - h, 255);
        unsafe {
            ShowWindow(self.main, SW_SHOWNOACTIVATE);
            sys::raise(self.main);
            SetTimer(self.main, 4, 2600, None);
        }
    }

    fn seek(&self) -> field::Seek {
        match (self.cfg.find_box, self.cfg.largest_box) {
            (false, _) => field::Seek::Off,
            (true, false) => field::Seek::Lowest,
            (true, true) => field::Seek::Largest,
        }
    }

    fn tidy(&self, text: &str) -> String {
        let commands = self.cfg.voice_commands.then(|| dictagram::asr::Spoken::new(&self.cfg.command_langs()));
        dictagram::asr::tidy(text, self.cfg.no_period, self.cfg.latin_digits, commands.as_ref())
    }

    /// Puts a finished dictation where it belongs: typed if something takes text, else copied.
    fn deliver(&mut self, id: u64, target: HWND, text: &str, said: &str, audio: &str) -> bool {
        // a translation had its commands applied already, in the language spoken
        let tidied = if self.cfg.translate_to.is_empty() && said.is_empty() { self.tidy(text) } else { text.to_owned() };
        let text = tidied.as_str();
        if self.cfg.history && (!text.is_empty() || !audio.is_empty()) {
            history::add(&mut self.history, text, said, audio, self.cfg.keep_audio as usize);
        } else {
            history::discard(audio);
        }
        if text.is_empty() {
            return false;
        }
        self.last = text.to_owned();
        unsafe {
            if !target.is_null() && IsWindow(target) != 0 && GetForegroundWindow() != target {
                SetForegroundWindow(target);
            }
        }
        // for a moment after one window hands over to another, none is in front
        let mut window = unsafe { GetForegroundWindow() };
        for _ in 0..20 {
            if !window.is_null() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            window = unsafe { GetForegroundWindow() };
        }
        // never into another program: the one it started in may refuse to come back to the front
        let paste = self.cfg.paste && !sys::strayed(target, window) && window != self.page && !sys::out_of_reach(window);
        let way = if paste { field::Way::Typed } else { field::Way::Copied };
        field::send(field::Job { id, window: window as isize, text: text.to_owned(), way, seek: self.seek(), before: None }, self.main, WM_FIELD);
        true
    }

    /// Closes the popup if it is still the one that was waiting for these words.
    fn put_away(&mut self, id: u64) {
        if id == self.utterance && self.finishing {
            self.hide();
        }
    }

    /// The text box has the keyboard, or there is none: the words are typed or copied.
    fn place(&mut self) {
        for field::Job { id, window, text, way, before, .. } in field::done() {
            // closed with Escape while the box was being looked for
            if worker::CANCELLED.load(Ordering::SeqCst) != id {
                self.put_away(id);
                self.type_out(window as HWND, &text, way, before);
            }
        }
        if field::lost() && self.cfg.paste_note {
            let note = "Not there? Press Ctrl + V.";
            if self.visible { self.balloon(note) } else { self.toast(note) }
        }
    }

    fn type_out(&mut self, window: HWND, text: &str, way: field::Way, before: Option<String>) {
        // the keyboard may have moved on while the box was being looked for
        let way = if unsafe { GetForegroundWindow() } == window { way } else { field::Way::Copied };
        let paste = way != field::Way::Copied;
        // Return is pressed only when the words are known to be in a box
        let enter = self.cfg.enter && way == field::Way::Typed;
        // a sentence that follows the last one gets a space, so the two don't stick together
        let spaced;
        let text = if paste && sys::follows_on(window) && text.starts_with(char::is_alphanumeric) {
            spaced = format!(" {text}");
            spaced.as_str()
        } else {
            text
        };
        let sent = if paste {
            sys::put(self.main, text, &self.cfg.paste_way, self.cfg.keep_clipboard && (way == field::Way::Typed || !self.cfg.paste_note), enter, field::missed)
        } else {
            sys::deliver(self.main, text, false, false)
        };
        if !sent {
            self.balloon("The clipboard is busy, the text was not copied.");
            return;
        }
        if paste && !enter {
            sys::pasted(window);
            // with Return pressed the box empties itself, so there is nothing to compare
            if self.cfg.paste_note && way == field::Way::Typed {
                if let Some(before) = before {
                    field::check(before, self.main, WM_FIELD);
                }
            }
        }
        if !self.cfg.paste_note {
            return;
        }
        let note = match way {
            field::Way::Typed => return,
            field::Way::Blind => "Not there? Press Ctrl + V.",
            field::Way::Copied => "Copied. Press Ctrl + V to paste it.",
        };
        if self.visible { self.balloon(note) } else { self.toast(note) }
    }

    fn balloon(&self, text: &str) {
        UPDATE_NOTICE.store(false, Ordering::SeqCst);
    #[cfg(feature = "uitest")]
    sys::note("balloon.txt", &format!("{text}\n"));
        let mut n = tray_data(self.main);
        n.uFlags = NIF_INFO;
        for (to, from) in n.szInfo.iter_mut().zip(text.encode_utf16().take(255)) {
            *to = from;
        }
        for (to, from) in n.szInfoTitle.iter_mut().zip("Dictagram".encode_utf16()) {
            *to = from;
        }
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &n) };
    }

    /// The engine or a download has news.
    fn update(&mut self) {
        let (results, error, notice) = {
            let mut s = self.shared.lock().unwrap();
            (std::mem::take(&mut s.results), std::mem::take(&mut s.error), s.notice.take())
        };
        let again = self.shared.lock().unwrap().again.take();
        let failed = !error.is_empty();
        for audio in std::mem::take(&mut self.shared.lock().unwrap().rescued) {
            history::add(&mut self.history, "", "", &audio, self.cfg.keep_audio as usize);
        }
        if let Some((audio, outcome)) = &again {
            match outcome {
                Ok(text) if !text.trim().is_empty() => {
                    if let Some(e) = self.history.iter_mut().find(|e| e.audio == *audio) {
                        e.text = text.clone();
                        e.said.clear();
                        history::save(&self.history);
                        self.status = "Written out again. Click the line to copy it.".into();
                    }
                }
                Ok(_) => self.status = "No words were heard in that recording.".into(),
                Err(e) => self.status = e.clone(),
            }
        }
        let page_news = again.is_some() || PAGE_NEWS.swap(false, Ordering::SeqCst) || !results.is_empty() || !error.is_empty() || notice.is_some();
        if !error.is_empty() {
            #[cfg(feature = "uitest")]
            sys::note("errors.txt", &format!("{error}\n"));
            if self.visible {
                self.message = error.clone();
                release(self.mic.take());
                self.finishing = true;
                unsafe { SetTimer(self.main, 2, 4000, None) };
            } else {
                self.balloon(&error);
            }
            self.status = error;
        }
        if let Some(n) = notice {
            self.balloon(&n);
            self.status = n;
        }
        self.mark_update();
        let mail = std::mem::take(&mut self.shared.lock().unwrap().translated);
        if mail.live.0 != 0 && mail.live.0 == self.utterance {
            self.translated = mail.live;
        }
        if let Some((id, out, done)) = mail.page {
            self.desk_answer(id, out, done);
        }
        if let Some((_, _, said, out)) = mail.clip {
            self.clip_done(&said, out);
        }
        self.desk_arrived();
        for (id, text, audio, said) in results {
            let Some(target) = self.pending.remove(&id) else {
                history::discard(&audio);
                continue;
            };
            // the popup stays until the words are placed, so a slow program never looks like a hang
            if !self.deliver(id, target, &text, &said, &audio) && !(failed && id == self.utterance) {
                self.put_away(id);
            }
        }
        // the popup repaints from its own timer; painting here as well only held back clicks
        if page_news {
            self.check_edit();
            self.refresh();
        }
    }

    /// Shows a waiting update: the dot on the tray icon, and once a notice that leads to About.
    fn mark_update(&mut self) {
        let news = update::waiting();
        let mut shown = TRAY_NEWS.lock().unwrap();
        if *shown != news {
            set_tray(self.main, NIM_MODIFY);
            *shown = news;
        }
        drop(shown);
        if let Some(n) = update::announce() {
            self.balloon(&n);
            UPDATE_NOTICE.store(true, Ordering::SeqCst);
        }
    }

    fn open_about(&mut self) {
        (self.tab, self.scroll) = (Tab::About, 0.0);
        self.show_page();
    }

    fn entries(&self, kind: Menu) -> Vec<popup::Entry> {
        let mut list = Vec::new();
        match kind {
            Menu::Mic => {
                list.push(popup::entry(200, "Windows default", self.cfg.mic.is_empty()));
                for (i, name) in audio::devices().iter().enumerate() {
                    list.push(popup::entry(201 + i as u32, name, *name == self.cfg.mic));
                }
                return list;
            }
            Menu::Silence => return SILENCE.iter().enumerate().map(|(i, &s)| popup::entry(300 + i as u32, &silence_name(s), s == self.cfg.auto_stop)).collect(),
            Menu::Files => return self.file_entries(),
            Menu::From | Menu::To | Menu::Into => return self.pick_entries(kind),
            Menu::Translate => {
                self.translate_entries(&mut list);
                return list;
            }
            _ => {}
        }
        let tray = matches!(kind, Menu::Tray);
        if tray {
            if let Some((version, ready)) = update::waiting() {
                let label = if ready { format!("Update to {version} and restart") } else { format!("Download version {version}") };
                list.extend([popup::entry(7, &label, false), popup::separator()]);
            }
            list.extend([popup::entry(1, "Start dictation", false), popup::entry(2, "Transcribe audio file\u{2026}", false)]);
            if !self.history.is_empty() {
                list.push(popup::entry(6, "Copy last dictation", false));
            }
            list.push(popup::separator());
        }
        if tray {
            self.translate_entries(&mut list);
            list.push(popup::separator());
        }
        list.push(popup::entry(100, "Auto-Detect", self.cfg.lang.is_empty()));
        let all = sys::languages();
        for parked in [false, true] {
            if parked && all.iter().any(|c| self.cfg.parked(c)) {
                list.push(popup::header("Archived"));
            }
            for (i, code) in all.iter().enumerate().filter(|(_, c)| self.cfg.parked(c) == parked) {
                let mut e = popup::entry(101 + i as u32, language_name(code), *code == self.cfg.lang);
                e.dim = parked;
                e.tag = model_name(code);
                list.push(e);
                if !tray {
                    model_entries(&mut list, i, code, parked);
                }
            }
        }
        list.push(popup::separator());
        if tray {
            list.extend([popup::entry(3, "Settings", false), popup::entry(4, "Quit Dictagram", false)]);
        } else {
            list.push(popup::entry(5, "Add languages\u{2026}", false));
        }
        list
    }

    /// The popup's translate button: the target, and how far its download is.
    fn into_label(&self) -> String {
        let code = self.cfg.translate_to.as_str();
        if code.is_empty() {
            return String::new();
        }
        let board = self.board.lock().unwrap();
        let waiting = board.iter().find(|(k, t)| k.ends_with("_out.ttpack") && t.done < t.total && !matches!(t.phase, downloads::Phase::Queued | downloads::Phase::Failed(_)));
        match waiting {
            Some((_, t)) => format!("\u{2193} {}%", t.done * 100 / t.total.max(1)),
            None => language_name(code).to_string(),
        }
    }

    /// The languages spoken here, as the translation files name them.
    fn spoken(&self) -> Vec<&'static str> {
        let all = sys::languages();
        all.iter().filter(|c| !self.cfg.parked(c)).flat_map(|c| c.split(['-', '_'])).filter_map(dictagram::translate::known).collect()
    }

    /// Off, the languages to translate into (the tag says what is still to fetch), then the tone.
    fn translate_entries(&self, list: &mut Vec<popup::Entry>) {
        use dictagram::translate as tr;
        let (dir, every) = (tr::dir(), EVERY.load(Ordering::Relaxed));
        let board = self.board.lock().unwrap();
        let spoken = self.spoken();
        list.push(popup::header("Translate to"));
        list.push(popup::entry(400, "Off", self.cfg.translate_to.is_empty()));
        // what is on this PC comes first, as in the lists on the Translate page
        let mut all: Vec<(usize, &str, bool)> = tr::languages().enumerate().map(|(i, code)| (i, code, tr::has(&dir, code))).collect();
        all.sort_by_key(|l| !l.2);
        for (i, code, ready) in all {
            if !every && !ready && code != self.cfg.translate_to && !COMMON.contains(&code) {
                continue;
            }
            let mut e = popup::entry(401 + i as u32, language_name(code), code == self.cfg.translate_to);
            // everything a choice of this language would fetch, the spoken ones included
            let files: std::collections::BTreeMap<&str, u64> = spoken.iter().chain([&code]).flat_map(|c| tr::lacking(&dir, c)).map(|p| (p.0, p.1 as u64)).collect();
            if !files.is_empty() {
                e.tag = match downloads::translation_key(code).and_then(|k| board.get(k)) {
                    Some(t) => format!("{}%", t.done * 100 / t.total.max(1)),
                    None => format!("\u{2193} {} MB", files.values().sum::<u64>() >> 20),
                };
            }
            list.push(e);
        }
        if !every {
            list.push(popup::entry(489, "All languages\u{2026}", false));
        }
        list.push(popup::header("Tone"));
        for (id, label, value) in [(490, "Automatic", ""), (491, "Informal", "informal"), (492, "Formal", "formal")] {
            list.push(popup::entry(id, label, self.cfg.translate_tone == value));
        }
    }

    /// Turns translation on and fetches what it lacks: the target and the languages spoken.
    fn translate_into(&mut self, index: Option<usize>) {
        use dictagram::translate as tr;
        let code = index.and_then(|i| tr::languages().nth(i));
        self.cfg.translate_to = code.unwrap_or("").into();
        self.cfg.save();
        let Some(code) = code else { return };
        let mut wanted = self.spoken();
        wanted.push(code);
        self.fetch_translation(&wanted);
    }

    /// Downloads what is missing of these languages, saying when each is ready.
    pub(crate) fn fetch_translation(&self, wanted: &[&'static str]) {
        let dir = dictagram::translate::dir();
        let mut wanted: Vec<&str> = wanted.iter().copied().filter(|c| !dictagram::translate::has(&dir, c)).collect();
        wanted.sort_unstable();
        wanted.dedup();
        for c in wanted {
            let (shared, hwnd, name) = (self.shared.clone(), self.main as isize, language_name(c).to_string());
            let progress = move || {
                PAGE_NEWS.store(true, Ordering::SeqCst);
                news(hwnd);
            };
            downloads::start_translation(&self.board, c, progress, move |result| {
                let said = match result {
                    Ok(()) => format!("{name} translation is ready"),
                    Err(e) => format!("Translation download stopped: {e}"),
                };
                shared.lock().unwrap().notice = Some(said);
                news(hwnd);
            });
        }
    }

    fn draw_menu(&mut self) -> popup::Drawn {
        let (at, work) = (self.menu_at, work_area(self.menu_at.0, self.menu_at.1));
        // towards whichever side has more room
        let down = work.bottom - at.1 > at.1 - work.top;
        let tallest = if down { work.bottom - at.1 } else { at.1 - work.top };
        popup::draw(&mut self.painter, &self.menu, self.hover, self.menu_s, tallest as f32, self.menu_back.as_ref(), |w, h| {
            let y = if down { at.1.min(work.bottom - h) } else { at.1 - h };
            (at.0.min(work.right - w).max(work.left), y.max(work.top))
        })
    }

    /// Opens the menu at (x, bottom) in screen pixels: above that point, or below it if there is more room.
    fn open_menu(&mut self, kind: Menu, x: i32, bottom: i32) {
        self.close_menu();
        self.menu_from = None;
        (self.menu, self.menu_kind) = (self.entries(kind), kind);
        (self.menu_at, self.hover) = ((x, bottom), usize::MAX);
        self.menu_s = scale_of(unsafe { MonitorFromPoint(POINT { x, y: bottom }, MONITOR_DEFAULTTONEAREST) });
        // a first pass finds where it will be, so the picture behind it can be taken
        let first = self.draw_menu();
        self.menu_back = Backdrop::grab(first.at.0, first.at.1, first.pix.width() as i32, first.pix.height() as i32);
        (self.menu_born, self.menu_open) = (Instant::now(), true);
        self.paint_menu();
        unsafe {
            RegisterHotKey(self.main, ESCAPE, MOD_NOREPEAT, VK_ESCAPE as u32);
            SetWindowPos(self.popup, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            SetTimer(self.main, 5, 16, None);
        }
    }

    fn paint_menu(&mut self) {
        let drawn = self.draw_menu();
        self.menu_hits = drawn.hits;
        #[cfg(feature = "uitest")]
        sys::probe("menu.txt", &self.menu_hits.iter().map(|(a, i)| format!("{}\t{}\t{}\n", self.menu[*i].id, a[0] + a[2] / 2.0, a[1] + a[3] / 2.0)).collect::<String>());
        let t = 1.0 - (self.menu_born.elapsed().as_secs_f32() / 0.18).min(1.0);
        let ease = 1.0 - t * t * t;
        let slide = ((1.0 - ease) * 12.0 * self.menu_s) as i32;
        let slide = if drawn.at.1 >= self.menu_at.1 { -slide } else { slide };
        canvas::present(self.popup, &drawn.pix, drawn.at.0, drawn.at.1 + slide, (255.0 * ease) as u8);
    }

    fn close_menu(&mut self) {
        if !std::mem::take(&mut self.menu_open) {
            return;
        }
        (self.menu_closed, self.menu_back) = (Some(Instant::now()), None);
        unsafe {
            KillTimer(self.main, 5);
            ShowWindow(self.popup, SW_HIDE);
            UnregisterHotKey(self.main, ESCAPE);
        }
    }

    /// While the menu is up: hover light, the opening motion, and a click outside closes it.
    fn watch_menu(&mut self) {
        let mut at = POINT { x: 0, y: 0 };
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe {
            GetCursorPos(&mut at);
            GetWindowRect(self.popup, &mut r);
        }
        let (x, y) = ((at.x - r.left) as f32, (at.y - r.top) as f32);
        let over = self.menu_hits.iter().find(|h| inside(h.0, x, y)).map_or(usize::MAX, |h| h.1);
        let pressed = [VK_LBUTTON, VK_RBUTTON].iter().any(|&k| unsafe { GetAsyncKeyState(k as i32) } < 0);
        let outside = at.x < r.left || at.x >= r.right || at.y < r.top || at.y >= r.bottom;
        let opening = self.menu_born.elapsed() < Duration::from_millis(220);
        if pressed && outside && !opening {
            self.close_menu();
        } else if opening || over != self.hover {
            self.hover = over;
            self.paint_menu();
        }
    }

    fn click_menu(&mut self, x: f32, y: f32) -> Option<After> {
        let i = self.menu_hits.iter().find(|h| inside(h.0, x, y))?.1;
        let id = self.menu.get(i)?.id;
        // the Translate page's lists of languages
        if id >= 50_000 {
            self.close_menu();
            self.pick_language(id);
            return None;
        }
        // the list stays open while you tick languages for a file, or choose a model
        if id >= 500 {
            self.pick_for_files(id);
            return None;
        }
        self.close_menu();
        match id {
            1 => {
                if !self.visible || self.finishing {
                    self.start();
                    self.target = null_mut(); // wherever the focus is when you finish
                }
            }
            2 => {
                (self.tab, self.scroll) = (Tab::Files, 0.0);
                self.show_page();
                return Some(After::OpenFile);
            }
            489 => {
                EVERY.store(true, Ordering::Relaxed);
                let (x, y) = self.menu_at;
                self.open_menu(Menu::Translate, x, y);
            }
            490..=492 => {
                self.cfg.translate_tone = ["", "informal", "formal"][(id - 490) as usize].into();
                self.cfg.save();
            }
            400..=482 => self.translate_into((id as usize).checked_sub(401)),
            3 => self.show_page(),
            7 => match update::waiting() {
                Some((_, true)) => update::install(update_news(self.main as isize)),
                _ => update::check(true, update_news(self.main as isize)),
            },
            4 => {
                self.keep_edits();
                unsafe {
                    Shell_NotifyIconW(NIM_DELETE, &tray_data(self.main));
                    PostQuitMessage(0);
                }
            }
            5 => {
                settings::translate_ui::TRANSLATION.store(false, std::sync::atomic::Ordering::Relaxed);
                (self.tab, self.scroll) = (Tab::Languages, 0.0);
                self.leave();
                self.show_page();
            }
            6 => {
                if let Some(e) = self.history.iter().rev().find(|e| !e.text.is_empty()) {
                    sys::deliver(self.main, &e.text, false, false);
                }
            }
            100 => self.set_language(String::new()),
            200..300 => {
                self.cfg.mic = if id == 200 { String::new() } else { audio::devices().get(id as usize - 201).cloned().unwrap_or_default() };
                self.cfg.save();
                self.refresh();
            }
            300..400 => {
                self.cfg.auto_stop = SILENCE.get(id as usize - 300).copied().unwrap_or(0);
                self.cfg.save();
                self.refresh();
            }
            n => {
                if let Some(code) = sys::languages().get((n - 101) as usize) {
                    self.set_language(code.clone());
                }
            }
        }
        None
    }

    /// Leaves the panel for the settings window without throwing away what was said.
    fn leave(&mut self) {
        if !self.visible || self.finishing {
            return;
        }
        if self.shared.lock().unwrap().words.is_empty() {
            self.cancel();
        } else {
            self.target = self.page; // never typed into our own window: copied, and kept in history
            self.finish();
        }
    }

    /// The Transcribe page's list: which languages a file is written in, and by which model.
    fn file_entries(&self) -> Vec<popup::Entry> {
        let all = sys::languages();
        let chosen: Vec<&str> = self.cfg.file_langs.split(',').filter(|c| all.iter().any(|h| h == c)).collect();
        let mut list = vec![popup::entry(500, "Auto-Detect", chosen.is_empty())];
        for parked in [false, true] {
            if parked && all.iter().any(|c| self.cfg.parked(c)) {
                list.push(popup::header("Archived"));
            }
            for (i, code) in all.iter().enumerate().filter(|(_, c)| self.cfg.parked(c) == parked) {
                let used = model_name(code);
                let mut e = popup::entry(501 + i as u32, language_name(code), chosen.contains(&code.as_str()));
                (e.dim, e.tag) = (parked, used.clone());
                list.push(e);
                model_entries(&mut list, i, code, parked);
            }
        }
        list.push(popup::separator());
        list.push(popup::entry(5, "Manage languages and models\u{2026}", false));
        list
    }

    fn pick_for_files(&mut self, id: u32) {
        let all = sys::languages();
        match id {
            500 => self.cfg.file_langs.clear(),
            501..1000 => {
                if let Some(code) = all.get(id as usize - 501) {
                    let mut on: Vec<&str> = self.cfg.file_langs.split(',').filter(|c| all.iter().any(|h| h == c)).collect();
                    match on.iter().position(|c| c == code) {
                        Some(i) => drop(on.remove(i)),
                        None => on.push(code),
                    }
                    self.cfg.file_langs = on.join(",");
                }
            }
            _ => {
                let (lang, pack) = ((id - 1000) / 100, (id - 1000) % 100);
                if let (Some(code), Some(p)) = (all.get(lang as usize), download::PACKS.get(pack as usize)) {
                    let _ = std::fs::write(dictagram::models_dir().join(format!("{code}.use")), p.0.trim_end_matches(".tzf"));
                }
            }
        }
        self.cfg.save();
        if id == 500 {
            self.close_menu();
        } else {
            self.menu = self.entries(self.menu_kind);
            self.paint_menu();
        }
        self.refresh();
    }

    fn click(&mut self, x: f32, y: f32) -> Option<After> {
        let hit = self.hits.iter().find(|h| inside(h.0, x, y))?.1;
        match hit {
            Hit::Cancel => self.cancel(),
            Hit::Send => self.finish(),
            Hit::Gear => {
                self.leave();
                if update::waiting().is_some() {
                    self.open_about();
                } else {
                    self.show_page();
                }
            }
            Hit::Translate => {
                if self.menu_closed.is_none_or(|t| t.elapsed() > Duration::from_millis(250)) {
                    EVERY.store(false, Ordering::Relaxed);
                    let button = self.hits.iter().find(|h| h.1 == Hit::Translate)?.0;
                    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                    unsafe { GetWindowRect(self.main, &mut r) };
                    let edge = |v: f32| (v * self.ps) as i32;
                    self.open_menu(Menu::Translate, r.left + button[0] as i32 - edge(16.0), r.top + button[1] as i32 + edge(10.0));
                }
            }
            Hit::Language => {
                // a click on the pill while the menu is up has just closed it
                if self.menu_closed.is_none_or(|t| t.elapsed() > Duration::from_millis(250)) {
                    let pill = self.hits.iter().find(|h| h.1 == Hit::Language)?.0;
                    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                    unsafe { GetWindowRect(self.main, &mut r) };
                    let edge = |v: f32| (v * self.ps) as i32;
                    self.open_menu(Menu::Language, r.left + pill[0] as i32 - edge(16.0), r.top + pill[1] as i32 + edge(10.0));
                }
            }
            Hit::Copy => {
                let heard = jobs::plain(&self.shared.lock().unwrap().words);
                let text = self.tidy(&heard);
                if sys::deliver(self.main, &text, false, false) {
                    self.copied = Some(Instant::now());
                }
                self.paint();
            }
            Hit::Pause => {
                if let Some(m) = &self.mic {
                    let was = m.paused.fetch_xor(true, Ordering::Relaxed);
                    if !was {
                        self.spoken += self.since.elapsed();
                        // paused: give everything heard so far the accurate pass
                        self.shared.lock().unwrap().polishing = true;
                        let _ = self.tx.send(Cmd::Flush);
                    }
                    self.since = Instant::now();
                }
                self.paint();
            }
        }
        None
    }

    fn show_page(&mut self) {
        if self.tab == Tab::About && settings::NEWS.load(Ordering::SeqCst) {
            sys::news_read(env!("CARGO_PKG_VERSION"));
        }
        self.entered = Instant::now();
        if self.tab == Tab::Agents {
            self.look_agents();
        }
        unsafe {
            if IsWindowVisible(self.page) == 0 {
                self.render_page(); // the first frame is ready before the window appears
            }
            ShowWindow(self.page, SW_SHOWNORMAL);
            SetForegroundWindow(self.page);
            SetTimer(self.page, 6, 15, None);
        }
        self.refresh();
    }

    /// Puts files on the Transcribe page's list; nothing runs until Start.
    fn stage(&mut self, paths: Vec<PathBuf>) {
        for path in paths {
            if path.is_file() && !self.staged.contains(&path) {
                self.staged.push(path);
            }
        }
        (self.tab, self.scroll) = (Tab::Files, 0.0);
        self.show_page();
    }

    /// Queues the whole list, with the options as they are now.
    fn start_files(&mut self) {
        for path in std::mem::take(&mut self.staged) {
            self.queue_file(path);
        }
        self.scroll = 0.0;
    }

    fn queue_file(&mut self, path: PathBuf) {
            self.shared.lock().unwrap().queue.push(path.clone());
            let style = dictagram::subs::Style::from_name(&self.cfg.subtitles);
            let have = crate::sys::languages();
            let only: Vec<String> = self.cfg.file_langs.split(',').filter(|c| have.iter().any(|h| h == c)).map(String::from).collect();
            // one chosen language is a lock: nothing else is written
            let forced = (only.len() == 1).then(|| only[0].clone());
            let only = if only.is_empty() { self.cfg.active() } else { only };
            let translate = dictagram::translate::known(&self.cfg.file_into).map(|to| jobs::Translate {
                to: dictagram::translate::localized(to, &self.cfg.translate_variant).to_string(),
                both: self.cfg.file_both,
                how: worker::how(&self.cfg, "best"),
            });
            let _ = self.files.send(jobs::Request { path, mixed: self.cfg.mixed && forced.is_none(), forced, style, only, formats: self.cfg.formats.clone(), out: (!self.cfg.out_dir.is_empty()).then(|| PathBuf::from(&self.cfg.out_dir)), translate });
    }
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut n: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = hwnd;
    n.uID = 1;
    n
}

fn add_tray(hwnd: HWND) {
    set_tray(hwnd, NIM_ADD);
}

/// The tray icon, with a red dot and a telling tooltip while a new version waits.
fn set_tray(hwnd: HWND, action: u32) {
    let news = update::waiting();
    let mut tray = tray_data(hwnd);
    tray.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    tray.uCallbackMessage = WM_TRAY;
    // the small size, drawn for it, not the big one scaled down
    unsafe {
        let side = GetSystemMetrics(SM_CXSMICON);
        tray.hIcon = if news.is_some() {
            let mut pix = mark::draw(side as u32);
            let n = side as f32;
            canvas::disc(&mut pix, n * 0.72, n * 0.28, n * 0.28, [255, 255, 255, 255]);
            canvas::disc(&mut pix, n * 0.72, n * 0.28, n * 0.21, [255, 69, 58, 255]);
            sys::icon_from(&pix)
        } else {
            LoadImageW(GetModuleHandleW(null()), 1 as *const u16, IMAGE_ICON, side, side, 0) as HICON
        };
    }
    let tip = match &news {
        Some((version, true)) => format!("Dictagram: version {version} is ready to install"),
        Some((version, false)) => format!("Dictagram: version {version} is available"),
        None => "Dictagram".into(),
    };
    for (to, from) in tray.szTip.iter_mut().zip(tip.encode_utf16().take(127)) {
        *to = from;
    }
    unsafe {
        Shell_NotifyIconW(action, &tray);
        // the taskbar keeps its own copy
        DestroyIcon(tray.hIcon);
    }
}

const SUBTITLES: &str = "Subtitles and text\0*.srt;*.vtt;*.txt\0All files\0*.*\0";
const AUDIO: &str = "Video and audio\0*.mp4;*.mkv;*.mov;*.webm;*.avi;*.m4v;*.wmv;*.flv;*.ts;*.mpg;*.mpeg;*.3gp;*.wav;*.mp3;*.m4a;*.aac;*.flac;*.ogg;*.oga;*.opus\0All files\0*.*\0";
const FONTS: &str = "Fonts (TTF, OTF)\0*.ttf;*.otf;*.ttc;*.otc\0All files\0*.*\0";
const MODELS: &str = "Model files\0*.gz;*.tzf\0All files\0*.*\0";

/// Asks where to write a file.
fn save_as(owner: HWND, name: &str, filter: &str, extension: &str) -> Option<PathBuf> {
    #[cfg(feature = "uitest")]
    return sys::picked().into_iter().next();
    let (filter, extension) = (wide(filter), wide(extension));
    let mut buf = vec![0u16; 1024];
    for (to, from) in buf.iter_mut().zip(name.encode_utf16()) {
        *to = from;
    }
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = owner;
    o.lpstrFilter = filter.as_ptr();
    o.lpstrDefExt = extension.as_ptr();
    o.lpstrFile = buf.as_mut_ptr();
    o.nMaxFile = buf.len() as u32;
    o.Flags = OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR;
    if unsafe { GetSaveFileNameW(&mut o) } == 0 {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buf[..end]).into())
}

fn pick_file(owner: HWND, filter: &str) -> Option<PathBuf> {
    pick_files(owner, filter, false).into_iter().next()
}

fn pick_files(owner: HWND, filter: &str, many: bool) -> Vec<PathBuf> {
    #[cfg(feature = "uitest")]
    return sys::picked();
    let filter = wide(filter);
    let mut buf = vec![0u16; 32 * 1024];
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = owner;
    o.lpstrFilter = filter.as_ptr();
    o.lpstrFile = buf.as_mut_ptr();
    o.nMaxFile = buf.len() as u32;
    o.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;
    if many {
        o.Flags |= OFN_ALLOWMULTISELECT | OFN_EXPLORER;
    }
    if unsafe { GetOpenFileNameW(&mut o) } == 0 {
        return Vec::new();
    }
    // one file: its path. Several: the folder, then each name, then an empty one.
    let parts: Vec<String> = buf.split(|&c| c == 0).take_while(|p| !p.is_empty()).map(String::from_utf16_lossy).collect();
    match parts.split_first() {
        Some((dir, names)) if !names.is_empty() => names.iter().map(|n| PathBuf::from(dir).join(n)).collect(),
        Some((one, _)) => vec![one.into()],
        None => Vec::new(),
    }
}

/// Dialogs run their own message loop, so the app is not borrowed while one is open.
fn after(what: After) {
    let mut owner = null_mut();
    with(|a| {
        owner = a.page;
        None
    });
    match what {
        After::ChooseOut => {
            let Some(dir) = folders::choose(owner, "Where should subtitles be saved?") else { return };
            with(|a| {
                a.cfg.out_dir = dir.display().to_string();
                a.cfg.save();
                a.refresh();
                None
            });
        }
        After::ExportHistory => {
            let Some(path) = save_as(owner, "Dictagram history.txt", "Text file\0*.txt\0", "txt") else { return };
            with(|a| {
                let text: String = a.history.iter().map(|e| format!("[{}] {}\r\n\r\n", e.when, e.text.replace('\n', "\r\n"))).collect();
                a.status = match std::fs::write(&path, text) {
                    Ok(()) => format!("Saved to {}", path.display()),
                    Err(e) => format!("Could not save: {e}"),
                };
                a.refresh();
                None
            });
        }
        After::SaveAudio(audio) => {
            let Some(path) = save_as(owner, &format!("Dictagram {audio}"), "WAV audio\0*.wav\0", "wav") else { return };
            with(|a| {
                a.status = match std::fs::copy(history::recordings().join(&audio), &path) {
                    Ok(_) => format!("Saved to {}", path.display()),
                    Err(e) => format!("Could not save the audio: {e}"),
                };
                a.refresh();
                None
            });
        }
        After::FontFile => {
            let chosen = pick_files(owner, FONTS, true);
            if !chosen.is_empty() {
                with(|a| {
                    a.add_fonts(&chosen);
                    None
                });
            }
        }
        After::OpenFile => {
            let chosen = pick_files(owner, AUDIO, true);
            if !chosen.is_empty() {
                with(|a| {
                    a.stage(chosen);
                    None
                });
            }
        }
        After::Subtitles => {
            let chosen = pick_files(owner, SUBTITLES, true);
            if !chosen.is_empty() {
                with(|a| {
                    a.translate_files(chosen);
                    None
                });
            }
        }
        After::Import => {
            if let Some(p) = pick_file(owner, MODELS) {
                let result = download::import(&dictagram::models_dir(), &p);
                with(|a| {
                    a.status = match result {
                        Ok(name) => format!("{name} imported."),
                        Err(e) => e,
                    };
                    a.refresh();
                    None
                });
            }
        }
        After::ChooseFolder => {
            let mut busy = false;
            with(|a| {
                busy = a.board.lock().unwrap().values().any(|t| !matches!(t.phase, downloads::Phase::Failed(_)));
                if busy {
                    a.status = "Pause or finish the downloads first.".into();
                    a.refresh();
                }
                None
            });
            if busy {
                return;
            }
            let Some(to) = folders::choose(owner, "Where should Dictagram keep its models?") else { return };
            with(|a| {
                a.status = "Moving the models\u{2026}".into();
                a.refresh();
                let (shared, hwnd, to) = (a.shared.clone(), a.main as isize, to.clone());
                std::thread::spawn(move || {
                    let message = match folders::relocate(&to) {
                        Ok(dir) => format!("Models are now in {}", dir.display()),
                        Err(e) => format!("Could not move the models: {e}"),
                    };
                    shared.lock().unwrap().notice = Some(message);
                    news(hwnd);
                });
                None
            });
        }
    }
}

fn point(lp: LPARAM) -> (f32, f32) {
    ((lp & 0xffff) as i16 as f32, ((lp >> 16) & 0xffff) as i16 as f32)
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let next = match msg {
        WM_HOTKEY => with(|a| {
            match wp as i32 {
                TOGGLE if a.visible && !a.finishing && FRESH.load(Ordering::SeqCst) => {}
                TOGGLE if a.visible && !a.finishing => a.finish(),
                TOGGLE => a.start(),
                AGAIN => a.again(),
                CLIP => a.clip_translate(),
                _ if a.menu_open => a.close_menu(),
                _ => a.cancel(),
            }
            None
        }),
        WM_CTRL => with(|a| {
            if wp == 6 {
                a.talk_captured(lp as u32);
            } else {
                a.ctrl(wp, lp as u32);
            }
            None
        }),
        WM_FIELD | WM_ENGINE => {
            if msg == WM_ENGINE {
                NEWS.store(false, Ordering::SeqCst);
                // a portable copy has its new files in place and only has to start again
                if update::restart_wanted() {
                    unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
                }
            }
            if APP.with(|a| a.try_borrow_mut().is_err()) {
                unsafe { SetTimer(hwnd, RETRY, 100, None) };
            }
            with(|a| {
                if msg == WM_ENGINE { a.update() } else { a.place() }
                None
            })
        }
        WM_TIMER => with(|a| {
            match wp {
                RETRY => {
                    unsafe { KillTimer(a.main, RETRY) };
                    a.update();
                    a.place();
                }
                1 if a.visible => {
                    a.auto_stop();
                    a.check_mic();
                    if !a.quiet {
                        a.follow();
                        a.paint();
                    }
                }
                2 => a.hide(),
                8 => a.reveal(),
                3 => {
                    unsafe { KillTimer(a.main, 3) };
                    if a.tap {
                        a.cancel(); // a single short tap: nothing was meant
                    }
                }
                4 => {
                    unsafe { KillTimer(a.main, 4) };
                    if !a.visible {
                        unsafe { ShowWindow(a.main, SW_HIDE) };
                    }
                }
                5 => a.watch_menu(),
                _ => {}
            }
            None
        }),
        WM_LBUTTONUP => with(|a| a.click(point(lp).0, point(lp).1)),
        WM_TRAY if lp as u32 == WM_RBUTTONUP => with(|a| {
            let mut at = POINT { x: 0, y: 0 };
            unsafe { GetCursorPos(&mut at) };
            a.open_menu(Menu::Tray, at.x, at.y + (14.0 * a.s) as i32);
            None
        }),
        WM_TRAY if lp as u32 == NIN_BALLOONUSERCLICK && UPDATE_NOTICE.load(Ordering::SeqCst) => with(|a| {
            a.open_about();
            None
        }),
        WM_TRAY if lp as u32 == WM_LBUTTONUP => with(|a| {
            a.show_page();
            None
        }),
        WM_SHOW => with(|a| {
            a.show_page();
            None
        }),
        // another program asks us to quit: the installer, before it replaces the file
        WM_CLOSE => {
            with(|a| {
                a.keep_edits();
                None
            });
            unsafe { PostQuitMessage(0) };
            return 0;
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT, // never steal the focus from where you type
        // WM_WTSSESSION_CHANGE: locked; WM_POWERBROADCAST: going to sleep
        0x02B1 if wp == 7 => with(|a| {
            a.away();
            None
        }),
        0x0218 if wp == 4 => with(|a| {
            a.away();
            None
        }),
        // Windows is shutting down or signing out
        WM_ENDSESSION if wp != 0 => with(|a| {
            mute::back_now();
            a.keep_edits();
            None
        }),
        _ if msg != 0 && msg == TASKBAR.load(Ordering::Relaxed) => {
            add_tray(hwnd);
            None
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    };
    if let Some(n) = next {
        after(n);
    }
    0
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let next = match msg {
        WM_LBUTTONUP => with(|a| a.click_menu(point(lp).0, point(lp).1)),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    };
    if let Some(n) = next {
        after(n);
    }
    0
}

/// `--download fa` fetches a language without opening a window.
fn fetch_pack(name: &str) -> Result<(), String> {
    let file = format!("{name}.tzf");
    let pack = *download::PACKS.iter().find(|p| p.0 == file).ok_or("unknown language pack")?;
    let dir = dictagram::models_dir();
    let stop = std::sync::atomic::AtomicBool::new(false);
    download::BASE.iter().chain([&pack]).try_for_each(|&f| download::fetch(&dir, f, &stop, &|_| {}))
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_ref().and_then(|a| a.to_str()) {
        Some("--render") => return render::render(args.next().unwrap_or_else(|| ".".into()).as_ref()),
        Some("--promo") => return render::promo(args.next().unwrap_or_else(|| ".".into()).as_ref()),
        Some("--selftest") => return jobs::selftest(args.next().unwrap_or_default().into(), args.next().unwrap_or_default().into()),
        Some("--download") => {
            let name = args.next().and_then(|a| a.into_string().ok()).unwrap_or_default();
            if let Err(e) = fetch_pack(&name) {
                eprintln!("{e}");
                std::process::exit(1);
            }
            return;
        }
        _ => {}
    }
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let (class, page_class, popup_class) = (wide("DictagramMain"), wide("DictagramSettings"), wide("DictagramMenu"));
        let mutex = CreateMutexW(null(), 0, wide(&format!("Local\\{}", sys::APP)).as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let running = FindWindowW(class.as_ptr(), null());
            // Windows starting a second copy at sign-in opens nothing
            if !running.is_null() && !std::env::args_os().any(|a| a == "--startup") {
                match dictagram::portable().and_then(|_| sys::other_copy(running)) {
                    Some(other) => sys::tell(&format!("Dictagram is already running from\n{other}\n\nQuit it from its tray icon, then start this copy.")),
                    None => _ = PostMessageW(running, WM_SHOW, 0, 0),
                }
            }
            return;
        }
        if let Some(home) = dictagram::portable() {
            let trial = sys::data_dir().join("write.test");
            if std::fs::write(&trial, b"").is_err() {
                sys::tell(&format!("Dictagram cannot write in\n{}\n\nMove the whole folder to a place you can write to, such as Documents or a USB drive.", home.display()));
                return;
            }
            let _ = std::fs::remove_file(trial);
            unpack::sweep(home);
            dictagram::agents::skill_beside(home);
        }
        sys::heal_autostart();
        dictagram::agents::refresh_skills(&dictagram::agents::Roots::here());
        let instance = GetModuleHandleW(null());
        let icon = LoadIconW(instance, 1 as *const u16);
        for (name, proc) in [(&class, main_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (&page_class, page::page_proc), (&popup_class, popup_proc)] {
            let mut w: WNDCLASSW = std::mem::zeroed();
            w.lpfnWndProc = Some(proc);
            w.hInstance = instance;
            w.hIcon = icon;
            w.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
            w.lpszClassName = name.as_ptr();
            RegisterClassW(&w);
        }
        let floating = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let main = CreateWindowExW(floating, class.as_ptr(), wide("Dictagram").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        let popup = CreateWindowExW(floating, popup_class.as_ptr(), wide("Dictagram menu").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());
        let (page, glass, s) = page::create(&page_class, instance);

        TASKBAR.store(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()), Ordering::Relaxed);
        add_tray(main);

        let shared = Arc::new(Mutex::new(Shared::default()));
        let target = main as isize;
        let tx = worker::spawn(shared.clone(), move || news(target));
        let files = jobs::spawn(shared.clone(), move || {
            PAGE_NEWS.store(true, Ordering::SeqCst);
            news(target);
        });
        translator::spawn(shared.clone(), move || news(target));
        let now = Instant::now();
        let mut app = App {
            main, page, popup, painter: Painter::new(), cfg: Config::load(), shared, tx, files, staged: Vec::new(), status: String::new(),
            mic: None, visible: false, finishing: false, utterance: 0, pending: HashMap::new(), target: null_mut(), since: now, spoken: Duration::ZERO,
            message: String::new(), centre: 0, bottom: 0, ps: s, hits: Vec::new(), born: now, back: None, back_of: null_mut(), regrab: None,
            heard: String::new(), commands: Default::default(), say_open: false, say_picking: false, fonts_open: false, pill: Default::default(), swapped: now, copied: None, down: None, tap: false, latched: false, stopping: false, spoiled: false, quiet: false,
            menu: Vec::new(), menu_kind: Menu::Tray, menu_hits: Vec::new(), menu_back: None, menu_at: (0, 0), menu_born: now, menu_closed: None, menu_open: false, menu_s: s, menu_from: None, hover: 0,
            s, glass, tab: Tab::Dictation, scroll: 0.0, full: 0.0, capturing_talk: false, capturing_cancel: false, capturing_again: false, capturing_clip: false, desk: Default::default(), translations: Default::default(), translated: Default::default(), asked: Default::default(), last: String::new(), page_hits: Vec::new(), page_hover: None, flip: None, entered: now,
            onboard: None, listed: Default::default(), agents: Vec::new(), query: String::new(), words: Default::default(), board: Default::default(), history: history::load(), heard_at: (now, 0), raised: now,
        };
        app.register();
        app.painter.use_font(&app.cfg.font, app.cfg.font_all);
        mute::heal();
        // the installer works silently, so say that it did
        let (updated, since) = sys::versions_seen(env!("CARGO_PKG_VERSION"), dictagram::portable().is_none() && !sys::installed().is_empty());
        changelog::came_from(since);
        if updated {
            app.tab = Tab::About;
            settings::NEWS.store(true, Ordering::SeqCst);
            app.balloon(concat!("Dictagram was updated to version ", env!("CARGO_PKG_VERSION"), ". Click to see what is new."));
            UPDATE_NOTICE.store(true, Ordering::SeqCst);
        }
        update::AUTO.store(app.cfg.auto_update, Ordering::SeqCst);
        update::watch(update_news(main as isize));
        // a first run gets its own window: welcome, languages, how to speak
        if sys::installed().is_empty() {
            app.tab = Tab::Languages;
            let files: Vec<&'static str> = download::PACKS.iter().map(|p| p.0).collect();
            app.onboard = Some(settings::onboard::Onboard::new(&sys::keyboard_languages(), &files));
        }
        let ask = app.tab == Tab::Languages;
        APP.with(|a| *a.borrow_mut() = Some(app));
        if ask {
            with(|a| {
                a.show_page();
                None
            });
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        mute::back_now(); // never leave the speakers silent behind
        Shell_NotifyIconW(NIM_DELETE, &tray_data(main));
        // a portable copy that has just been updated comes back as the new one
        if update::restart_wanted() && let Some(home) = dictagram::portable() {
            CloseHandle(mutex); // or the new one would find us still here
            let _ = std::process::Command::new(home.join("Dictagram.exe")).spawn();
        }
    }
}
