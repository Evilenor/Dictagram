//! Settings, clipboard, auto-paste, start with Windows.
#[cfg(feature = "uitest")]
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering::Relaxed};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

pub use crate::config::*;
pub use crate::keys::*;
pub use dictagram::platform::{Awake, keyboard_languages};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// A drawn picture as a Windows icon; the caller destroys it.
pub fn icon_from(pix: &tiny_skia::Pixmap) -> windows_sys::Win32::UI::WindowsAndMessaging::HICON {
    use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, ICONINFO};
    let (w, h) = (pix.width() as i32, pix.height() as i32);
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for p in pix.pixels() {
        let c = p.demultiply();
        bgra.extend([c.blue(), c.green(), c.red(), c.alpha()]);
    }
    let zeros = vec![0u8; ((w + 15) / 16 * 2 * h) as usize];
    unsafe {
        let color = CreateBitmap(w, h, 1, 32, bgra.as_ptr().cast());
        let mask = CreateBitmap(w, h, 1, 1, zeros.as_ptr().cast());
        let icon = CreateIconIndirect(&ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color });
        DeleteObject(color as _);
        DeleteObject(mask as _);
        icon
    }
}

/// The text on the clipboard, if there is any.
pub fn clipboard_text(owner: HWND) -> Option<String> {
    #[cfg(feature = "uitest")]
    return { let _ = owner; std::fs::read_to_string(data_dir().join("clipboard-in.txt")).ok() };
    #[cfg(not(feature = "uitest"))]
    {
        use windows_sys::Win32::System::DataExchange::GetClipboardData;
        use windows_sys::Win32::System::Memory::GlobalSize;
        for attempt in 0..8 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            unsafe {
                if OpenClipboard(owner) == 0 {
                    continue;
                }
                let handle = GetClipboardData(13); // CF_UNICODETEXT
                let mut out = None;
                if !handle.is_null() {
                    let start = GlobalLock(handle as _) as *const u16;
                    if !start.is_null() {
                        let most = GlobalSize(handle as _) / 2;
                        let len = (0..most).position(|i| *start.add(i) == 0).unwrap_or(most);
                        out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(start, len)));
                        GlobalUnlock(handle as _);
                    }
                }
                CloseClipboard();
                return out;
            }
        }
        None
    }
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
    // the scan code a real keyboard would send: some web views drop keys that come without one
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    // End, the arrows, the Windows keys and the right-hand Ctrl and Alt are "extended" keys
    let extended = matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x5C | 0xA3 | 0xA5);
    let flags = if up { KEYEVENTF_KEYUP } else { 0 } | if extended { KEYEVENTF_EXTENDEDKEY } else { 0 };
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
}

/// Ctrl + End: after a click put the keyboard in a box, new words go after the old ones.
pub fn caret_to_end() {
    const VK_END: u16 = 0x23;
    key(VK_CONTROL, false);
    key(VK_END, false);
    key(VK_END, true);
    key(VK_CONTROL, true);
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
        for vk in [VK_LSHIFT, VK_RSHIFT, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN, VK_LCONTROL, VK_RCONTROL] {
            if unsafe { GetAsyncKeyState(vk as i32) } < 0 {
                key(vk, true);
            }
        }
        key(VK_CONTROL, false);
        key(0x56, false);
        std::thread::sleep(std::time::Duration::from_millis(12));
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

/// What the clipboard holds, format by format: text, pictures, copied files, rich text.
type Held = Vec<(u32, Vec<u8>)>;

fn clipboard_held(owner: HWND) -> Option<Held> {
    use windows_sys::Win32::System::DataExchange::{EnumClipboardFormats, GetClipboardData};
    use windows_sys::Win32::System::Memory::GlobalSize;
    #[cfg(feature = "uitest")]
    if true {
        let _ = owner;
        let had = std::fs::read_to_string(PathBuf::from(std::env::var_os("DG_HITS").unwrap_or_default()).join("had.txt")).ok()?;
        return Some(vec![(13, had.encode_utf16().flat_map(u16::to_le_bytes).collect())]);
    }
    unsafe {
        if OpenClipboard(owner) == 0 {
            return None;
        }
        let (mut held, mut total, mut format) = (Held::new(), 0usize, 0);
        loop {
            format = EnumClipboardFormats(format);
            if format == 0 {
                break;
            }
            // these are drawing handles, not memory; Windows makes the bitmap again from the DIB
            if matches!(format, 2 | 3 | 9 | 14 | 0x80 | 0x82 | 0x83 | 0x8E | 0x200..=0x3FF) {
                continue;
            }
            let mem = GetClipboardData(format);
            if mem.is_null() {
                continue;
            }
            let size = GlobalSize(mem as _);
            total = total.saturating_add(size);
            // too much to hold on to
            if total > 256 << 20 {
                held.clear();
                break;
            }
            let p = GlobalLock(mem as _) as *const u8;
            if !p.is_null() {
                held.push((format, std::slice::from_raw_parts(p, size).to_vec()));
                GlobalUnlock(mem as _);
            }
        }
        CloseClipboard();
        (!held.is_empty()).then_some(held)
    }
}

fn give_back_now(owner: HWND, held: &Held) {
    #[cfg(feature = "uitest")]
    if true {
        let _ = owner;
        for (_, bytes) in held {
            let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            note("gaveback.txt", &format!("[{}]\n", String::from_utf16_lossy(&units)));
        }
        return;
    }
    unsafe {
        if !(0..8).any(|attempt| {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            OpenClipboard(owner) != 0
        }) {
            return;
        }
        EmptyClipboard();
        for (format, bytes) in held {
            let mem = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1));
            if mem.is_null() {
                continue;
            }
            let p = GlobalLock(mem) as *mut u8;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
                GlobalUnlock(mem);
                SetClipboardData(*format, mem as _);
            }
        }
        CloseClipboard();
    }
}

