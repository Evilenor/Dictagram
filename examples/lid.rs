//! Developer probe: what tinylid answers for each file, after 1, 2 and 5 seconds and for all of it.
use dictagram::{models_dir, wav};
use tinyasr::lid;

fn main() {
    let dir = models_dir();
    let mut l = lid::Model::from_bytes(&std::fs::read(dir.join("tinylid.bin")).unwrap()).unwrap();
    l.set_vad(&std::fs::read(dir.join("silero_vad.onnx")).unwrap()).unwrap();
    l.set_threads(6);
    for path in std::env::args().skip(1) {
        let audio = wav::load(std::path::Path::new(&path)).unwrap();
        let t = std::time::Instant::now();
        let at: Vec<String> = [1usize, 2, 5, 60]
            .iter()
            .map(|&s| match l.detect(&audio[..audio.len().min(16_000 * s)], &["fa", "en", "tr", "az"]) {
                Some((c, p)) => format!("{s}s {c} {p:.2}"),
                None => format!("{s}s -"),
            })
            .collect();
        println!("{} {} ({:.0} ms)", std::path::Path::new(&path).file_name().unwrap().to_string_lossy(), at.join(" | "), t.elapsed().as_secs_f64() * 250.0);
    }
}
