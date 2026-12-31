//! New versions from the project's GitHub releases: asked for, fetched, checked against the
//! release's SHA-256, then handed to the installer, or unpacked in place by a portable copy.
//! Nothing about the user is sent.
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::time::{Duration, SystemTime};

use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
use windows_sys::Win32::UI::Shell::ShellExecuteW;

use crate::sys::wide;

const LATEST: &str = "https://api.github.com/repos/Evilenor/Dictagram/releases/latest";
const DOWNLOADS: &str = "https://github.com/Evilenor/Dictagram/releases/download/";
const MOST: usize = 200 << 20;

#[derive(Clone, PartialEq, Debug)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Unknown,
    Checking,
    Latest,
    /// The project has no public release yet.
    Unpublished,
    Found(Release),
    Downloading(Release),
    Ready(Release),
    Failed(String),
}

pub static STATE: Mutex<State> = Mutex::new(State::Unknown);
/// Look for new versions without being asked, and fetch them.
pub static AUTO: AtomicBool = AtomicBool::new(true);
static BUSY: AtomicBool = AtomicBool::new(false);
/// The version a notice was last given for, and whether it was downloaded by then.
static TOLD: Mutex<Option<(String, bool)>> = Mutex::new(None);
/// Looks or downloads that failed in a row.
static MISSES: AtomicU32 = AtomicU32::new(0);
/// Set once a portable copy's new files are in place.
static RESTART: AtomicBool = AtomicBool::new(false);

pub fn restart_wanted() -> bool {
    RESTART.load(SeqCst)
}

/// The file of a release this copy updates itself from.
fn asset() -> &'static str {
    if dictagram::portable().is_some() { "Dictagram-Portable.zip" } else { "Dictagram-Setup.exe" }
}

fn numbers(v: &str) -> Option<[u32; 3]> {
    let mut out = [0; 3];
    let mut parts = v.trim().trim_start_matches('v').split('.');
    for n in &mut out {
        match parts.next() {
            Some(p) => *n = p.parse().ok()?,
            None => break,
        }
    }
    parts.next().is_none().then_some(out)
}

pub fn newer(tag: &str, than: &str) -> bool {
    matches!((numbers(tag), numbers(than)), (Some(a), Some(b)) if a > b)
}

/// The string that follows a key: `: "this"`.
fn value(rest: &str) -> Option<&str> {
    rest.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?.split('"').next()
}

fn field<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let key = format!("\"{key}\"");
    value(&json[json.find(&key)? + key.len()..])
}

/// The release this answer offers, if it is newer than `than`.
pub fn parse(json: &str, than: &str) -> Result<Option<Release>, String> {
    parse_for(json, than, asset())
}

fn parse_for(json: &str, than: &str, wanted: &str) -> Result<Option<Release>, String> {
    const URL: &str = "\"browser_download_url\"";
    const DIGEST: &str = "\"digest\"";
    let tag = field(json, "tag_name").ok_or("GitHub gave an unexpected answer")?;
    if !newer(tag, than) {
        return Ok(None);
    }
    let mut from = 0;
    for (at, _) in json.match_indices(URL) {
        let url = value(&json[at + URL.len()..]).unwrap_or_default();
        // an asset's checksum comes before its address
        let asset = &json[from..at];
        from = at + URL.len();
        if url.starts_with(DOWNLOADS) && url.ends_with(&format!("/{wanted}")) {
            let sha = asset.rfind(DIGEST).and_then(|d| value(&asset[d + DIGEST.len()..])).and_then(|v| v.strip_prefix("sha256:"));
            let sha = sha.filter(|h| h.len() == 64).ok_or("The release has no checksum, so it was not downloaded")?;
            return Ok(Some(Release { version: tag.trim_start_matches('v').into(), url: url.into(), sha256: sha.to_ascii_lowercase() }));
        }
    }
    Err(format!("Release {tag} has no {wanted} yet"))
}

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
fn get(url: &str) -> Result<(u32, Vec<u8>), String> {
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

fn sha256(data: &[u8]) -> String {
    let mut out = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    out.iter().map(|b| format!("{b:02x}")).collect()
}

fn folder() -> PathBuf {
    if dictagram::portable().is_some() {
        return dictagram::data_dir().join("update");
    }
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into())).join("Dictagram").join("update")
}

fn file_of(r: &Release) -> PathBuf {
    let (name, kind) = asset().rsplit_once('.').unwrap_or((asset(), ""));
    folder().join(format!("{name}-{}.{kind}", r.version))
}

fn verified(r: &Release) -> bool {
    std::fs::read(file_of(r)).is_ok_and(|data| sha256(&data) == r.sha256)
}