/// Types the words as a keyboard would, for programs that refuse a paste. A new line goes as
/// Shift + Enter, so a chat does not send half a message.
fn type_text(text: &str) {
    #[cfg(feature = "uitest")]
    if true {
        return note("typed.txt", &format!("[{}]\n", text.replace('\n', "|")));
    }
    let send = |unit: u16, flags: u32| {
        let input = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: unit, dwFlags: KEYEVENTF_UNICODE | flags, time: 0, dwExtraInfo: 0 } },
        };
        unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
    };
    for (i, unit) in text.encode_utf16().filter(|&u| u != 13).enumerate() {
        if unit == 10 {
            key(VK_SHIFT, false);
            key(VK_RETURN, false);
            key(VK_RETURN, true);
            key(VK_SHIFT, true);
        } else {
            send(unit, 0);
            send(unit, KEYEVENTF_KEYUP);
        }
        // a slow program loses keys that come all at once
        if i % 32 == 31 {
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    }
}

/// Lets go of held modifiers, which would turn the keys that follow into something else.
fn let_go() {
    for vk in [VK_LSHIFT, VK_RSHIFT, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN, VK_LCONTROL, VK_RCONTROL] {
        if unsafe { GetAsyncKeyState(vk as i32) } < 0 {
            key(vk, true);
        }
    }
}

/// Puts the words into the window that has the focus, the chosen way. `keep`: what the clipboard
/// held comes back afterwards. `landed` says whether the paste is still believed to have worked.
pub fn put(owner: HWND, text: &str, way: &str, keep: bool, enter: bool, landed: fn() -> u32) -> bool {
    let had = if keep { clipboard_held(owner) } else { None };
    // typed words go to the clipboard too, so that Ctrl + V has them if they did not land
    if !set_clipboard(owner, text) {
        return false;
    }
    let_go();
    if way == "type" {
        type_text(text);
    } else {
        let chord: &[u16] = match way {
            "shift-insert" => &[VK_SHIFT, VK_INSERT],
            "ctrl-shift-v" => &[VK_CONTROL, VK_SHIFT, 0x56],
            _ => &[VK_CONTROL, 0x56],
        };
        for &vk in chord {
            key(vk, false);
        }
        std::thread::sleep(std::time::Duration::from_millis(12));
        for &vk in chord.iter().rev() {
            key(vk, true);
        }
    }
    if let Some(had) = had {
        give_back(owner as isize, had, landed);
    }
    if enter {
        std::thread::sleep(std::time::Duration::from_millis(120));
        key(VK_RETURN, false);
        key(VK_RETURN, true);
    }
    true
}

/// A moment after a paste, the clipboard gets back what it held, unless the words did not land
/// or something else has been copied since.
fn give_back(owner: isize, had: Held, landed: fn() -> u32) {
    let (ours, missed) = (clipboard_turn(), landed());
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1600));
        if landed() == missed && clipboard_turn() == ours {
            give_back_now(owner as HWND, &had);
        }
    });
}

/// A number that changes each time anything is copied.
fn clipboard_turn() -> u32 {
    // the test build writes no clipboard, so what you copy while it runs must not fail it
    #[cfg(feature = "uitest")]
    return 0;
    #[cfg(not(feature = "uitest"))]
    unsafe {
        windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber()
    }
}

