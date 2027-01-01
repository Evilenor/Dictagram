//! The microphone, through the sound server's own recorder: PipeWire and PulseAudio both carry
//! `parec`, so the program needs no sound library and stays one static file.
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

pub struct Capture {
    child: Child,
    sound: Receiver<Vec<i16>>,
}

impl Capture {
    /// The sources the sound server knows, without the ones that only repeat what is played.
    pub fn devices() -> Vec<String> {
        let Ok(out) = Command::new("pactl").args(["list", "short", "sources"]).output() else { return Vec::new() };
        let lines = String::from_utf8_lossy(&out.stdout);
        lines.lines().filter_map(|line| line.split('\t').nth(1)).filter(|name| !name.ends_with(".monitor")).map(str::to_string).collect()
    }

    /// 16 kHz mono from the source called `name`, or from the system's own when empty.
    pub fn open(name: &str) -> Result<Capture, String> {
        let mut command = Command::new("parec");
        command.args(["--raw", "--rate=16000", "--channels=1", "--format=s16le", "--latency-msec=50", "--client-name=Dictagram"]);
        if !name.is_empty() {
            command.arg(format!("--device={name}"));
        }
        let mut child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "The microphone needs \"parec\" (package pulseaudio-utils).".to_string())?;
        let mut out = child.stdout.take().ok_or("The microphone gave no sound")?;
        let (tx, sound) = channel();
        // a thread of its own, so that a microphone that stalls never blocks the caller
        std::thread::spawn(move || {
            let mut bytes = [0u8; 1600];
            while out.read_exact(&mut bytes).is_ok() {
                if tx.send(bytes.as_chunks::<2>().0.iter().map(|&b| i16::from_le_bytes(b)).collect()).is_err() {
                    break;
                }
            }
        });
        Ok(Capture { child, sound })
    }

    /// Hands over the next 50 ms, if it came in time. False once the recorder has gone.
    pub fn read(&mut self, hear: &mut dyn FnMut(&[i16])) -> bool {
        match self.sound.recv_timeout(Duration::from_millis(100)) {
            Ok(samples) => hear(&samples),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return false,
        }
        true
    }

    /// Stops recording and hands over what has already arrived.
    pub fn finish(self, hear: &mut dyn FnMut(&[i16])) {
        self.sound.try_iter().for_each(|samples| hear(&samples));
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
