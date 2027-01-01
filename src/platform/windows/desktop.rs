//! What the window and the app need from Windows. Every system's `desktop` file has the same
//! functions; shared code calls only these.
use std::path::Path;
use std::ptr::{null, null_mut};

#[cfg(feature = "uitest")]
use tiny_skia::Pixmap;
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

#[path = "appicon.rs"]
mod appicon;
pub use self::appicon::of as app_icon;

use crate::platform::LocalTime;

pub(super) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn local_time() -> LocalTime {
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    LocalTime { year: t.wYear, month: t.wMonth, day: t.wDay, hour: t.wHour, minute: t.wMinute, second: t.wSecond, millis: t.wMilliseconds }
}

/// Windows' own icon font.
pub fn icon_family() -> Option<&'static str> {
    static FLUENT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let fluent = *FLUENT.get_or_init(|| Path::new("C:\\Windows\\Fonts\\SegoeIcons.ttf").exists());
    Some(if fluent { "Segoe Fluent Icons" } else { "Segoe MDL2 Assets" })
}

pub fn locale() -> String {
    let mut buf = [0u16; 85];
    let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]) } else { "en-US".into() }
}

/// Lends a font to the system's own text boxes; the handle gives it back.
pub fn lend_font(data: &[u8]) -> Option<usize> {
    let count = 0u32;
    let handle = unsafe { AddFontMemResourceEx(data.as_ptr().cast(), data.len() as u32, std::ptr::null(), &count) };
    (!handle.is_null()).then_some(handle as usize)
}

pub fn return_font(handle: usize) {
    unsafe { RemoveFontMemResourceEx(handle as _) };
}

/// Plays a WAV held in memory; the caller keeps it until `stop_sound`.
pub fn play_wave(wav: &[u8]) {
    unsafe { PlaySoundW(wav.as_ptr().cast(), null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
}

pub fn stop_sound() {
    unsafe { PlaySoundW(null(), null_mut(), 0) };
}

pub fn update_asset(portable: bool) -> &'static str {
    if portable { "Dictagram-Portable.zip" } else { "Dictagram-Setup.exe" }
}

/// Starts a downloaded installer: above 32 it runs, 5 means the person said no.
pub fn run_installer(file: &Path) -> isize {
    let file = wide(&file.to_string_lossy());
    unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), file.as_ptr(), wide("--quiet").as_ptr(), null(), 1) as isize }
}

/// Shows premultiplied RGBA pixels in a layered window at this place.
pub fn present(hwnd: *mut core::ffi::c_void, rgba: &[u8], width: u32, height: u32, x: i32, y: i32, alpha: u8) {
    #[cfg(feature = "uitest")]
    if let Some(dir) = std::env::var_os("DG_SHOTS") {
        let mut class = [0u16; 64];
        let n = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW(hwnd, class.as_mut_ptr(), 64) } as usize;
        if let Some(pix) = tiny_skia::IntSize::from_wh(width, height).and_then(|size| Pixmap::from_vec(rgba.to_vec(), size)) {
            let _ = pix.save_png(Path::new(&dir).join(format!("{}.png", String::from_utf16_lossy(&class[..n]))));
        }
    }
    let (w, h) = (width as i32, height as i32);
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let info = bitmap_info(w, h);
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !bitmap.is_null() && !bits.is_null() {
            let out = std::slice::from_raw_parts_mut(bits.cast::<u8>(), rgba.len());
            for (to, from) in out.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
                to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
            }
            let old = SelectObject(dc, bitmap as _);
            let (at, size, zero) = (windows_sys::Win32::Foundation::POINT { x, y }, windows_sys::Win32::Foundation::SIZE { cx: w, cy: h }, windows_sys::Win32::Foundation::POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, screen, &at, &size, dc, &zero, 0, &blend, ULW_ALPHA);
            SelectObject(dc, old);
            DeleteObject(bitmap as _);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

/// The screen behind, as BGRA rows.
pub fn grab_screen(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let mut data = vec![0u8; (w * h * 4) as usize];
    let mut ok = false;
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let info = bitmap_info(w, h);
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !bitmap.is_null() && !bits.is_null() {
            let old = SelectObject(dc, bitmap as _);
            ok = BitBlt(dc, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT) != 0;
            if ok {
                std::ptr::copy_nonoverlapping(bits.cast::<u8>(), data.as_mut_ptr(), data.len());
            }
            SelectObject(dc, old);
            DeleteObject(bitmap as _);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
    ok.then_some(data)
}

fn bitmap_info(w: i32, h: i32) -> BITMAPINFO {
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h; // top row first
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info
}

/// The most an update file may weigh.
const MOST: usize = 200 << 20;

struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn handle(h: *mut core::ffi::c_void) -> Result<Handle, String> {
    if h.is_null() { Err(format!("No connection ({})", std::io::Error::last_os_error())) } else { Ok(Handle(h)) }
}

/// Fetches an https address, following redirects; gives the status and the body.
pub fn fetch_all(url: &str) -> Result<(u32, Vec<u8>), String> {
    let fail = || format!("No connection ({})", std::io::Error::last_os_error());
    let (host, path) = url.strip_prefix("https://").and_then(|u| u.split_once('/')).ok_or("bad address")?;
    unsafe {
        let session = handle(WinHttpOpen(wide("Dictagram").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 20_000, 20_000, 30_000, 30_000);
        let connect = handle(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let path = wide(&format!("/{path}"));
        let request = handle(WinHttpOpenRequest(connect.0, wide("GET").as_ptr(), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE))?;
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err(fail());
        }
        let (mut status, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&mut status as *mut u32).cast(), &mut n, null_mut());
        let (mut body, mut buf) = (Vec::new(), vec![0u8; 64 * 1024]);
        loop {
            let mut read = 0u32;
            if WinHttpReadData(request.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut read) == 0 {
                return Err(fail());
            }
            if read == 0 {
                return Ok((status, body));
            }
            body.extend_from_slice(&buf[..read as usize]);
            if body.len() > MOST {
                return Err("The download is far too large".into());
            }
        }
    }
}

pub fn sha256(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    out.iter().map(|b| format!("{b:02x}")).collect()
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
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_MOVE, MOUSEINPUT, SendInput};
    if cfg!(feature = "uitest") {
        return;
    }
    let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: 0, dwFlags: MOUSEEVENTF_MOVE, time: 0, dwExtraInfo: 0 } } };
    unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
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
