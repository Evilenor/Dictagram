//! Developer bench: how the live path keeps up with speech, and what it writes.
//! cargo run --release --example bench -- <audio folder> [only langs, e.g. fa,en]
//! BENCH_QUICK=1 reads as a slow processor does, BENCH_NOSTREAM=1 leaves out the word-by-word pass, BENCH_PARTS=1 times
//! each model on its own.
use std::collections::BTreeMap;
use std::time::Instant;

use dictagram::asr::{Dictation, Engine, RATE, join};
use dictagram::{models_dir, transcribe_file, wav};

/// Words without case, punctuation or the Arabic/Persian letter variants.
fn words(s: &str) -> Vec<String> {
    s.replace('ي', "ی").replace('ك', "ک").replace('\u{200c}', " ").to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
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

fn time(what: &str, f: impl FnOnce() -> String) {
    let t = Instant::now();
    let note = f();
    println!("{what}: {:.0} ms {note}", t.elapsed().as_secs_f64() * 1000.0);
}

/// Where the time goes on one recording: each model on its own.
fn parts(file: &std::path::Path) {
    use tinyasr::{DEFAULT_BEAM, Event, Models, Options, Session, Transcription, lid};
    let dir = models_dir();
    let vad = dir.join("silero_vad.onnx");
    let audio = wav::load(file).unwrap();
    println!("audio {:.1} s", audio.len() as f32 / RATE as f32);
    let mut ear = lid::Model::from_bytes(&std::fs::read(dir.join("tinylid.bin")).unwrap()).unwrap();
    ear.set_vad(&std::fs::read(&vad).unwrap()).unwrap();
    ear.set_threads(4);
    time("vad over all", || format!("{}", ear.speech(&audio).map_or(0, |s| s.len() / 16)));
    for secs in [1, 3, 8] {
        let part = &audio[..audio.len().min(RATE * secs)];
        time(&format!("ear on {secs} s"), || format!("{:?}", ear.detect(part, &["fa", "en"])));
    }
    let t = Instant::now();
    let mut m = Models::load_file(dir.join("fa.tzf"), &vad).unwrap();
    m.set_threads(4);
    println!("load fa: {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
    for beam in [1, DEFAULT_BEAM] {
        time(&format!("whole, beam {beam}"), || {
            let mut t = Transcription::new(&m, "fa", beam).unwrap();
            t.push(&audio);
            t.push(&[0.0; RATE * 2 / 5]);
            t.finish();
            join(&t.by_ref().flatten().collect::<Vec<_>>())
        });
    }
    for beam in [1, DEFAULT_BEAM] {
        time(&format!("live, beam {beam}"), || {
            let t0 = Instant::now();
            let opt = Options { clock: Some(Box::new(move || t0.elapsed().as_secs_f64())), low_cpu: true, beam, ..Options::default() };
            let mut s = Session::new(&m, "fa", opt).unwrap();
            let mut events = Vec::new();
            for chunk in audio.chunks(RATE / 2) {
                events.extend(s.push(chunk));
            }
            events.extend(s.finish());
            let mut words = Vec::new();
            for event in events {
                if let Event::Commit(w) = event {
                    words.extend(w);
                }
            }
            join(&words)
        });
    }
}

/// {"name": "text", ...} as Python writes it with ensure_ascii off.
fn parse(t: &str) -> BTreeMap<String, String> {
    let mut strings = Vec::new();
    let mut chars = t.chars();
    while let Some(c) = chars.next() {
        if c != '"' {
            continue;
        }
        let mut s = String::new();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => s.extend(chars.next()),
                c => s.push(c),
            }
        }
        strings.push(s);
    }
    strings.chunks_exact(2).map(|p| (p[0].clone(), p[1].clone())).collect()
}

