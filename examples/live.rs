//! Developer probe: what the panel would show while these files are spoken into the microphone.
use dictagram::asr::{Dictation, Engine, RATE, join};
use dictagram::{models_dir, wav};

fn main() {
    let mut e = Engine::open(models_dir()).unwrap();
    e.mixed = true;
    e.only = ["fa", "en", "tr", "az"].map(String::from).to_vec();
    for path in std::env::args().skip(1) {
        let audio = wav::load(std::path::Path::new(&path)).unwrap();
        println!("== {path}  {:.1}s", audio.len() as f32 / RATE as f32);
        let mut d = Dictation::start(&mut e, None, "fa").unwrap();
        let (mut shown, mut at) = (String::new(), 0);
        for chunk in audio.chunks(RATE / 10) {
            d.push(&mut e, chunk).unwrap();
            at += chunk.len();
            let now = d.words().iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ");
            if now != shown && at % (RATE / 2) < RATE / 10 {
                println!("{:5.1}s [{}] {now}", at as f32 / RATE as f32, d.lang);
                shown = now;
            }
        }
        let (lang, words) = d.finish(&mut e).unwrap();
        println!("final [{lang}] {}", join(&words));
    }
}
