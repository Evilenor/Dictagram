#![windows_subsystem = "windows"]
#![allow(non_snake_case)] // the program is called Dictagram
//! Dictagram: press the shortcut, speak, and the text lands where you were typing.
mod audio;
mod canvas;
mod download;
mod jobs;
mod overlay;
mod settings;
mod sys;
mod worker;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use dictagram::asr::{Kind, language_name};
use dictagram::models_dir;

use crate::canvas::{Area, Painter, inside};
use crate::overlay::Hit;
use crate::settings::{Item, Tab};
use crate::sys::{Config, wide};
use crate::worker::{Cmd, Shared};

const WM_ENGINE: u32 = WM_APP + 1;
const WM_TRAY: u32 = WM_APP + 2;
const WM_SHOW: u32 = WM_APP + 3;
const TOGGLE: i32 = 1;
const ESCAPE: i32 = 2;
const WM_CTRL: u32 = WM_APP + 4;

/// Work that runs a message loop of its own, so it happens outside the borrow of the app.
enum After {
    Menu,
    OpenFile,
}

struct App {
    main: HWND,
    page: HWND,
    painter: Painter,
    cfg: Config,
    shared: Arc<Mutex<Shared>>,
    tx: Sender<Cmd>,
    mic: Option<audio::Mic>,
    visible: bool,
    finishing: bool,
    session: u64,
    since: Instant,
    spoken: Duration,
    message: String,
    target: HWND,
    centre: i32,
    bottom: i32,
    hits: Vec<(Area, Hit)>,
    page_hits: Vec<(Area, Item)>,
    scroll: f32,
    full: f32,
    capturing: bool,
    files: Sender<jobs::Request>,
    tab: Tab,
    /// Right Ctrl held since (hold to talk).
    down: Option<Instant>,
    /// One short tap happened, waiting for the second.
    tap: bool,
    /// Hands-free: stays open until the next press.
    latched: bool,
    born: Instant,
    loading: Arc<Mutex<HashMap<&'static str, u32>>>,
    status: String,
    s: f32,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

fn with(f: impl FnOnce(&mut App) -> Option<After>) -> Option<After> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().and_then(f)))
}

fn paused(mic: &Option<audio::Mic>) -> bool {
    mic.as_ref().is_some_and(|m| m.paused.load(Ordering::Relaxed))
}

fn installed() -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(models_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".tzf")?.to_string())).filter(|n| n != "en-fa")
        .flat_map(|n| n.split('-').map(String::from).collect::<Vec<_>>())
        .collect();
    let rank = |c: &str| ["fa", "en", "tr", "az"].iter().position(|x| *x == c).unwrap_or(4);
    all.sort_by_key(|c| (rank(c), c.clone()));
    all.dedup();
    all
}

impl App {
    fn forced(&self) -> Option<String> {
        (!self.cfg.lang.is_empty()).then(|| self.cfg.lang.clone())
    }

    fn register(&mut self) {
        sys::hook_right_ctrl(self.main, WM_CTRL as i32);
        unsafe {
            UnregisterHotKey(self.main, TOGGLE);
            if RegisterHotKey(self.main, TOGGLE, self.cfg.mods | MOD_NOREPEAT, self.cfg.vk) == 0 {
                self.status = format!("{} is used by another app. Pick another shortcut.", self.cfg.shortcut_name());
            }
        }
    }

    fn refresh(&self) {
        unsafe { InvalidateRect(self.page, null(), 0) };
    }

