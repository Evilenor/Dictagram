//! Developer bench: how the live path keeps up with speech, and what it writes.
//! cargo run --release --example bench -- <audio folder> [only langs, e.g. fa,en]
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

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("audio folder"));
    let only: Vec<String> = args.next().map(|s| s.split(',').map(String::from).collect()).unwrap_or_default();
    let refs = std::fs::read_to_string(dir.join("refs.json")).ok().map(|t| parse(&t)).unwrap_or_default();
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "wav" || x == "mp3")).collect();
    names.sort();
    let mut e = Engine::open(models_dir()).unwrap();
    e.only = only;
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
        let live = join(&w);
        let (_, f) = transcribe_file(&mut e, &p, None, &mut |_, _| true).unwrap();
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
    }
    for (k, v) in &wrong {
        println!("WER {k}: {:.1}% ({v}/{})", *v as f64 * 100.0 / total[k] as f64, total[k]);
    }
    // Linux and Android: the most memory the run held
    if let Ok(status) = std::fs::read_to_string("/proc/self/status")
        && let Some(peak) = status.lines().find(|l| l.starts_with("VmHWM"))
    {
        println!("{peak}");
    }
}