fn fetch(r: &Release) -> Result<(), String> {
    if verified(r) {
        return Ok(());
    }
    let (status, body) = get(&r.url)?;
    if status != 200 {
        return Err(format!("The server answered {status}"));
    }
    if sha256(&body) != r.sha256 {
        return Err("The download did not match its checksum and was thrown away".into());
    }
    std::fs::create_dir_all(folder()).map_err(|e| e.to_string())?;
    // older downloads go
    for old in std::fs::read_dir(folder()).into_iter().flatten().flatten() {
        if old.file_name().to_string_lossy().starts_with("Dictagram-") {
            let _ = std::fs::remove_file(old.path());
        }
    }
    std::fs::write(file_of(r), body).map_err(|e| e.to_string())
}

fn look() -> Result<State, String> {
    let (status, body) = get(LATEST)?;
    match status {
        200 => Ok(parse(&String::from_utf8_lossy(&body), env!("CARGO_PKG_VERSION"))?.map_or(State::Latest, State::Found)),
        404 => Ok(State::Unpublished),
        403 | 429 => Err("GitHub is busy; try again later".into()),
        s => Err(format!("GitHub answered {s}")),
    }
}

fn set(state: State, news: &dyn Fn()) {
    *STATE.lock().unwrap() = state;
    news();
}

/// Looks for a newer version in the background because you asked; `download` also fetches it.
pub fn check(download: bool, news: impl Fn() + Send + 'static) {
    run(download, false, news)
}

fn run(download: bool, quiet: bool, news: impl Fn() + Send + 'static) {
    // a test never goes to the network
    #[cfg(feature = "uitest")]
    if true {
        // a portable test hands over a zip, as if it had just been downloaded
        if let Some(zip) = std::env::var_os("DG_UPDATE_ZIP").filter(|_| dictagram::portable().is_some()) {
            let data = std::fs::read(zip).unwrap_or_default();
            let r = Release { version: "9.9.9".into(), url: String::new(), sha256: sha256(&data) };
            let _ = std::fs::create_dir_all(folder()).and_then(|_| std::fs::write(file_of(&r), data));
            return set(State::Ready(r), &news);
        }
        return crate::sys::probe("update.txt", "check");
    }
    if BUSY.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let before = STATE.lock().unwrap().clone();
        if !quiet {
            set(State::Checking, &news);
        }
        let mut missed = false;
        let state = match look() {
            Ok(State::Found(r)) if download => {
                set(State::Downloading(r.clone()), &news);
                match fetch(&r) {
                    Ok(()) => State::Ready(r),
                    // unasked: say that it is out anyway, and fetch it on a later round
                    Err(e) => {
                        missed = true;
                        if quiet { State::Found(r) } else { State::Failed(e) }
                    }
                }
            }
            Ok(state) => state,
            // a round nobody asked for keeps what is already known
            Err(e) => {
                missed = true;
                if quiet { before } else { State::Failed(e) }
            }
        };
        MISSES.store(if missed { MISSES.load(SeqCst) + 1 } else { 0 }, SeqCst);
        // the result is in place before another look may start and overwrite it
        set(state, &news);
        BUSY.store(false, SeqCst);
    });
}

/// Runs the fetched installer, which closes the app, replaces it and starts it again. A portable
/// copy swaps the new files in itself and then asks the app to restart.
pub fn install(news: impl Fn() + Send + 'static) {
    let State::Ready(r) = STATE.lock().unwrap().clone() else { return };
    // Windows may wait on its permission prompt, so not on the window's thread
    std::thread::spawn(move || {
        if !verified(&r) {
            return set(State::Failed("The downloaded file changed; download it again".into()), &news);
        }
        #[cfg(feature = "uitest")]
        if dictagram::portable().is_none() {
            return crate::sys::probe("opened.txt", &file_of(&r).to_string_lossy());
        }
        // a second click while Windows is asking must not start a second installer
        static RUNNING: AtomicBool = AtomicBool::new(false);
        if RUNNING.swap(true, SeqCst) {
            return;
        }
        if let Some(home) = dictagram::portable() {
            let swapped = std::fs::read(file_of(&r)).map_err(|e| e.to_string()).and_then(|zip| crate::unpack::apply(&zip, home));
            match swapped {
                // RUNNING stays set: the app is on its way out
                Ok(()) => {
                    RESTART.store(true, SeqCst);
                    news();
                }
                Err(e) => {
                    RUNNING.store(false, SeqCst);
                    set(State::Failed(e), &news);
                }
            }
            return;
        }
        let file = wide(&file_of(&r).to_string_lossy());
        let done = unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), file.as_ptr(), wide("--quiet").as_ptr(), null(), 1) };
        if done as isize > 32 {
            // it closes the app; if it gives up instead, the button works again a little later
            std::thread::sleep(std::time::Duration::from_secs(15));
        }
        RUNNING.store(false, SeqCst);
        // 5: you said no to Windows' question, so the update simply stays waiting
        if done as isize == 5 {
            set(State::Ready(r), &news);
        } else if done as isize <= 32 {
            set(State::Failed("Windows did not allow the installer to run".into()), &news);
        }
    });
}

