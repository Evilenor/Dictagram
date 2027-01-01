//! What the library needs from the operating system. Shared code calls only these; a new system
//! is a new file here. See docs/linux/PLAN.md.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(not(windows))]
mod unix;
#[cfg(not(windows))]
pub use self::unix::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use self::linux::*;

/// The answer to a GET: its status and the body as it arrives.
#[cfg(any(windows, target_os = "linux"))]
pub struct Response {
    pub status: u32,
    pub body: Box<dyn std::io::Read>,
}

/// The wall clock where the computer is.
pub struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub millis: u16,
}
