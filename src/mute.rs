//! The speakers go quiet while you speak and come back as they were. Core Audio, on a thread of
//! its own, so a slow audio service never holds up a key.
use std::sync::OnceLock;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use crate::sys::data_dir;

enum Ask {
    /// Silence them, after this many milliseconds (the starting tick is heard first).
    Quiet(u64),
    Back(Option<Sender<()>>),
}

pub fn quiet(after: u64) {
    let _ = keeper().send(Ask::Quiet(after));
}

pub fn back() {
    let _ = keeper().send(Ask::Back(None));
}

/// Before the program ends: does not return until the speakers are back (or a second has passed).
pub fn back_now() {
    let (tx, rx) = channel();
    if keeper().send(Ask::Back(Some(tx))).is_ok() {
        let _ = rx.recv_timeout(Duration::from_secs(1));
    }
}

/// Left behind by a run that ended while they were quiet: put right at the next start.
pub fn heal() {
    if marker().exists() {
        std::thread::spawn(|| {
            com();
            set(false);
            let _ = std::fs::remove_file(marker());
        });
    }
}

fn marker() -> std::path::PathBuf {
    data_dir().join("speakers-muted")
}

fn keeper() -> &'static Sender<Ask> {
    static KEEPER: OnceLock<Sender<Ask>> = OnceLock::new();
    KEEPER.get_or_init(|| {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            com();
            let (mut ours, mut due) = (false, None::<Instant>);
            loop {
                let next = match due {
                    Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
                    None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                };
                match next {
                    Ok(Ask::Quiet(after)) => due = Some(Instant::now() + Duration::from_millis(after)),
                    Ok(Ask::Back(done)) => {
                        due = None;
                        if std::mem::take(&mut ours) {
                            set(false);
                            let _ = std::fs::remove_file(marker());
                        }
                        if let Some(done) = done {
                            let _ = done.send(());
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        due = None;
                        // speakers the person muted themselves stay the person's business
                        if !ours && muted() == Some(false) {
                            let _ = std::fs::write(marker(), "");
                            ours = set(true);
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        tx
    })
}

// A test build never touches your speakers: it writes down what it would have done.
#[cfg(feature = "uitest")]
mod com_calls {
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    static STATE: AtomicBool = AtomicBool::new(false);

    pub fn com() {}
    pub fn muted() -> Option<bool> {
        Some(STATE.load(SeqCst))
    }
    pub fn set(on: bool) -> bool {
        STATE.store(on, SeqCst);
        crate::sys::note("speakers.txt", if on { "muted " } else { "back " });
        true
    }
}

#[cfg(not(feature = "uitest"))]
mod com_calls {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows_sys::core::{GUID, HRESULT};

    const ENUMERATOR_CLASS: GUID = GUID::from_u128(0xBCDE0395_E52F_467C_8E3D_C4579291692E);
    const ENUMERATOR: GUID = GUID::from_u128(0xA95664D2_9614_4F35_A746_DE8DB63617E6);
    const VOLUME: GUID = GUID::from_u128(0x5CDF2C82_841E_4546_9722_0CF74078229A);

    /// The method at `index` of a COM object's table.
    unsafe fn method<F: Copy>(object: *mut c_void, index: usize) -> F {
        unsafe {
            let table = *(object as *const *const usize);
            std::mem::transmute_copy(&*table.add(index))
        }
    }

    unsafe fn release(object: *mut c_void) {
        unsafe {
            let release: unsafe extern "system" fn(*mut c_void) -> u32 = method(object, 2);
            release(object);
        }
    }

    pub fn com() {
        unsafe { CoInitializeEx(null(), COINIT_MULTITHREADED as u32) };
    }

    /// The volume control of the speakers Windows plays through right now.
    unsafe fn with_volume<T>(f: impl FnOnce(*mut c_void) -> Option<T>) -> Option<T> {
        unsafe {
            let mut list = null_mut();
            if CoCreateInstance(&ENUMERATOR_CLASS, null_mut(), CLSCTX_ALL, &ENUMERATOR, &mut list) < 0 {
                return None;
            }
            // IMMDeviceEnumerator::GetDefaultAudioEndpoint(eRender, eConsole)
            let default: unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> HRESULT = method(list, 4);
            let mut device = null_mut();
            let found = default(list, 0, 0, &mut device) >= 0;
            release(list);
            if !found {
                return None;
            }
            // IMMDevice::Activate
            let activate: unsafe extern "system" fn(*mut c_void, *const GUID, u32, *const c_void, *mut *mut c_void) -> HRESULT = method(device, 3);
            let mut volume = null_mut();
            let found = activate(device, &VOLUME, CLSCTX_ALL, null(), &mut volume) >= 0;
            release(device);
            if !found {
                return None;
            }
            let out = f(volume);
            release(volume);
            out
        }
    }

    pub fn muted() -> Option<bool> {
        unsafe {
            with_volume(|v| {
                // IAudioEndpointVolume::GetMute
                let get: unsafe extern "system" fn(*mut c_void, *mut i32) -> HRESULT = method(v, 15);
                let mut on = 0;
                (get(v, &mut on) >= 0).then_some(on != 0)
            })
        }
    }

    pub fn set(on: bool) -> bool {
        unsafe {
            with_volume(|v| {
                // IAudioEndpointVolume::SetMute
                let set: unsafe extern "system" fn(*mut c_void, i32, *const GUID) -> HRESULT = method(v, 14);
                (set(v, on as i32, null()) >= 0).then_some(())
            })
        }
        .is_some()
    }
}

use com_calls::{com, muted, set};
