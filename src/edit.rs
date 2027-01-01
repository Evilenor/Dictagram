//! One subtitle line, edited where it is: a real Windows edit box laid over its row, so the caret,
//! selection, undo, right-to-left text and input methods behave as they do everywhere else.

use std::sync::atomic::{AtomicIsize, Ordering::SeqCst};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, SetFocus, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_SHIFT, VK_TAB, VK_UP};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Posted to the owner: wparam says what was asked, lparam which box asked.
pub const DONE: u32 = WM_APP + 77;
pub const KEEP: usize = 0;
pub const DROP: usize = 1;
pub const NEXT: usize = 2;
pub const BACK: usize = 3;
pub const CLOSE: usize = 4;
/// Ctrl + Enter in the large box: do it now.
pub const NOW: usize = 5;

static OLD: AtomicIsize = AtomicIsize::new(0);
static BRUSH: AtomicIsize = AtomicIsize::new(0);
const PAPER: u32 = 0x0026_1e1c; // 0x00BBGGRR

fn wide(t: &str) -> Vec<u16> {
    t.encode_utf16().chain([0]).collect()
}

pub struct Field {
    pub hwnd: HWND,
    pub line: usize,
    /// The file whose line this is.
    pub of: std::path::PathBuf,
    font: HFONT,
}

/// `area` is in the owner's client pixels.
pub fn open(owner: HWND, line: usize, text: &str, area: [f32; 4], s: f32, rtl: bool) -> Field {
    unsafe {
        let mut at = POINT { x: area[0] as i32, y: area[1] as i32 };
        ClientToScreen(owner, &mut at);
        let side = if rtl { (WS_EX_RTLREADING | WS_EX_RIGHT, ES_RIGHT) } else { (0, 0) };
        let style = WS_POPUP | WS_VISIBLE | (ES_MULTILINE | ES_AUTOHSCROLL | side.1) as u32;
        let (w, h) = (area[2] as i32, area[3] as i32);
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | side.0, wide("EDIT").as_ptr(), wide(text).as_ptr(), style, at.x, at.y, w, h, owner, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        let (family, weight) = crate::fonts::for_typing(rtl);
        let font = CreateFontW(-(13.5 * s) as i32, 0, 0, 0, weight as i32, 0, 0, 0, 1, 0, 0, 5, 0, wide(&family).as_ptr());
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        let inner = RECT { left: (2.0 * s) as i32, top: (h - (19.0 * s) as i32) / 2, right: w - (2.0 * s) as i32, bottom: h };
        SendMessageW(hwnd, 0x00B3 /* EM_SETRECT */, 0, &inner as *const RECT as isize);
        OLD.store(SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc as *const () as isize), SeqCst);
        SetFocus(hwnd);
        let end = text.encode_utf16().count();
        SendMessageW(hwnd, 0x00B1 /* EM_SETSEL */, end, end as isize);
        Field { hwnd, line, of: Default::default(), font }
    }
}

impl Field {
    pub fn text(&self) -> String {
        let mut b = vec![0u16; unsafe { GetWindowTextLengthW(self.hwnd) } as usize + 1];
        let n = unsafe { GetWindowTextW(self.hwnd, b.as_mut_ptr(), b.len() as i32) } as usize;
        String::from_utf16_lossy(&b[..n]).split(['\r', '\n']).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ").trim().to_string()
    }

    /// Everything in the box, lines kept.
    pub fn all(&self) -> String {
        let mut b = vec![0u16; unsafe { GetWindowTextLengthW(self.hwnd) } as usize + 1];
        let n = unsafe { GetWindowTextW(self.hwnd, b.as_mut_ptr(), b.len() as i32) } as usize;
        String::from_utf16_lossy(&b[..n]).replace('\r', "")
    }

    pub fn close(self) {
        unsafe {
            DestroyWindow(self.hwnd);
            DeleteObject(self.font);
        }
    }
}