fn by_kind(s: &[f64; 6]) -> String {
    format!("vad {:.2} ear {:.2} stream {:.2} reread {:.2} turn {:.2} accurate {:.2}", s[0], s[1], s[2], s[3], s[4], s[5])
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("audio folder"));
    let only: Vec<String> = args.next().map(|s| s.split(',').map(String::from).collect()).unwrap_or_default();
    let mut refs = std::fs::read_to_string(dir.join("refs.json")).ok().map(|t| parse(&t)).unwrap_or_default();
    // tools/fetch_samples.py writes "file<tab>language<tab>text"
    for line in std::fs::read_to_string(dir.join("refs.tsv")).unwrap_or_default().lines() {
        let mut cell = line.split('\t');
        if let (Some(name), Some(text)) = (cell.next(), cell.nth(1)) {
            refs.insert(name.to_string(), text.to_string());
        }
    }
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "wav" || x == "mp3")).collect();
    names.sort();
    if std::env::var_os("BENCH_PARTS").is_some() {
        let persian = names.iter().find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("fa")));
        return parts(persian.unwrap_or(&names[0]));
    }
    let mut e = Engine::open(models_dir()).unwrap();
    e.only = only;
    e.quick = std::env::var_os("BENCH_QUICK").is_some();
    e.stream = std::env::var_os("BENCH_NOSTREAM").is_none();
    let mut spent_all = [0.0f64; 6];
    let (mut spoken, mut worked, mut waited) = (0.0f64, 0.0f64, 0.0f64);
    if let Some(n) = std::env::var("BENCH_THREADS").ok().and_then(|n| n.parse().ok()) {
        e.set_threads(n);
    }
    let (mut wrong, mut total) = (BTreeMap::<String, usize>::new(), BTreeMap::<String, usize>::new());
    for p in names {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        let audio = wav::load(&p).unwrap();
        let secs = audio.len() as f64 / RATE as f64;
        let t = Instant::now();
        let mut d = Dictation::start(&mut e, None, "fa").unwrap();
        let start_ms = t.elapsed().as_secs_f64() * 1000.0;
        // a virtual clock: 50 ms blocks arrive in real time, the worker takes what has piled up
        let blocks: Vec<&[f32]> = audio.chunks(RATE / 20).collect();
        let (mut i, mut clock, mut worst, mut busy, mut langs) = (0, 0.0f64, 0.0f64, 0.0f64, Vec::<String>::new());
        while i < blocks.len() {
            clock = clock.max((i + 1) as f64 * 0.05);
            let mut chunk = blocks[i].to_vec();
            i += 1;
            while i < blocks.len() && (i + 1) as f64 * 0.05 <= clock && chunk.len() < RATE * 2 {
                chunk.extend_from_slice(blocks[i]);
                i += 1;
            }
            let newest = i as f64 * 0.05;
            let t = Instant::now();
            d.push(&mut e, &chunk).unwrap();
            let took = t.elapsed().as_secs_f64();
            (clock, busy) = (clock + took, busy + took);
            worst = worst.max(clock - newest);
            if took > 0.15 && std::env::var_os("SLOW").is_some() {
                println!("    at {newest:.2}s: {:.0} ms for {} ms of audio, {} -> {}", took * 1000.0, chunk.len() / 16, langs.last().map_or("-", |s| s), d.lang);
            }
            if langs.last() != Some(&d.lang) {
                langs.push(d.lang.clone());
            }
        }
        let t = Instant::now();
        let (lang, w) = d.finish(&mut e).unwrap();
        let finish_ms = t.elapsed().as_secs_f64() * 1000.0;
        let spent = e.take_spent();
        for (all, one) in spent_all.iter_mut().zip(spent) {
            *all += one;
        }
        let live = join(&w);
        (spoken, worked) = (spoken + secs, worked + busy + finish_ms / 1000.0);
        // how long after the last word the text is ready
        waited += (clock - blocks.len() as f64 * 0.05).max(0.0) + finish_ms / 1000.0;
        let (_, f) = transcribe_file(&mut e, &p, None, &mut |_, _| true).unwrap();
        e.take_spent(); // the file pass is not part of the live path
        let file = join(&f);
        let group = name.split(['-', '.']).next().unwrap_or("").trim_end_matches(char::is_numeric).to_string();
        let mut score = String::new();
        if let Some(r) = refs.get(&name) {
            let want = words(r);
            let (a, b) = (errors(&want, &words(&live)), errors(&want, &words(&file)));
            score = format!("err live {a}/{n} file {b}/{n}", n = want.len());
            for (kind, n) in [("live", a), ("file", b)] {
                *wrong.entry(format!("{group} {kind}")).or_default() += n;
                *total.entry(format!("{group} {kind}")).or_default() += want.len();
            }
        }
        println!("{name} {secs:.1}s start {start_ms:.0}ms busy {busy:.2}s worst-lag {worst:.2}s finish {finish_ms:.0}ms lang {}->{lang} {score}\n  live: {live}\n  file: {file}", langs.join(">"));
        println!("  spent: {}", by_kind(&spent));
    }
    for (k, v) in &wrong {
        println!("WER {k}: {:.1}% ({v}/{})", *v as f64 * 100.0 / total[k] as f64, total[k]);
    }
    println!("speed: {worked:.1} s of work for {spoken:.1} s of speech, {waited:.1} s waited in all");
    println!("spent in all: {}", by_kind(&spent_all));
    // Linux and Android: the most memory the run held
    if let Ok(status) = std::fs::read_to_string("/proc/self/status")
        && let Some(peak) = status.lines().find(|l| l.starts_with("VmHWM"))
    {
        println!("{peak}");
    }
}