    fn start(&mut self) {
        if self.visible {
            return;
        }
        {
            let mut s = self.shared.lock().unwrap();
            s.words.clear();
            s.lang.clear();
            s.result = None;
        }
        let _ = self.tx.send(Cmd::Start { forced: self.forced(), mixed: self.cfg.mixed, phrases: sys::phrases() });
        self.message.clear();
        match audio::start(self.tx.clone()) {
            Ok(m) => self.mic = Some(m),
            Err(e) => self.message = e,
        }
        (self.visible, self.finishing, self.since, self.spoken) = (true, false, Instant::now(), Duration::ZERO);
        (self.latched, self.tap, self.down, self.born) = (true, false, None, Instant::now());
        jobs::DICTATING.store(true, Ordering::SeqCst);
        self.shared.lock().unwrap().polishing = false;
        unsafe {
            self.target = GetForegroundWindow();
            let mut info: MONITORINFO = std::mem::zeroed();
            info.cbSize = size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(self.target, MONITOR_DEFAULTTONEAREST), &mut info);
            self.centre = (info.rcWork.left + info.rcWork.right) / 2;
            self.bottom = info.rcWork.bottom - (24.0 * self.s) as i32;
            RegisterHotKey(self.main, ESCAPE, MOD_NOREPEAT, VK_ESCAPE as u32);
            SetTimer(self.main, 1, 16, None);
            self.paint();
            ShowWindow(self.main, SW_SHOWNOACTIVATE);
        }
    }

    /// Hold Right Ctrl to talk; tap twice (or with Shift) for hands-free.
    fn ctrl(&mut self, what: usize) {
        match what {
            0 => {
                if let Some(t) = self.down.take() {
                    if t.elapsed() >= Duration::from_millis(350) {
                        self.finish();
                    } else {
                        self.tap = true;
                        unsafe { SetTimer(self.main, 3, 400, None) };
                    }
                }
            }
            2 => {
                if self.down.take().is_some() {
                    self.cancel();
                }
            }
            _ if !self.visible => {
                self.start();
                if what == 1 {
                    (self.latched, self.down) = (false, Some(Instant::now()));
                }
            }
            _ if self.tap => {
                (self.tap, self.latched) = (false, true);
                unsafe { KillTimer(self.main, 3) };
            }
            _ if what == 3 && !self.latched => (self.down, self.latched) = (None, true),
            _ if self.latched => self.finish(),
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
        self.mic = None; // joins the microphone thread, so all audio is queued before Stop
        self.finishing = true;
        self.session += 1;
        let _ = self.tx.send(Cmd::Stop(self.session));
        self.paint();
    }

    fn cancel(&mut self) {
        self.mic = None;
        let _ = self.tx.send(Cmd::Cancel);
        self.hide();
    }

    fn hide(&mut self) {
        (self.visible, self.finishing, self.mic) = (false, false, None);
        (self.down, self.tap) = (None, false);
        jobs::DICTATING.store(false, Ordering::SeqCst);
        unsafe {
            KillTimer(self.main, 3);
            KillTimer(self.main, 1);
            KillTimer(self.main, 2);
            UnregisterHotKey(self.main, ESCAPE);
            ShowWindow(self.main, SW_HIDE);
        }
    }

    fn paint(&mut self) {
        let (words, lang) = {
            let s = self.shared.lock().unwrap();
            (s.words.clone(), s.lang.clone())
        };
        let heard = if lang.is_empty() { "Auto" } else { language_name(&lang) };
        let is_paused = paused(&self.mic);
        let view = overlay::View {
            language: if self.cfg.lang.is_empty() { heard.to_string() } else { language_name(&self.cfg.lang).to_string() },
            words,
            ms: if self.finishing || is_paused { self.spoken.as_millis() } else { (self.spoken + self.since.elapsed()).as_millis() },
            level: f32::from_bits(audio::LEVEL.load(Ordering::Relaxed)),
            paused: is_paused,
            finishing: self.finishing,
            polishing: self.shared.lock().unwrap().polishing,
            clock: self.since.elapsed().as_secs_f32(),
            message: self.message.clone(),
        };
        let (pix, hits) = overlay::draw(&mut self.painter, &view, self.s);
        self.hits = hits;
        // slides up into place when it opens
        let left = 1.0 - (self.born.elapsed().as_secs_f32() / 0.22).min(1.0);
        let drop = (left * left * left * 28.0 * self.s) as i32;
        canvas::present(self.main, &pix, self.centre - pix.width() as i32 / 2, self.bottom - pix.height() as i32 + drop);
    }

    fn cycle_language(&mut self) {
        let mut all = vec![String::new()];
        all.extend(installed());
        let at = all.iter().position(|l| *l == self.cfg.lang).unwrap_or(0);
        self.cfg.lang = all[(at + 1) % all.len()].clone();
        self.cfg.save();
        if self.visible {
            let _ = self.tx.send(Cmd::Language(self.forced()));
        }
    }

    fn click(&mut self, x: f32, y: f32) -> Option<After> {
        let hit = self.hits.iter().find(|h| inside(h.0, x, y))?.1;
        match hit {
            Hit::Cancel => self.cancel(),
            Hit::Send => self.finish(),
            Hit::Gear => {
                self.cancel();
                self.show_page();
            }
            Hit::Language => {
                self.cycle_language();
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

    fn balloon(&self, text: &str) {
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
        let (result, error, notice) = {
            let mut s = self.shared.lock().unwrap();
            (s.result.take(), std::mem::take(&mut s.error), s.notice.take())
        };
        if !error.is_empty() {
            if self.visible {
                self.message = error.clone();
                (self.mic, self.finishing) = (None, true);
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
        match result {
            Some((id, text)) if id == self.session && self.finishing => {
                self.hide();
                if !text.is_empty() {
                    unsafe {
                        if !self.target.is_null() && GetForegroundWindow() != self.target {
                            SetForegroundWindow(self.target);
                        }
                    }
                    if !sys::deliver(self.main, &text, self.cfg.paste, self.cfg.enter) {
                        self.balloon("The clipboard is busy, the text was not copied.");
                    } else if !self.cfg.paste {
                        self.balloon("Copied to the clipboard.");
                    }
                }
            }
            _ => {
                if self.visible {
                    self.paint();
                }
            }
        }
        self.refresh();
    }

    fn show_page(&mut self) {
        unsafe {
            ShowWindow(self.page, SW_SHOWNORMAL);
            SetForegroundWindow(self.page);
        }
        self.refresh();
    }

    fn model(&self) -> settings::Model {
        let dir = models_dir();
        let loading = self.loading.lock().unwrap();
        let mut packs: Vec<_> = download::PACKS
            .iter()
            .enumerate().flat_map(|(i, &(file, size, _))| file.trim_end_matches(".tzf").split('-').filter(move |&c| (c != "en" || file.starts_with("en-ru")) && (c != "bn" || file == "bn.tzf")).map(move |c| (i, c, file, size))).map(|(i, c, file, size)| settings::PackRow { pack: i,
                names: language_name(c).to_string(),
                mb: (size + 500_000) / 1_000_000,
                state: match loading.get(file) {
                    Some(&p) => settings::State::Loading(p),
                    None if dir.join(file).exists() => settings::State::Installed,
                    None => settings::State::Missing,
                },
            })
            .collect(); packs.sort_by_key(|r| ["English", "Persian", "Turkish", "Azerbaijani"].iter().position(|n| *n == r.names).unwrap_or(9));
        settings::Model {
            tab: self.tab,
            job: self.shared.lock().unwrap().job.clone(),
            shortcut: if self.capturing { "Press keys…".into() } else { format!("Right Ctrl / {}", self.cfg.shortcut_name()) },
            language: if self.cfg.lang.is_empty() { "Automatic".into() } else { language_name(&self.cfg.lang).to_string() },
            mixed: self.cfg.mixed,
            paste: self.cfg.paste,
            enter: self.cfg.enter,
            autostart: self.cfg.autostart,
            packs,
            status: self.status.clone(),
        }
    }

    fn client(&self) -> (i32, i32) {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetClientRect(self.page, &mut r) };
        (r.right, r.bottom)
    }

    fn paint_page(&mut self, dc: HDC) {
        let (w, h) = self.client();
        let model = self.model();
        let (pix, hits, full) = settings::draw(&mut self.painter, &model, w as u32, h as u32, self.s, self.scroll);
        (self.page_hits, self.full) = (hits, full);
        canvas::blit(dc, &pix);
    }

    fn wheel(&mut self, delta: i16) {
        let limit = (self.full - self.client().1 as f32).max(0.0);
        self.scroll = (self.scroll - delta as f32 / 120.0 * 70.0 * self.s).clamp(0.0, limit);
        self.refresh();
    }

    fn click_page(&mut self, x: f32, y: f32) -> Option<After> {
        // later entries lie on top of earlier ones
        let item = self.page_hits.iter().rev().find(|h| inside(h.0, x, y))?.1;
        self.status.clear();
        match item {
            Item::Shortcut => {
                self.capturing = true;
                unsafe { UnregisterHotKey(self.main, TOGGLE) };
            }
            Item::Language => self.cycle_language(),
            Item::Mixed => self.cfg.mixed = !self.cfg.mixed,
            Item::Paste => self.cfg.paste = !self.cfg.paste,
            Item::Enter => self.cfg.enter = !self.cfg.enter,
            Item::Autostart => {
                self.cfg.autostart = !self.cfg.autostart;
                sys::set_autostart(self.cfg.autostart);
            }
            Item::Tab(t) => (self.tab, self.scroll) = (t, 0.0),
            Item::Stop => jobs::STOP.store(true, Ordering::SeqCst),
            Item::Close => self.shared.lock().unwrap().job = None,
            Item::Copy => {
                let text = self.shared.lock().unwrap().job.as_ref().map(|j| j.text.clone()).unwrap_or_default();
                if sys::deliver(self.main, &text, false, false) { self.status = "Copied to the clipboard.".into(); }
            }
            Item::Folder => {
                let dir = self.shared.lock().unwrap().job.as_ref().and_then(|j| j.path.parent().map(|p| wide(&p.to_string_lossy())));
                if let Some(d) = dir { unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), d.as_ptr(), null(), null(), SW_SHOWNORMAL) }; }
            }
            Item::File => return Some(After::OpenFile),
            Item::Words => {
                let file = sys::data_dir().join("words.txt");
                if !file.exists() {
                    let _ = std::fs::write(&file, "");
                }
                let path = wide(&file.to_string_lossy());
                unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), path.as_ptr(), null(), null(), SW_SHOWNORMAL) };
            }
            Item::Download(i) => self.download(i),
            Item::Remove(i) => {
                let _ = std::fs::remove_file(models_dir().join(download::PACKS[i].0));
            }
        }
        self.cfg.save();
        self.refresh();
        None
    }

    fn download(&mut self, i: usize) {
        let pack = download::PACKS[i];
        if self.loading.lock().unwrap().insert(pack.0, 0).is_some() {
            return;
        }
        let (loading, shared, hwnd) = (self.loading.clone(), self.shared.clone(), self.main as isize);
        std::thread::spawn(move || {
            static ONE: Mutex<()> = Mutex::new(());
            let _turn = ONE.lock();
            let post = || unsafe { PostMessageW(hwnd as HWND, WM_ENGINE, 0, 0) };
            let dir = models_dir();
            let last = Cell::new(u32::MAX);
            let result = download::BASE.iter().chain([&pack]).try_for_each(|&file| {
                download::fetch(&dir, file, &|pc| {
                    if file.0 == pack.0 && last.replace(pc) != pc {
                        loading.lock().unwrap().insert(pack.0, pc);
                        post();
                    }
                })
            });
            loading.lock().unwrap().remove(pack.0);
            if let Err(e) = result {
                shared.lock().unwrap().error = format!("Download failed: {e}");
            }
            post();
        });
    }

    /// A key pressed while the shortcut row is waiting.
    fn capture(&mut self, vk: u16) {
        if !self.capturing || matches!(vk, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN) {
            return;
        }
        let down = |k: u16| unsafe { GetKeyState(k as i32) } < 0;
        let mut mods = 0;
        for (keys, bit) in [([VK_CONTROL, VK_CONTROL], MOD_CONTROL), ([VK_MENU, VK_MENU], MOD_ALT), ([VK_SHIFT, VK_SHIFT], MOD_SHIFT), ([VK_LWIN, VK_RWIN], MOD_WIN)] {
            if keys.into_iter().any(down) {
                mods |= bit;
            }
        }
        if vk != VK_ESCAPE {
            if mods == 0 && !(VK_F1..=VK_F24).contains(&vk) {
                return;
            }
            (self.cfg.mods, self.cfg.vk) = (mods, vk as u32);
            self.cfg.save();
        }
        self.capturing = false;
        self.register();
        self.refresh();
    }

    fn transcribe(&mut self, path: PathBuf) {
        let _ = self.files.send(jobs::Request { path, forced: self.forced(), mixed: self.cfg.mixed });
        (self.tab, self.scroll) = (Tab::Files, 0.0);
        self.show_page();
    }
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut n: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    n.hWnd = hwnd;
    n.uID = 1;
    n
}