#[cfg(feature = "uitest")]
pub fn picked() -> Vec<PathBuf> {
    let file = PathBuf::from(std::env::var_os("DG_HITS").unwrap_or_default()).join("pick.txt");
    std::fs::read_to_string(file).unwrap_or_default().lines().map(PathBuf::from).collect()
}

const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

/// The portable copy has its own line in the startup list, so it never takes the installed one's.
fn run_name() -> Vec<u16> {
    if dictagram::portable().is_some() { wide(&format!("{APP} Portable")) } else { wide(APP) }
}

/// True when Task Manager's Startup page has switched us off.
pub fn autostart_blocked() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_BINARY};
    let (mut data, mut len) = ([0u8; 12], 12u32);
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(APPROVED).as_ptr(), run_name().as_ptr(), RRF_RT_REG_BINARY, std::ptr::null_mut(), data.as_mut_ptr() as _, &mut len) };
    read == 0 && data[0] & 1 == 1
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// True when this PC's startup list has our line.
fn registered() -> bool {
    use windows_sys::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), run_name().as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) == 0 }
}

/// Writes the startup entry again when the switch is on: the program may have moved, or the entry
/// been cleared. A portable copy only follows an entry this PC already has, so carrying the
/// folder to another computer never adds it to that computer's startup.
pub fn heal_autostart() {
    let mut cfg = Config::load();
    if !cfg.autostart || autostart_blocked() {
        return;
    }
    if dictagram::portable().is_some() && !registered() {
        cfg.autostart = false;
        cfg.save();
    } else {
        set_autostart(true);
    }
}

pub fn set_autostart(on: bool) {
    let sub = wide(RUN);
    let name = run_name();
    unsafe {
        if on {
            // switching it on here also lifts a Task Manager block
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(APPROVED).as_ptr(), name.as_ptr());
            let exe = std::env::current_exe().unwrap_or_default();
            let cmd = wide(&format!("\"{}\" --startup", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr(), REG_SZ, cmd.as_ptr() as _, (cmd.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr());
        }
    }
}

/// The program behind `window`, when it is another copy than this one.
pub fn other_copy(window: HWND) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    let (mut pid, mut name, mut len) = (0u32, [0u16; 1024], 1024u32);
    unsafe {
        GetWindowThreadProcessId(window, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let read = QueryFullProcessImageNameW(process, 0, name.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if read == 0 {
            return None;
        }
    }
    let other = String::from_utf16_lossy(&name[..len as usize]);
    let mine = std::env::current_exe().ok()?.to_string_lossy().to_lowercase();
    (other.to_lowercase() != mine).then_some(other)
}

/// A plain Windows message, for what has to be said before there is any window of ours.
pub fn tell(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_SETFOREGROUND, MessageBoxW};
    #[cfg(feature = "uitest")]
    if true {
        return probe("told.txt", text);
    }
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("Dictagram").as_ptr(), MB_ICONINFORMATION | MB_SETFOREGROUND) };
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

/// Puts a floating window in front of every other one, without taking the keyboard. Showing it
/// is not enough: it would come back behind any window that went on top since.
pub fn raise(hwnd: HWND) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    unsafe { SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) };
}

/// How often the hooks are put back.
const HOOK_EVERY: u32 = if cfg!(feature = "uitest") { 2_000 } else { 10_000 };

/// A new hook first, the old one off after: at no moment is the key unwatched.
unsafe fn renew(hook: &mut windows_sys::Win32::UI::WindowsAndMessaging::HHOOK, kind: i32, proc: unsafe extern "system" fn(i32, usize, isize) -> isize) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let fresh = unsafe { SetWindowsHookExW(kind, Some(proc), null_mut(), 0) };
    if fresh.is_null() {
        return trouble("the keyboard or mouse hook could not be put back");
    }
    unsafe { UnhookWindowsHookEx(std::mem::replace(hook, fresh)) };
    #[cfg(feature = "uitest")]
    note("hooks.txt", "ok ");
}

/// Sends the talk key to the window: 1 press, 0 release, 2 used in a shortcut, 3 pressed with
/// Shift down, 4 keep it open (hands-free), 5 used with the mouse; each with when it happened
/// (milliseconds since Windows started). 6 is a key taken for the settings, with which one.
fn post(what: usize, with: u32) {
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(TARGET.load(Relaxed) as HWND, ID.load(Relaxed) as u32, what, with as isize) };
}

/// Right Ctrl let go where no hook hears it (the lock screen, a permission prompt, an
/// administrator's window): Windows knows the key is up, so the release is sent now.
fn lost_release() {
    if TALK.load(Relaxed) == 0xA3 && unsafe { GetAsyncKeyState(0xA3) } >= 0 && HELD.swap(false, Relaxed) {
        post(0, unsafe { GetTickCount() });
        trouble("a release of the talk key never arrived");
    }
}

