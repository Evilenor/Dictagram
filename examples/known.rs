//! Developer check: the engine's accurate pass with the language detected, then told in advance.
use dictagram::asr::{Engine, join};
use dictagram::{models_dir, transcribe_file};

fn main() {
    let mut e = Engine::open(models_dir()).unwrap();
    let dir = std::fs::read_dir("testdata/fleurs").unwrap().flatten().map(|f| f.path());
    for p in dir.filter(|p| p.extension().is_some_and(|x| x == "wav")) {
        let n = p.file_name().unwrap().to_string_lossy().into_owned();
        for (tag, lang) in [("auto", None), ("told", Some(&n[..2]))] {
            let (_, w) = transcribe_file(&mut e, &p, lang, &mut |_, _| true).unwrap();
            println!("{n}|{tag}|{}", join(&w));
        }
    }
}