fn pick_file(owner: HWND) -> Option<PathBuf> {
    let filter = wide("Audio\0*.wav;*.mp3;*.m4a;*.aac;*.flac;*.ogg;*.oga;*.opus;*.mp4\0All files\0*.*\0");
    let mut buf = [0u16; 1024];
    let mut o: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    o.hwndOwner = owner;
    o.lpstrFilter = filter.as_ptr();
    o.lpstrFile = buf.as_mut_ptr();
    o.nMaxFile = buf.len() as u32;
    o.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR;
    if unsafe { GetOpenFileNameW(&mut o) } == 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buf[..len]).into())
}

fn after(hwnd: HWND, what: After) {
    match what {
        After::OpenFile => {
            if let Some(p) = pick_file(hwnd) {
                with(|a| {
                    a.transcribe(p);
                    None
                });
            }
        }
        After::Menu => unsafe {
            let menu = CreatePopupMenu();
            for (id, label) in [(1, "Start dictation"), (2, "Transcribe audio file…"), (3, "Settings"), (0, ""), (4, "Quit Dictagram")] {
                AppendMenuW(menu, if id == 0 { MF_SEPARATOR } else { MF_STRING }, id, wide(label).as_ptr());
            }
            let mut at = POINT { x: 0, y: 0 };
            GetCursorPos(&mut at);
            SetForegroundWindow(hwnd);
            let id = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_BOTTOMALIGN, at.x, at.y, 0, hwnd, null());
            DestroyMenu(menu);
            match id {
                1 => {
                    with(|a| {
                        a.start();
                        a.target = null_mut();
                        None
                    });
                }
                2 => after(hwnd, After::OpenFile),
                3 => {
                    with(|a| {
                        a.show_page();
                        None
                    });
                }
                4 => {
                    Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
                    PostQuitMessage(0);
                }
                _ => {}
            }
        },
    }
}