/// Both hooks live on a thread of their own, so no key or click ever waits for drawing, and
/// Windows never drops the talk key for answering late. Clicks elsewhere may move the caret.
fn watch_input() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};
    std::thread::spawn(|| unsafe {
        // ahead of the recognizer, which fills every core: Windows drops a hook that answers late
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let mut keys = SetWindowsHookExW(WH_KEYBOARD_LL, Some(right_ctrl), null_mut(), 0);
        let mut mouse = SetWindowsHookExW(WH_MOUSE_LL, Some(clicked), null_mut(), 0);
        // and it drops one without saying so (a busy or paged-out PC, after sleep), so both are
        // put back every few seconds
        SetTimer(null_mut(), 0, HOOK_EVERY, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_TIMER {
                renew(&mut keys, WH_KEYBOARD_LL, right_ctrl);
                renew(&mut mouse, WH_MOUSE_LL, clicked);
                lost_release();
            }
        }
    });
}

unsafe extern "system" fn clicked(code: i32, wp: usize, lp: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if code < 0 {
        return unsafe { CallNextHookEx(null_mut(), code, wp, lp) };
    }
    let click = unsafe { &*(lp as *const MSLLHOOKSTRUCT) };
    let message = wp as u32;
    let button = matches!(message, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN);
    if click.dwExtraInfo != crate::field::OWN_CLICK {
        // the two side buttons can be the talk key
        if matches!(message, WM_XBUTTONDOWN | WM_XBUTTONUP) {
            let vk = if click.mouseData >> 16 == 1 { 0x05 } else { 0x06 };
            let down = message == WM_XBUTTONDOWN;
            if captured(vk, down) {
                return 1;
            }
            let ours = TALK.load(Relaxed) == vk;
            let foreign = ours && down && !HELD.load(Relaxed) && other_held(vk);
            if ours && down {
                PASSED.store(foreign, Relaxed);
            }
            let passed = foreign || (ours && !down && PASSED.swap(false, Relaxed));
            if ours && !passed {
                if down {
                    // a button does not repeat: one already down means its release was lost
                    if HELD.swap(true, Relaxed) {
                        post(0, click.time);
                    }
                    post(if unsafe { GetAsyncKeyState(0x10) } < 0 { 3 } else { 1 }, click.time);
                } else if HELD.swap(false, Relaxed) {
                    post(0, click.time);
                }
                return 1;
            }
        }
        // Ctrl + click, Ctrl + wheel
        if (button || message == WM_MOUSEWHEEL) && HELD.load(Relaxed) && in_shortcuts(TALK.load(Relaxed)) {
            post(5, click.time);
        }
    }
    if button {
        let mut owner = 0u32;
        unsafe { GetWindowThreadProcessId(WindowFromPoint(click.pt), &mut owner) };
        if owner != std::process::id() && click.dwExtraInfo != crate::field::OWN_CLICK {
            TOUCHED.store(true, Relaxed);
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wp, lp) }
}

/// The key to talk with (a virtual key code); 0 for none.
static TALK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0xA3);
/// When the talk key last went down, to tell a repeat from a new press.
static LAST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The settings window while it waits for a new talk key; 0 otherwise.
static CAPTURE: AtomicIsize = AtomicIsize::new(0);
/// A key taken for that: its release is kept too.
static TAKEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The two arrows Right Ctrl can take: ← pastes the last words again, → translates the clipboard.
const ARROWS: [(u32, usize); 2] = [(AGAIN_ARROW, 7), (CLIP_ARROW, 8)];
/// Right Ctrl + that arrow is switched on.
static ARROW_ON: [std::sync::atomic::AtomicBool; 2] = [const { std::sync::atomic::AtomicBool::new(false) }; 2];
/// When the arrow of that shortcut last came down (its repeats and release are kept); 0: not held.
static ARROW_TAKEN: [std::sync::atomic::AtomicU32; 2] = [const { std::sync::atomic::AtomicU32::new(0) }; 2];
/// An arrow that went on to Windows is still down: its release has to follow it.
static ARROW_PLAIN: [std::sync::atomic::AtomicBool; 2] = [const { std::sync::atomic::AtomicBool::new(false) }; 2];

pub fn arrow_again(on: bool) {
    ARROW_ON[0].store(on, Relaxed);
}

pub fn arrow_clip(on: bool) {
    ARROW_ON[1].store(on, Relaxed);
}