/// A box of several lines, for text to translate: Enter starts a new line and long lines wrap.
pub fn open_area(owner: HWND, text: &str, area: [f32; 4], s: f32, rtl: bool) -> Field {
    unsafe {
        let mut at = POINT { x: area[0] as i32, y: area[1] as i32 };
        ClientToScreen(owner, &mut at);
        let side = if rtl { (WS_EX_RTLREADING | WS_EX_RIGHT, ES_RIGHT) } else { (0, 0) };
        let style = WS_POPUP | WS_VISIBLE | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN | side.1) as u32;
        let (w, h) = (area[2] as i32, area[3] as i32);
        let lines = text.replace('\n', "\r\n");
        let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW | side.0, wide("EDIT").as_ptr(), std::ptr::null(), style, at.x, at.y, w, h, owner, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        let (family, weight) = crate::fonts::for_typing(rtl);
        let font = CreateFontW(-(14.5 * s) as i32, 0, 0, 0, weight as i32, 0, 0, 0, 1, 0, 0, 5, 0, wide(&family).as_ptr());
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        SendMessageW(hwnd, 0x00C5 /* EM_SETLIMITTEXT */, 20_000, 0);
        SetWindowTextW(hwnd, wide(&lines).as_ptr());
        OLD.store(SetWindowLongPtrW(hwnd, GWLP_WNDPROC, area_proc as *const () as isize), SeqCst);
        SetFocus(hwnd);
        let end = lines.encode_utf16().count();
        SendMessageW(hwnd, 0x00B1 /* EM_SETSEL */, end, end as isize);
        SendMessageW(hwnd, 0x00B7 /* EM_SCROLLCARET */, 0, 0);
        Field { hwnd, line: 0, of: Default::default(), font }
    }
}

unsafe extern "system" fn area_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let ask = |what: usize| {
            PostMessageW(GetWindow(hwnd, GW_OWNER), DONE, what, hwnd as isize);
        };
        let ctrl = || GetKeyState(VK_CONTROL as i32) < 0;
        match msg {
            WM_KEYDOWN => match wp as u16 {
                VK_RETURN if ctrl() => { ask(NOW); return 0 }
                VK_ESCAPE | VK_TAB => { ask(CLOSE); return 0 }
                0x41 if ctrl() => { SendMessageW(hwnd, 0x00B1, 0, -1); return 0 }
                _ => {}
            },
            WM_CHAR if matches!(wp, 1 | 9 | 10 | 27) => return 0,
            // no scroll bar, so the wheel is carried by hand
            WM_MOUSEWHEEL => {
                let lines = -((wp >> 16) as u16 as i16 as isize) / 40;
                SendMessageW(hwnd, 0x00B6 /* EM_LINESCROLL */, 0, lines);
                return 0;
            }
            WM_KILLFOCUS => ask(KEEP),
            _ => {}
        }
        CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(OLD.load(SeqCst)), hwnd, msg, wp, lp)
    }
}

/// The open box's text with its lines.
pub fn full() -> Option<String> {
    OPEN.with(|o| o.borrow().as_ref().map(Field::all))
}

/// The owner's answer to WM_CTLCOLOREDIT: cream on the row's own dark.
pub fn colors(dc: HDC) -> LRESULT {
    unsafe {
        SetTextColor(dc, 0x00e6_f2f7);
        SetBkColor(dc, PAPER);
        if BRUSH.load(SeqCst) == 0 {
            BRUSH.store(CreateSolidBrush(PAPER) as isize, SeqCst);
        }
    }
    BRUSH.load(SeqCst)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let ask = |what: usize| {
            PostMessageW(GetWindow(hwnd, GW_OWNER), DONE, what, hwnd as isize);
        };
        match msg {
            WM_KEYDOWN => match wp as u16 {
                VK_RETURN => { ask(CLOSE); return 0 }
                VK_ESCAPE => { ask(DROP); return 0 }
                VK_TAB if GetKeyState(VK_SHIFT as i32) < 0 => { ask(BACK); return 0 }
                VK_TAB | VK_DOWN => { ask(NEXT); return 0 }
                VK_UP => { ask(BACK); return 0 }
                0x41 if GetKeyState(VK_CONTROL as i32) < 0 => { SendMessageW(hwnd, 0x00B1, 0, -1); return 0 }
                _ => {}
            },
            WM_CHAR if matches!(wp, 1 | 9 | 10 | 13 | 27) => return 0,
            WM_KILLFOCUS => ask(KEEP),
            _ => {}
        }
        CallWindowProcW(std::mem::transmute::<isize, WNDPROC>(OLD.load(SeqCst)), hwnd, msg, wp, lp)
    }
}

thread_local!(static OPEN: std::cell::RefCell<Option<Field>> = const { std::cell::RefCell::new(None) });

pub fn put(f: Field) {
    OPEN.with(|o| *o.borrow_mut() = Some(f));
}

/// The file whose line is open.
pub fn file() -> Option<std::path::PathBuf> {
    OPEN.with(|o| o.borrow().as_ref().map(|f| f.of.clone()))
}

pub fn take() -> Option<Field> {
    OPEN.with(|o| o.borrow_mut().take())
}

pub fn is(hwnd: isize) -> bool {
    OPEN.with(|o| o.borrow().as_ref().is_some_and(|f| f.hwnd as isize == hwnd))
}