fn point(lp: LPARAM) -> (f32, f32) {
    ((lp & 0xffff) as i16 as f32, ((lp >> 16) & 0xffff) as i16 as f32)
}

unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let next = match msg {
        WM_HOTKEY => with(|a| {
            match wp as i32 {
                TOGGLE if a.visible => a.finish(),
                TOGGLE => a.start(),
                _ => a.cancel(),
            }
            None
        }),
        WM_CTRL => with(|a| {
            a.ctrl(wp);
            None
        }),
        WM_ENGINE => with(|a| {
            a.update();
            None
        }),
        WM_TIMER => with(|a| {
            if wp == 3 {
                unsafe { KillTimer(a.main, 3) };
                if a.tap {
                    a.cancel(); // a single short tap: nothing was meant
                }
            } else if wp == 2 {
                a.hide();
            } else if a.visible {
                a.paint();
            }
            None
        }),
        WM_LBUTTONUP => with(|a| a.click(point(lp).0, point(lp).1)),
        WM_TRAY if lp as u32 == WM_RBUTTONUP => Some(After::Menu),
        WM_TRAY if lp as u32 == WM_LBUTTONUP => with(|a| {
            a.show_page();
            None
        }),
        WM_SHOW => with(|a| {
            a.show_page();
            None
        }),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT, // never steal the focus from where you type
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    };
    if let Some(n) = next {
        after(hwnd, n);
    }
    0
}