#[cfg(test)]
thread_local!(static RIGHT_CTRL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// Right Ctrl held with no Shift, Alt, Win or Left Ctrl.
fn right_ctrl_alone() -> bool {
    #[cfg(test)]
    return RIGHT_CTRL.with(|c| c.get()) && modifiers() == 0;
    #[cfg(not(test))]
    {
        let down = |k: i32| unsafe { GetAsyncKeyState(k) } < 0;
        down(0xA3) && ![0x10, 0x12, 0xA2, 0x5B, 0x5C].into_iter().any(down)
    }
}

pub fn set_talk_key(name: &str) {
    let key = talk_vk(name);
    if TALK.swap(key, Relaxed) != key {
        HELD.store(false, Relaxed);
        PASSED.store(false, Relaxed);
    }
    // as the talk key Caps Lock can no longer be switched off by hand, so it must not stay on
    if key == 0x14 && unsafe { GetKeyState(0x14) } & 1 != 0 {
        self::key(VK_CAPITAL, false);
        self::key(VK_CAPITAL, true);
    }
}

/// The next key or side button goes to `window`, and to no one else; null to stop waiting.
pub fn capture_talk_key(window: HWND) {
    CAPTURE.store(window as isize, Relaxed);
}

/// True: this key was taken for the settings. It keeps waiting until the window says stop.
fn captured(vk: u32, down: bool) -> bool {
    if !down {
        return TAKEN.compare_exchange(vk, 0, Relaxed, Relaxed).is_ok();
    }
    if TAKEN.load(Relaxed) == vk {
        return true; // its repeats
    }
    // modifiers wait for the key they belong to
    if matches!(vk, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5) {
        return false;
    }
    let window = CAPTURE.load(Relaxed);
    if window == 0 || unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize != window {
        return false;
    }
    TAKEN.store(vk, Relaxed);
    post(6, vk | if matches!(vk, 0x05 | 0x06) { 0 } else { modifiers() << 16 });
    true
}

/// A combination's main key never reaches Windows, so letting go of the others alone would open
/// a menu or Start, or switch the typing language: an unused key in between prevents that.
fn mask() {
    #[cfg(not(test))]
    std::thread::spawn(|| {
        key(0xE8, false);
        key(0xE8, true);
    });
}

/// Forgets a held key whose release will not arrive.
pub fn drop_hold() {
    HELD.store(false, Relaxed);
    PASSED.store(false, Relaxed);
}

/// True when `window` is another program's than `target`, which still exists: no words go there.
pub fn strayed(target: HWND, window: HWND) -> bool {
    let app = |w: HWND| {
        let mut pid = 0u32;
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(w, &mut pid) };
        pid
    };
    !target.is_null() && app(target) != 0 && app(window) != app(target)
}

/// Whether Windows has the key down. The tests press keys that no keyboard has.
fn windows_has_down(vk: u16) -> bool {
    cfg!(test) || unsafe { GetAsyncKeyState(vk as i32) } < 0
}

/// The talk key went down as part of another program's shortcut: it and its release pass by.
static PASSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
thread_local!(static OTHER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// Alt, Win or Ctrl already held as the talk key goes down (Alt + Ctrl, Alt + F4): not talking.
/// Shift stays out of it, as Shift + the talk key starts hands-free.
fn other_held(talk: u32) -> bool {
    #[cfg(test)]
    return talk != 0 && OTHER.with(|o| o.get());
    // (AltGr keyboards send a Left Ctrl of their own with Right Alt)
    #[cfg(not(test))]
    [0x5B, 0x5C, 0xA2, 0xA3, 0xA4, 0xA5]
        .iter()
        .any(|&vk| vk != talk && !(talk == 0xA5 && vk == 0xA2) && unsafe { GetAsyncKeyState(vk as i32) } < 0)
}

#[cfg(test)]
thread_local!(static MODS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });

/// Alt 1, Ctrl 2, Shift 4, Win 8, as RegisterHotKey counts them.
fn modifiers() -> u32 {
    #[cfg(test)]
    return MODS.with(|m| m.get());
    #[cfg(not(test))]
    {
        let down = |k: i32| unsafe { GetAsyncKeyState(k) } < 0;
        u32::from(down(0x12)) | u32::from(down(0x11)) << 1 | u32::from(down(0x10)) << 2 | u32::from(down(0x5B) || down(0x5C)) << 3
    }
}

/// Ctrl, Alt and Caps Lock held with something else is a shortcut, not talking.
fn in_shortcuts(vk: u32) -> bool {
    matches!(vk, 0xA3 | 0xA5 | 0x14)
}

