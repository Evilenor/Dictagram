//! Developer probe: can the English model recover English words said inside Persian speech?
//! Writes each Persian word's time, then what the English models hear in just that slice.
use dictagram::{models_dir, wav};
use tinyasr::{DEFAULT_BEAM, Models, Transcription, Word};

fn run(m: &Models, lang: &str, audio: &[f32]) -> Vec<Word> {
    let mut t = Transcription::new(m, lang, DEFAULT_BEAM).unwrap();
    t.push(audio);
    t.push(&[0.0; 6400]);
    t.finish();
    t.flatten().collect()
}

fn main() {
    let load = |p: &str| {
        let mut m = Models::load_file(models_dir().join(format!("{p}.tzf")), models_dir().join("silero_vad.onnx")).unwrap();
        m.set_threads(6);
        m
    };
    let (fa, en, enfa) = (load("fa"), load("en-ru-uk"), load("en-fa"));
    for path in std::env::args().skip(1) {
        let audio = wav::load(std::path::Path::new(&path)).unwrap();
        let words = run(&fa, "fa", &audio);
        println!("== {} : {}", std::path::Path::new(&path).file_name().unwrap().to_string_lossy(), dictagram::asr::join(&words));
        let at = |s: f32| ((s.max(0.0) * 16_000.0) as usize).min(audio.len());
        for (i, w) in words.iter().enumerate() {
            let next = words.get(i + 1).map_or(audio.len() as f32 / 16_000.0, |n| n.start);
            let (a, b) = (at(w.start - 0.12), at(next + 0.04));
            let one = dictagram::asr::join(&run(&en, "en", &audio[a..b]));
            let two = dictagram::asr::join(&run(&enfa, "en", &audio[a..b]));
            println!("  {:5.2}-{:5.2} {} | ru-uk: {} | en-fa: {}", w.start, next, w.text, one, two);
        }
    }
}