unsafe extern "system" fn page_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let next = match msg {
        WM_PAINT => unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            with(|a| {
                a.paint_page(dc);
                None
            });
            EndPaint(hwnd, &ps);
            None
        },
        WM_ERASEBKGND => return 1,
        WM_MOUSEWHEEL => with(|a| {
            a.wheel((wp >> 16) as u16 as i16);
            None
        }),
        WM_LBUTTONUP => with(|a| a.click_page(point(lp).0, point(lp).1)),
        WM_KEYDOWN | WM_SYSKEYDOWN => with(|a| {
            a.capture(wp as u16);
            None
        }),
        WM_DROPFILES => {
            let drop = wp as HDROP;
            let mut buf = [0u16; 1024];
            let len = unsafe { DragQueryFileW(drop, 0, buf.as_mut_ptr(), buf.len() as u32) } as usize;
            unsafe { DragFinish(drop) };
            with(|a| {
                a.transcribe(String::from_utf16_lossy(&buf[..len]).into());
                None
            })
        }
        WM_CLOSE => {
            unsafe { ShowWindow(hwnd, SW_HIDE) };
            with(|a| {
                if a.capturing {
                    a.capturing = false;
                    a.register();
                }
                None
            })
        }
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    };
    if let Some(n) = next {
        after(hwnd, n);
    }
    0
}