/// The version waiting for you, and whether it is already downloaded.
pub fn waiting() -> Option<(String, bool)> {
    match &*STATE.lock().unwrap() {
        State::Found(r) => Some((r.version.clone(), false)),
        State::Ready(r) => Some((r.version.clone(), true)),
        _ => None,
    }
}

/// What to say, once for each step, when a new version is waiting.
pub fn announce() -> Option<String> {
    let news = waiting()?;
    let mut told = TOLD.lock().unwrap();
    if told.as_ref() == Some(&news) {
        return None;
    }
    *told = Some(news.clone());
    let (version, ready) = news;
    Some(if ready {
        format!("Dictagram {version} is ready. Click here to update.")
    } else {
        format!("Dictagram {version} is out. Click here to update.")
    })
}

/// How long until the next unasked look: sooner while the last ones failed.
fn gap(misses: u32) -> Duration {
    Duration::from_secs(match misses {
        0 => 3 * 3600,
        1 => 120,
        2 => 600,
        _ => 3600,
    })
}

/// While automatic updates are on: a look shortly after start, then every few hours.
pub fn watch(news: impl Fn() + Clone + Send + 'static) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(30));
        let mut last: Option<SystemTime> = None;
        loop {
            // by the wall clock: time a laptop spends asleep does not count toward a thread's sleep
            let due = last.is_none_or(|t| t.elapsed().map_or(true, |d| d >= gap(MISSES.load(SeqCst))));
            if due && AUTO.load(SeqCst) && !matches!(*STATE.lock().unwrap(), State::Ready(_)) {
                last = Some(SystemTime::now());
                run(true, true, news.clone());
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("v0.2.0", "0.1.0") && newer("0.10", "0.9.9") && newer("v1", "0.1.0"));
        assert!(!newer("v0.1.0", "0.1.0") && !newer("v0.0.9", "0.1.0") && !newer("nightly", "0.1.0") && !newer("1.2.3.4", "0.1.0"));
    }

    #[test]
    fn reads_the_installer_from_a_release() {
        let (good, other) = ("A".repeat(64), "b".repeat(64));
        let base = format!("{DOWNLOADS}v0.2.0");
        let json = format!(r#"{{"tag_name":"v0.2.0","assets":[{{"name":"x.zip","digest":"sha256:{other}","browser_download_url":"{base}/x.zip"}},{{"name":"Dictagram-Setup.exe","digest": "sha256:{good}","browser_download_url": "{base}/Dictagram-Setup.exe"}}],"body":"\"tag_name\""}}"#);
        let r = parse(&json, "0.1.0").unwrap().unwrap();
        assert_eq!((r.version.as_str(), r.sha256.as_str()), ("0.2.0", "a".repeat(64).as_str()));
        assert_eq!(r.url, format!("{base}/Dictagram-Setup.exe"));
        assert_eq!(parse(&json, "0.2.0"), Ok(None));
        // no checksum, or an address outside the project: nothing is offered
        assert!(parse(&json.replace(&format!("\"sha256:{good}\""), "null"), "0.1.0").is_err());
        assert!(parse(&json.replace("Evilenor/Dictagram/releases", "someone/else/releases"), "0.1.0").is_err());
        // a portable copy takes the zip of the same release, and says so when there is none
        let zip = parse_for(&json.replace("x.zip", "Dictagram-Portable.zip"), "0.1.0", "Dictagram-Portable.zip").unwrap().unwrap();
        assert_eq!((zip.url, zip.sha256), (format!("{base}/Dictagram-Portable.zip"), "b".repeat(64)));
        assert!(parse_for(&json, "0.1.0", "Dictagram-Portable.zip").unwrap_err().contains("no Dictagram-Portable.zip"));
    }

    #[test]
    fn a_failed_look_is_tried_again_soon() {
        assert!(gap(1) < gap(2) && gap(2) < gap(3) && gap(3) < gap(0));
    }

    /// What an installed copy does after a release: find it, fetch it, check it.
    #[test]
    #[ignore = "needs the network"]
    fn our_latest_release_is_found_and_fetched() {
        let (status, body) = get(LATEST).unwrap();
        assert_eq!(status, 200);
        let r = parse(&String::from_utf8_lossy(&body), "0.0.1").unwrap().unwrap();
        let (status, file) = get(&r.url).unwrap();
        assert_eq!((status, sha256(&file)), (200, r.sha256.clone()));
        println!("latest release {} fetched and checked, {} bytes", r.version, file.len());
    }

    /// A real GitHub release, redirect and checksum included.
    #[test]
    #[ignore = "needs the network"]
    fn downloads_and_checks_a_real_file() {
        let (status, body) = get("https://api.github.com/repos/BurntSushi/ripgrep/releases/latest").unwrap();
        assert_eq!(status, 200);
        let json = String::from_utf8_lossy(&body);
        let url = field(&json, "browser_download_url").unwrap();
        let want = field(&json, "digest").unwrap().strip_prefix("sha256:").unwrap();
        let (status, file) = get(url).unwrap();
        assert_eq!((status, sha256(&file).as_str()), (200, want));
    }
}