/// A soft two-note tick: rising when listening starts, falling when it ends.
pub fn tick(start: bool) {
    crate::player::pause();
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
        // told when the screen locks: a held key is let go where no hook hears it
        unsafe { windows_sys::Win32::System::RemoteDesktop::WTSRegisterSessionNotification(hwnd, 0) };
    }
}

unsafe extern "system" fn right_ctrl(code: i32, wp: usize, lp: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if code >= 0 {
        let key = unsafe { &*(lp as *const KBDLLHOOKSTRUCT) };
        let down = wp as u32 == WM_KEYDOWN || wp as u32 == WM_SYSKEYDOWN;
        if key.flags & LLKHF_INJECTED == 0 {
            if captured(key.vkCode, down) {
                return 1;
            }
            let send = |what: usize| post(what, key.time);
            let talk = TALK.load(Relaxed);
            let (main, need) = (talk & 0xFFFF, talk >> 16);
            // a combination: only its main key is ours, and only when the others are down
            if need != 0 && key.vkCode == main {
                // after a long silence a down is no repeat: the release never arrived
                if down && key.time.wrapping_sub(LAST.swap(key.time, Relaxed)) > 2500 && HELD.swap(false, Relaxed) {
                    send(0);
                }
                if down && (HELD.load(Relaxed) || modifiers() == need) {
                    if !HELD.swap(true, Relaxed) {
                        send(1);
                        mask();
                    }
                    return 1;
                }
                if !down && HELD.swap(false, Relaxed) {
                    send(0);
                    return 1;
                }
            }
            // Right Ctrl + an arrow: the arrow, its repeats and its release are kept
            if let Some(i) = ARROWS.iter().position(|a| a.0 == key.vkCode) {
                if down {
                    let before = ARROW_TAKEN[i].load(Relaxed);
                    let repeat = before != 0 && key.time.wrapping_sub(before) <= 2500;
                    if repeat || (!ARROW_PLAIN[i].load(Relaxed) && ARROW_ON[i].load(Relaxed) && right_ctrl_alone()) {
                        ARROW_TAKEN[i].store(key.time.max(1), Relaxed);
                        if !repeat {
                            // what Right Ctrl began to record was this shortcut: drop it first
                            if talk == 0xA3 && HELD.load(Relaxed) {
                                send(2);
                            }
                            send(ARROWS[i].1);
                        }
                        return 1;
                    }
                    ARROW_TAKEN[i].store(0, Relaxed);
                    ARROW_PLAIN[i].store(true, Relaxed);
                } else {
                    ARROW_PLAIN[i].store(false, Relaxed);
                    if ARROW_TAKEN[i].swap(0, Relaxed) != 0 {
                        return 1;
                    }
                }
            }
            // a real key (not a modifier) ends the run of pastes
            let modifier = matches!(key.vkCode, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5);
            if down && !modifier && key.vkCode != talk {
                TOUCHED.store(true, Relaxed);
            }
            if talk != 0 && key.vkCode == talk {
                // the repeats and the release of a key that was let by
                if PASSED.load(Relaxed) && (!down || windows_has_down(talk as u16)) {
                    if !down {
                        PASSED.store(false, Relaxed);
                    }
                    return unsafe { CallNextHookEx(null_mut(), code, wp, lp) };
                }
                PASSED.store(false, Relaxed);
                if down && !HELD.load(Relaxed) && other_held(talk) {
                    PASSED.store(true, Relaxed);
                    return unsafe { CallNextHookEx(null_mut(), code, wp, lp) };
                }
                if down {
                    // a held key repeats, and Windows already has it down; one that is still up in its
                    // eyes is a new press, so a release that never arrived is made good first
                    let was = HELD.swap(true, Relaxed);
                    // (a key kept from Windows shows no state there, but after a long silence a
                    // down of it is no repeat)
                    let gap = key.time.wrapping_sub(LAST.swap(key.time, Relaxed));
                    let lost = was && if talk == 0xA3 { !windows_has_down(0xA3) } else { gap > 2500 };
                    if lost {
                        send(0);
                    }
                    if !was || lost {
                        let shift = unsafe { GetAsyncKeyState(0x10) } < 0;
                        send(if shift { 3 } else { 1 });
                    }
                } else if HELD.swap(false, Relaxed) {
                    send(0);
                }
                // only Right Ctrl goes on to other programs: Alt would open a menu, Caps Lock
                // change case, and an F key or Insert do its own job there
                if talk != 0xA3 {
                    return 1;
                }
            } else if HELD.load(Relaxed) && !(talk == 0xA5 && key.vkCode == 0xA2) {
                // (AltGr keyboards send a Left Ctrl of their own with Right Alt: not a key of the user's)
                match key.vkCode {
                    // Print Screen keeps the panel up (hands-free) so it can be in the picture;
                    // some keyboards only report its release
                    0x2C => send(4),
                    // Shift: hands-free, also the middle of Win+Shift+S
                    0xA0 | 0xA1 if down && need & 4 == 0 => send(4),
                    // Win by itself is not a Ctrl shortcut
                    0x5B | 0x5C => {}
                    // Win + Shift + S takes a picture of the panel
                    _ if down && in_shortcuts(talk) && unsafe { GetAsyncKeyState(0x5B) >= 0 && GetAsyncKeyState(0x5C) >= 0 } => send(2),
                    _ => {}
                }
            }
        }
    }
    unsafe { CallNextHookEx(null_mut(), code, wp, lp) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn spoken_commands_are_on_until_switched_off() {
        let old = super::Config::read("voice_commands=false\n");
        assert!(old.voice_commands && old.live_commands);
        let chosen = super::Config::read("voice_commands=false\nlive_commands=false\nvoice_set=1\n");
        assert!(!chosen.voice_commands && !chosen.live_commands);
    }

    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    /// Feeds one key to the hook: what it told the app, and whether the key was kept from other programs.
    fn press(vk: u32, down: bool) -> (Vec<usize>, bool) {
        press_at(vk, down, 0)
    }

    fn press_at(vk: u32, down: bool, time: u32) -> (Vec<usize>, bool) {
        let key = KBDLLHOOKSTRUCT { vkCode: vk, scanCode: 0, flags: 0, time, dwExtraInfo: 0 };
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

    /// The hook's state is shared: one test at a time.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn a_combination_talks_like_any_key() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        ID.store(WM_APP as i32, Relaxed);
        TARGET.store(0, Relaxed);
        TALK.store(talk_vk("chord:6:32"), Relaxed);
        HELD.store(false, Relaxed);
        let window = 7 as HWND;
        pasted(window);
        MODS.with(|m| m.set(6));
        assert_eq!(press_at(0x20, true, 10_000), (vec![1], true));
        assert_eq!(press_at(0x20, true, 10_030), (vec![], true)); // repeating
        assert_eq!(press(0xA0, true), (vec![], false)); // Shift is part of it: not hands-free
        MODS.with(|m| m.set(0)); // the modifiers let go first
        assert_eq!(press_at(0x20, false, 10_200), (vec![0], true));
        assert!(follows_on(window), "our own shortcut counted as typing");
        assert_eq!(press(0x20, true), (vec![], false)); // a plain space is typing
        assert_eq!(press(0x20, false), (vec![], false));
        assert!(!follows_on(window));
        MODS.with(|m| m.set(6)); // a release that never arrived
        press_at(0x20, true, 20_000);
        assert_eq!(press_at(0x20, true, 30_000).0, vec![0, 1]);
        press_at(0x20, false, 30_100);
        MODS.with(|m| m.set(0));
    }

    #[test]
    fn right_ctrl_and_left_arrow_paste_again() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        ID.store(WM_APP as i32, Relaxed);
        TARGET.store(0, Relaxed);
        TALK.store(0xA3, Relaxed);
        HELD.store(false, Relaxed);
        arrow_again(true);
        let ctrl = |down: bool| RIGHT_CTRL.with(|c| c.set(down));
        // on its own the arrow stays the program's
        assert_eq!(press(0x25, true), (vec![], false));
        assert_eq!(press(0x25, false), (vec![], false));
        // the recording Right Ctrl began is dropped, then the words are pasted
        ctrl(true);
        assert_eq!(press(0xA3, true), (vec![1], false));
        assert_eq!(press_at(0x25, true, 10_000), (vec![2, 7], true));
        assert_eq!(press_at(0x25, true, 10_030), (vec![], true));
        assert_eq!(press_at(0x25, false, 10_100), (vec![], true));
        assert_eq!(press(0xA3, false), (vec![0], false));
        // an arrow already held when Right Ctrl comes down: its release must reach Windows
        ctrl(false);
        press(0x25, true);
        ctrl(true);
        assert!(!press(0x25, true).1);
        assert!(!press(0x25, false).1);
        // with Shift it selects words, as everywhere
        MODS.with(|m| m.set(4));
        assert!(!press(0x25, true).1);
        press(0x25, false);
        MODS.with(|m| m.set(0));
        arrow_again(false);
        assert!(!press(0x25, true).1);
        press(0x25, false);
        // the right arrow is its own switch: the clipboard, translated
        arrow_clip(true);
        assert_eq!(press(0xA3, true), (vec![1], false));
        assert_eq!(press_at(0x27, true, 20_000), (vec![2, 8], true));
        assert_eq!(press_at(0x27, false, 20_100), (vec![], true));
        assert_eq!(press(0xA3, false), (vec![0], false));
        arrow_clip(false);
        assert!(!press(0x27, true).1);
        press(0x27, false);
        ctrl(false);
    }

    #[test]
    fn combination_names() {
        assert_eq!(talk_name(0x20 | 6 << 16).as_deref(), Some("chord:6:32"));
        assert_eq!(talk_label("chord:3:68").as_deref(), Some("Ctrl + Alt + D"));
        assert_eq!(talk_name(0x41 | 4 << 16), None); // Shift + A types
        assert_eq!(talk_vk("chord:0:65"), 0xA3);
    }

    #[test]
    fn the_old_second_shortcut_moves_over() {
        let c = Config::read("talk_key=off\nmods=6\nvk=32\ncombo=true\n");
        assert_eq!((c.talk_key.as_str(), c.talk_mode.as_str()), ("chord:6:32", "tap"));
        assert_eq!(Config::read("talk_key=rctrl\nmods=3\nvk=68\ncombo=true\n").talk_key, "rctrl");
    }

    #[test]
    fn words_stay_in_their_program() {
        let (desktop, shell) = unsafe { (GetDesktopWindow(), GetShellWindow()) };
        assert!(strayed(shell, desktop));
        assert!(!strayed(shell, shell));
        assert!(!strayed(null_mut(), desktop)); // started from the tray: wherever the focus is
    }

    #[test]
    fn shift_alone_is_no_shortcut() {
        assert!(!shortcut_fits(4, 0x41), "Shift + A would take capital A away");
        assert!(shortcut_fits(3, 0x44) && shortcut_fits(0, 0x77) && shortcut_fits(4, 0x77));
    }

    #[test]
    fn double_tap_also_holds() {
        assert_eq!(how_to("rctrl", "double"), "Hold or double-tap Right Ctrl and speak");
    }

    #[test]
    fn talk_key_names() {
        assert_eq!(talk_label("rctrl").as_deref(), Some("Right Ctrl"));
        assert_eq!(talk_label("off"), None);
        assert_eq!(talk_name(0x77).as_deref(), Some("vk:119"));
        assert_eq!(talk_label("vk:119").as_deref(), Some("F8"));
        assert_eq!(talk_vk("vk:65"), 0xA3); // a letter can never be it
        assert_eq!(talk_name(0x41), None);
        assert_eq!(how_to("rctrl", "tap-hold"), "Tap or hold Right Ctrl and speak");
        assert_eq!(how_to("off", "tap"), "Choose a shortcut to start dictating");
    }

    fn talk_key_in_another_shortcut() {
        ID.store(WM_APP as i32, Relaxed);
        TARGET.store(0, Relaxed);
        for vk in [0xA3, 0x77] {
            TALK.store(vk, Relaxed);
            HELD.store(false, Relaxed);
            OTHER.with(|o| o.set(true));
            assert_eq!(press(vk, true), (vec![], false));
            OTHER.with(|o| o.set(false)); // Alt let go first, the key still down
            assert_eq!(press(vk, true), (vec![], false));
            assert_eq!(press(vk, false), (vec![], false));
            assert_eq!(press(vk, true).0, vec![1]); // on its own it talks again
            assert_eq!(press(vk, false).0, vec![0]);
        }
    }

    #[test]
    fn talk_key_choices() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        talk_key_in_another_shortcut();
        // no window: what the hook posts lands in this thread's own queue
        ID.store(WM_APP as i32, Relaxed);
        TARGET.store(0, Relaxed);
        for (vk, swallowed) in [(0xA3, false), (0xA5, true), (0x14, true), (0x77, true), (0x2D, true)] {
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
        // an F key is part of no shortcut: typing while it is held changes nothing
        TALK.store(0x77, Relaxed);
        press(0x77, true);
        assert_eq!(press(0x41, true), (vec![], false));
        press(0x77, false);
        // a repeat is not a new press; after a release that never arrived, the next one still works
        assert_eq!(press_at(0x77, true, 10_000), (vec![1], true));
        assert_eq!(press_at(0x77, true, 10_030), (vec![], true));
        assert_eq!(press_at(0x77, true, 40_000), (vec![0, 1], true));
        press_at(0x77, false, 40_100);
        // switched off: the key is nobody's business
        TALK.store(0, Relaxed);
        assert_eq!(press(0xA3, true), (vec![], false));
    }
}
