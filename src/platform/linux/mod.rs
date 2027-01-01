//! Linux: HTTPS, checksums, free space and word boundaries, all in Rust, so the program is one
//! static binary that runs on any distribution.
use std::path::Path;
use std::time::Duration;

use sha1::Digest;

use super::Response;

fn agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        let _ = rustls_graviola::default_provider().install_default();
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            // a stalled line is given up on; what arrived is kept and the rest asked for again
            .timeout_recv_body(Some(Duration::from_secs(90)))
            .build()
            .into()
    })
}

/// HTTPS GET of `path` on `host`, asking for what comes after the first `from` bytes. The proxy
/// is taken from HTTPS_PROXY or ALL_PROXY.
pub fn get(host: &str, path: &str, from: u64) -> Result<Response, String> {
    let mut ask = agent().get(format!("https://{host}{path}")).header("User-Agent", "Dictagram");
    if from > 0 {
        ask = ask.header("Range", format!("bytes={from}-"));
    }
    let answer = ask.call().map_err(|e| format!("network error: {e}"))?;
    Ok(Response { status: u32::from(answer.status().as_u16()), body: Box::new(answer.into_body().into_reader()) })
}

pub fn sha1(data: &[u8]) -> [u8; 20] {
    sha1::Sha1::digest(data).into()
}

/// Free bytes on the drive that holds the folder `there`.
pub fn free_bytes(there: &Path) -> Option<u64> {
    let space = rustix::fs::statvfs(there).ok()?;
    Some(space.f_bavail.saturating_mul(space.f_frsize))
}

/// Where words end, as byte offsets without the 0, by the ICU dictionaries built into the
/// program (Windows uses the ones it ships).
pub fn word_ends(text: &str) -> Vec<usize> {
    // dictionaries for Thai, Lao, Khmer and Burmese too, as Windows' ICU does
    let words = icu_segmenter::WordSegmenter::new_dictionary(Default::default());
    words.segment_str(text).filter(|&at| at > 0).collect()
}

/// A vowel or tone sign of Thai, Lao, Khmer or Burmese: no word starts with one.
fn follows(c: char) -> bool {
    matches!(c,
        '\u{0E30}'..='\u{0E3A}' | '\u{0E45}' | '\u{0E47}'..='\u{0E4E}' | '\u{0EB0}'..='\u{0EBC}' | '\u{0EC8}'..='\u{0ECE}'
        | '\u{102B}'..='\u{103E}' | '\u{1056}'..='\u{1059}' | '\u{17B4}'..='\u{17D3}' | '\u{17DD}')
}

/// Where the last word of `text` starts. The built-in dictionaries take the longest word from the
/// left, which cuts Thai, Lao, Khmer and Burmese wrongly where Windows' ICU looks ahead; there
/// the longest word that ends the text is taken instead.
pub fn last_word(text: &str) -> Option<usize> {
    let ends = word_ends(text);
    // the end before the last one, or the start when there is a single word
    let from_left = (!ends.is_empty()).then(|| ends.len().checked_sub(2).map_or(0, |i| ends[i]))?;
    if !matches!(text.chars().next_back()?, '\u{0E00}'..='\u{0EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}') {
        return Some(from_left);
    }
    // the starts of the last 24 letters, the longest ending first
    let mut starts: Vec<usize> = text.char_indices().rev().take(24).map(|(at, _)| at).collect();
    starts.reverse();
    let found = starts.into_iter().find(|&at| !text[at..].starts_with(follows) && word_ends(&text[at..]).len() == 1);
    Some(found.unwrap_or(from_left))
}

mod desktop;
pub use self::desktop::*;
mod capture;
pub use self::capture::Capture;
pub mod x11;