/// `--render DIR` draws the panel and the settings page into PNG files: a visual check without a screen.
fn render(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    let mut p = Painter::new();
    let word = |t: &str, k: Kind| (t.to_string(), k, false);
    let fa = "\u{633}\u{644}\u{627}\u{645} \u{627}\u{645}\u{631}\u{648}\u{632} \u{645}\u{6CC}\u{200C}\u{62E}\u{648}\u{627}\u{645} \u{631}\u{627}\u{62C}\u{639} \u{628}\u{647}";
    let mut words: Vec<_> = fa.split(' ').map(|w| word(w, Kind::Final)).collect();
    words.extend([word("speech", Kind::Final), word("recognition", Kind::Final)]);
    words.push(word("\u{635}\u{62D}\u{628}\u{62A}", Kind::Open));
    words.push(word("\u{6A9}\u{646}\u{645}", Kind::Tail));
    let mut view = overlay::View { language: "Persian".into(), words, ms: 14_100, level: 0.5, paused: false, finishing: false, polishing: false, clock: 0.45, message: String::new() };
    let _ = overlay::draw(&mut p, &view, 1.5).0.save_png(dir.join("panel.png"));
    view.polishing = true;
    view.paused = true;
    let _ = overlay::draw(&mut p, &view, 1.5).0.save_png(dir.join("panel-busy.png"));
    let row = |names: &str, state| settings::PackRow { pack: 0, names: names.into(), mb: 30, state };
    let mut model = settings::Model {
        tab: Tab::Dictation, job: None,
        shortcut: "Ctrl + Shift + Space".into(), language: "Automatic".into(), mixed: true, paste: true, enter: false, autostart: false,
        packs: vec![row("English", settings::State::Installed), row("Turkish", settings::State::Loading(42)), row("Persian", settings::State::Missing)],
        status: String::new(),
    };
    let _ = settings::draw(&mut p, &model, 1230, 960, 1.5, 0.0).0.save_png(dir.join("settings.png"));
    model.tab = Tab::Files;
    model.job = Some(jobs::Job { path: "meeting.mp3".into(), progress: 0.42, text: "This is the live text of the file, appearing while it is transcribed.".into(), state: jobs::JobState::Running, error: String::new() });
    let _ = settings::draw(&mut p, &model, 1230, 960, 1.5, 0.0).0.save_png(dir.join("files.png"));
}

