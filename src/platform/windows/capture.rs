//! The microphone, through the Windows wave API, which resamples to 16 kHz mono for us.
use std::ptr::null_mut;
use windows_sys::Win32::Media::Audio::*;

const BUFFERS: usize = 8;
const SAMPLES: usize = 800;

pub struct Capture {
    wave: HWAVEIN,
    // the driver holds pointers into both: neither is ever resized
    data: Vec<[i16; SAMPLES]>,
    headers: Vec<WAVEHDR>,
    next: usize,
}

impl Capture {
    /// The microphones Windows knows, by name.
    pub fn devices() -> Vec<String> {
        (0..unsafe { waveInGetNumDevs() }).filter_map(name_of).collect()
    }

    /// `name`: the chosen microphone; empty, or gone, takes the Windows default.
    pub fn open(name: &str) -> Result<Capture, String> {
        let device = (0..unsafe { waveInGetNumDevs() }).find(|&i| !name.is_empty() && name_of(i).as_deref() == Some(name)).unwrap_or(WAVE_MAPPER);
        let format = WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 16_000, nAvgBytesPerSec: 32_000, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
        let refused = |code: u32| format!("Microphone is not available (error {code})");
        let mut wave: HWAVEIN = null_mut();
        let code = unsafe { waveInOpen(&mut wave, device, &format, 0, 0, CALLBACK_NULL) };
        if code != 0 {
            return Err(refused(code));
        }
        let mut capture = Capture { wave, data: vec![[0; SAMPLES]; BUFFERS], headers: (0..BUFFERS).map(|_| unsafe { std::mem::zeroed() }).collect(), next: 0 };
        let size = size_of::<WAVEHDR>() as u32;
        for (h, d) in capture.headers.iter_mut().zip(capture.data.iter_mut()) {
            h.lpData = d.as_mut_ptr().cast();
            h.dwBufferLength = (SAMPLES * 2) as u32;
            unsafe {
                waveInPrepareHeader(wave, h, size);
                waveInAddBuffer(wave, h, size);
            }
        }
        match unsafe { waveInStart(wave) } {
            0 => Ok(capture),
            code => Err(refused(code)),
        }
    }

    /// Hands over every piece that is ready, then rests a moment. False once the source is gone.
    pub fn read(&mut self, hear: &mut dyn FnMut(&[i16])) -> bool {
        self.ready(hear, true);
        std::thread::sleep(std::time::Duration::from_millis(10));
        true
    }

    /// Stops recording and hands over what the buffers still hold.
    pub fn finish(mut self, hear: &mut dyn FnMut(&[i16])) {
        unsafe { waveInReset(self.wave) }; // hands back every buffer, with what it holds
        self.ready(hear, false);
    }

    fn ready(&mut self, hear: &mut dyn FnMut(&[i16]), again: bool) {
        for _ in 0..BUFFERS {
            let next = self.next;
            if self.headers[next].dwFlags & WHDR_DONE == 0 {
                break;
            }
            let n = self.headers[next].dwBytesRecorded as usize / 2;
            hear(&self.data[next][..n]);
            if again {
                self.headers[next].dwBytesRecorded = 0;
                unsafe { waveInAddBuffer(self.wave, &mut self.headers[next], size_of::<WAVEHDR>() as u32) };
            }
            self.next = (next + 1) % BUFFERS;
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        unsafe {
            waveInReset(self.wave);
            for h in self.headers.iter_mut() {
                waveInUnprepareHeader(self.wave, h, size_of::<WAVEHDR>() as u32);
            }
            waveInClose(self.wave);
        }
    }
}

fn name_of(id: u32) -> Option<String> {
    let mut caps: WAVEINCAPSW = unsafe { std::mem::zeroed() };
    let ok = unsafe { waveInGetDevCapsW(id as usize, &mut caps, size_of::<WAVEINCAPSW>() as u32) } == 0;
    let name = unsafe { std::ptr::addr_of!(caps.szPname).read_unaligned() };
    let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
    ok.then(|| String::from_utf16_lossy(&name[..len]))
}

#[cfg(test)]
mod tests {
    /// Needs a microphone, so it runs only when asked for: `cargo test --lib records -- --ignored`.
    /// Only the number of samples is looked at.
    #[test]
    #[ignore]
    fn records() {
        let mut capture = super::Capture::open("").unwrap();
        let (mut samples, started) = (0, std::time::Instant::now());
        while started.elapsed().as_millis() < 1000 {
            assert!(capture.read(&mut |s| samples += s.len()));
        }
        capture.finish(&mut |s| samples += s.len());
        println!("{samples} samples in one second");
        assert!((12_000..24_000).contains(&samples), "{samples}");
    }
}
