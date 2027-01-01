//! Windows: folders, keyboards, and the system's own HTTP stack (so the system proxy is
//! honoured), checksums and free space.
use std::io::Read;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA1_ALG_HANDLE, BCryptHash};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyboardLayoutList;

use super::Response;

fn folder(var: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_else(|| ".".into()))
}

pub fn home() -> PathBuf {
    folder("USERPROFILE")
}

/// Where settings, history and words are kept.
pub fn settings_home() -> PathBuf {
    folder("APPDATA")
}

/// Where large files such as models go.
pub fn local_home() -> PathBuf {
    folder("LOCALAPPDATA")
}

/// Where other programs keep their settings.
pub fn programs_config_home() -> PathBuf {
    folder("APPDATA")
}

/// Whether `dir` holds a command of this name.
pub fn command_in(dir: &Path, name: &str) -> bool {
    ["exe", "cmd", "bat", "ps1"].iter().any(|x| dir.join(format!("{name}.{x}")).is_file())
}

/// Russian and Ukrainian ride along in the English model: guessed only with their keyboard.
pub fn has_keyboard(code: &str) -> bool {
    let id = match code {
        "ru" => 0x19,
        "uk" => 0x22,
        _ => return true,
    };
    let mut list = [std::ptr::null_mut(); 32];
    let n = unsafe { GetKeyboardLayoutList(list.len() as i32, list.as_mut_ptr()) };
    list.iter().take(n.max(0) as usize).any(|&layout| layout as usize & 0x3ff == id)
}

/// UTF-16 with the closing zero Windows wants.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Free bytes on the drive that holds the folder `there`.
pub fn free_bytes(there: &Path) -> Option<u64> {
    let mut free = 0u64;
    let ok = unsafe { GetDiskFreeSpaceExW(wide(&there.to_string_lossy()).as_ptr(), &mut free, null_mut(), null_mut()) };
    (ok != 0).then_some(free)
}

pub fn sha1(data: &[u8]) -> [u8; 20] {
    let mut out = [0u8; 20];
    unsafe { BCryptHash(BCRYPT_SHA1_ALG_HANDLE, null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 20) };
    out
}

struct Handle(*mut core::ffi::c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn handle(h: *mut core::ffi::c_void) -> Result<Handle, String> {
    if h.is_null() { Err(fail()) } else { Ok(Handle(h)) }
}

fn fail() -> String {
    format!("network error: {}", std::io::Error::last_os_error())
}

/// The handles of one request, closed in this order when the body is done with.
struct Body {
    request: Handle,
    _connect: Handle,
    _session: Handle,
}

impl Read for Body {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let mut read = 0u32;
        let len = buf.len().min(u32::MAX as usize) as u32;
        if unsafe { WinHttpReadData(self.request.0, buf.as_mut_ptr().cast(), len, &mut read) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(read as usize)
    }
}

/// HTTPS GET of `path` on `host`, asking for what comes after the first `from` bytes.
pub fn get(host: &str, path: &str, from: u64) -> Result<Response, String> {
    unsafe {
        let session = handle(WinHttpOpen(wide("Dictagram").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 20_000, 20_000, 30_000, 30_000);
        let connect = handle(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let path = wide(path);
        let request = handle(WinHttpOpenRequest(connect.0, wide("GET").as_ptr(), path.as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE))?;
        let range = wide(&format!("Range: bytes={from}-"));
        let (headers, len) = if from > 0 { (range.as_ptr(), (range.len() - 1) as u32) } else { (null(), 0) };
        if WinHttpSendRequest(request.0, headers, len, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err(fail());
        }
        let (mut status, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), (&mut status as *mut u32).cast(), &mut n, null_mut());
        Ok(Response { status, body: Box::new(Body { request, _connect: connect, _session: session }) })
    }
}

mod desktop;
pub use self::desktop::*;
mod capture;
pub use self::capture::Capture;