/// `--download en-fa` fetches a language without opening a window.
fn fetch_pack(name: &str) -> Result<(), String> {
    let file = format!("{name}.tzf");
    let pack = *download::PACKS.iter().find(|p| p.0 == file).ok_or("unknown language pack")?;
    let dir = models_dir();
    download::BASE.iter().chain([&pack]).try_for_each(|&f| download::fetch(&dir, f, &|_| {}))
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_ref().and_then(|a| a.to_str()) {
        Some("--render") => return render(args.next().unwrap_or_else(|| ".".into()).as_ref()),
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
        let (class, page_class) = (wide("DictagramMain"), wide("DictagramSettings"));
        CreateMutexW(null(), 0, wide("Local\\Dictagram").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let running = FindWindowW(class.as_ptr(), null());
            if !running.is_null() {
                PostMessageW(running, WM_SHOW, 0, 0);
            }
            return;
        }
        let instance = GetModuleHandleW(null());
        let icon = LoadIconW(instance, 1 as *const u16);
        for (name, proc) in [(&class, main_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (&page_class, page_proc)] {
            let mut w: WNDCLASSW = std::mem::zeroed();
            w.lpfnWndProc = Some(proc);
            w.hInstance = instance;
            w.hIcon = icon;
            w.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
            w.lpszClassName = name.as_ptr();
            RegisterClassW(&w);
        }
        let main = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class.as_ptr(), wide("Dictagram").as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance, null());

        let dpi = GetDpiForSystem();
        let s = dpi as f32 / 96.0;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let tall = (GetSystemMetrics(SM_CYSCREEN) - (120.0 * s) as i32).min((640.0 * s) as i32);
        let mut r = RECT { left: 0, top: 0, right: (820.0 * s) as i32, bottom: tall };
        AdjustWindowRectExForDpi(&mut r, style, 0, 0, dpi);
        let page = CreateWindowExW(0, page_class.as_ptr(), wide("Dictagram Settings").as_ptr(), style, CW_USEDEFAULT, CW_USEDEFAULT, r.right - r.left, r.bottom - r.top, null_mut(), null_mut(), instance, null());
        let dark = 1i32;
        DwmSetWindowAttribute(page, 20 as _, (&dark as *const i32).cast(), 4);
        DragAcceptFiles(page, 1);

        let mut tray = tray_data(main);
        tray.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        tray.uCallbackMessage = WM_TRAY;
        tray.hIcon = icon;
        for (to, from) in tray.szTip.iter_mut().zip("Dictagram".encode_utf16()) {
            *to = from;
        }
        Shell_NotifyIconW(NIM_ADD, &tray);

        let shared = Arc::new(Mutex::new(Shared::default()));
        let target = main as isize;
        let tx = worker::spawn(shared.clone(), move || {
            PostMessageW(target as HWND, WM_ENGINE, 0, 0);
        });
        let files = jobs::spawn(shared.clone(), move || { PostMessageW(target as HWND, WM_ENGINE, 0, 0); });
        let mut app = App {
            main, page, painter: Painter::new(), cfg: Config::load(), shared, tx, mic: None,
            visible: false, finishing: false, session: 0, since: Instant::now(), spoken: Duration::ZERO,
            message: String::new(), target: null_mut(), centre: 0, bottom: 0, hits: Vec::new(), page_hits: Vec::new(),
            scroll: 0.0, full: 0.0, files, tab: Tab::Dictation, capturing: false, down: None, tap: false, latched: false, born: Instant::now(), loading: Default::default(), status: String::new(), s,
        };
        app.register();
        if installed().is_empty() {
            app.status = "Download a language below to begin.".into();
        }
        let first_run = !app.status.is_empty();
        APP.with(|a| *a.borrow_mut() = Some(app));
        if first_run {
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
        Shell_NotifyIconW(NIM_DELETE, &tray_data(main));
    }
}
