//! Developer probe: one pack and one language code over a folder, accurate pass.
//! cargo run --release --example pack -- <folder> <pack:lang> [pack:lang ...]
//! PHRASES=a,b and SCORE=1.3 try context biasing.
use dictagram::{models_dir, wav};
use tinyasr::{DEFAULT_BEAM, Models, Transcription, Word};

fn words(s: &str) -> Vec<String> {
    s.replace('ي', "ی").replace('ك', "ک").replace('\u{200c}', " ").to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

fn errors(want: &[String], got: &[String]) -> usize {
    let mut row: Vec<usize> = (0..=got.len()).collect();
    for (i, w) in want.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, g) in got.iter().enumerate() {
            let now = row[j + 1];
            row[j + 1] = (prev + usize::from(w != g)).min(now + 1).min(row[j] + 1);
            prev = now;
        }
    }
    row[got.len()]
}

/// refs.json ({"name": "text"}) and every *.tsv (name, lang, text).
fn refs(folder: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(folder).unwrap().flatten() {
        let t = std::fs::read_to_string(e.path()).unwrap_or_default();
        match e.path().extension().and_then(|x| x.to_str()) {
            Some("tsv") => out.extend(t.lines().filter_map(|l| {
                let mut c = l.split('\t');
                Some((c.next()?.to_string(), c.nth(1)?.to_string()))
            })),
            Some("json") => out.extend(t.trim_matches(['{', '}']).split("\", \"").filter_map(|p| p.split_once("\": \"")).map(|(k, v)| (k.trim_matches('"').into(), v.trim_matches('"').into()))),
            _ => {}
        }
    }
    out
}

fn main() {
    let mut args = std::env::args().skip(1);
    let folder = std::path::PathBuf::from(args.next().expect("folder"));
    let refs = refs(&folder);
    let mut files: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "mp3" || x == "wav")).collect();
    files.sort();
    for spec in args {
        let (pack, lang) = spec.split_once(':').expect("pack:lang");
        let mut m = Models::load_file(models_dir().join(format!("{pack}.tzf")), models_dir().join("silero_vad.onnx")).unwrap();
        m.set_threads(6);
        let mut total = std::collections::BTreeMap::<String, (usize, usize)>::new();
        let started = std::time::Instant::now();
        println!("== {spec} {:?}", m.langs());
        for p in &files {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let mut t = Transcription::new(&m, lang, DEFAULT_BEAM).unwrap();
            let bias = std::env::var("PHRASES").unwrap_or_default();
            let bias: Vec<&str> = bias.split(',').filter(|w| !w.is_empty()).collect();
            let score = std::env::var("SCORE").ok().and_then(|s| s.parse().ok()).unwrap_or(tinyasr::DEFAULT_CONTEXT_SCORE);
            t.set_context_phrases(&bias, score);
            t.push(&wav::load(p).unwrap());
            t.push(&[0.0; 6400]);
            t.finish();
            let text = dictagram::asr::join(&t.flatten().collect::<Vec<Word>>());
            let want = refs.iter().find(|r| r.0 == name).map_or("", |r| r.1.as_str());
            let (e, n) = (errors(&words(want), &words(&text)), words(want).len());
            let group = total.entry(name.split(['_', '.']).next().unwrap_or("").trim_end_matches(char::is_numeric).into()).or_default();
            (group.0, group.1) = (group.0 + e, group.1 + n);
            let latin = text.chars().filter(|c| c.is_ascii_alphabetic()).count() as f32 / text.chars().filter(|c| c.is_alphabetic()).count().max(1) as f32;
            println!("{name} {e}/{n} latin {:.0}%: {text}", latin * 100.0);
        }
        for (g, (e, n)) in total {
            println!("   {g}: {e}/{n} = {:.1}%", e as f64 * 100.0 / n.max(1) as f64);
        }
        println!("   {:.2}s", started.elapsed().as_secs_f32());
    }
}
