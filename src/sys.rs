//! Settings, clipboard, auto-paste, start with Windows.
use std::path::PathBuf;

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
    pub paste: bool,
    pub enter: bool,
    pub autostart: bool,
}

pub fn data_dir() -> PathBuf {
    let d = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_else(|| ".".into())).join("Dictagram");
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Config {
    pub fn load() -> Config {
        // Ctrl+Shift+Space
        let mut c = Config { mods: MOD_CONTROL | MOD_SHIFT, vk: VK_SPACE as u32, lang: String::new(), mixed: true, paste: true, enter: false, autostart: false };
        for line in std::fs::read_to_string(data_dir().join("settings.txt")).unwrap_or_default().lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "mods" => c.mods = v.parse().unwrap_or(c.mods),
                "vk" => c.vk = v.parse().unwrap_or(c.vk),
                "lang" => c.lang = v.to_string(),
                "mixed" => c.mixed = v == "true",
                "paste" => c.paste = v == "true",
                "enter" => c.enter = v == "true",
                "autostart" => c.autostart = v == "true",
                _ => {}
            }
        }
        c
    }

    pub fn save(&self) {
        let text = format!("mods={}\nvk={}\nlang={}\nmixed={}\npaste={}\nenter={}\nautostart={}\n", self.mods, self.vk, self.lang, self.mixed, self.paste, self.enter, self.autostart);
        let _ = std::fs::write(data_dir().join("settings.txt"), text);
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

/// Custom names and jargon, one per line, in words.txt.
pub fn phrases() -> Vec<String> {
    std::fs::read_to_string(data_dir().join("words.txt")).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

fn set_clipboard(owner: HWND, text: &str) -> bool {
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

fn key(vk: u16, up: bool) {
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { 0 }, time: 0, dwExtraInfo: 0 } },
    };
    unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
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

pub fn set_autostart(on: bool) {
    let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = wide("Dictagram");
    unsafe {
        if on {
            let exe = std::env::current_exe().unwrap_or_default();
            let cmd = wide(&format!("\"{}\"", exe.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr(), REG_SZ, cmd.as_ptr() as _, (cmd.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, sub.as_ptr(), name.as_ptr());
        }
    }
}

/// A tap of Right Ctrl alone (not part of a combination) acts as the hotkey `id`.
pub fn hook_right_ctrl(hwnd: HWND, id: i32) {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    ID.store(id, Relaxed);
    if TARGET.swap(hwnd as isize, Relaxed) == 0 {
        unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(right_ctrl), std::ptr::null_mut(), 0) };
    }
}

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering::Relaxed};
static TARGET: AtomicIsize = AtomicIsize::new(0);
static ID: AtomicI32 = AtomicI32::new(0);
static HELD: AtomicBool = AtomicBool::new(false);

unsafe extern "system" fn right_ctrl(code: i32, wp: usize, lp: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    if code >= 0 {
        let key = unsafe { &*(lp as *const KBDLLHOOKSTRUCT) };
        let down = wp as u32 == WM_KEYDOWN || wp as u32 == WM_SYSKEYDOWN;
        if key.flags & LLKHF_INJECTED == 0 {
            // 1 press, 0 release, 2 used as a normal Ctrl, 3 with Shift (hands-free)
            let send = |what: usize| unsafe { PostMessageW(TARGET.load(Relaxed) as HWND, ID.load(Relaxed) as u32, what, 0) };
            if key.vkCode == 0xA3 {
                if down {
                    if !HELD.swap(true, Relaxed) {
                        let shift = unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x10) } < 0;
                        send(if shift { 3 } else { 1 });
                    }
                } else if HELD.swap(false, Relaxed) {
                    send(0);
                }
            } else if down && HELD.load(Relaxed) {
                send(if matches!(key.vkCode, 0xA0 | 0xA1) { 3 } else { 2 });
            }
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wp, lp) }
}