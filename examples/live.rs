//! Developer probe: plays recordings through the live dictation path as the microphone would, and measures it.
//! `live en_00+fa_01 ...` joins clips from testdata/fleurs with a pause (GAP seconds, default 0.3).
use std::collections::HashMap;
use std::time::Instant;

use dictagram::asr::{Dictation, Engine, RATE, join};
use dictagram::{models_dir, wav};

fn norm(s: &str) -> Vec<String> {
    let clean = |w: &str| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>().replace('ي', "ی").replace('ك', "ک");
    s.split_whitespace().map(clean).filter(|w| !w.is_empty()).collect()
}

/// Word edit distance.
fn errors(a: &[String], b: &[String]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (diag + (x != y) as usize).min(row[j] + 1).min(row[j + 1] + 1);
            diag = std::mem::replace(&mut row[j + 1], next);
        }
    }
    row[b.len()]
}

fn main() {
    let dir = std::path::Path::new("testdata/fleurs");
    let mut refs = HashMap::new();
    for file in ["refs.tsv", "refs_en.tsv"] {
        for line in std::fs::read_to_string(dir.join(file)).unwrap().lines() {
            let p: Vec<&str> = line.trim_start_matches('\u{feff}').split('\t').collect();
            refs.insert(p[0].to_string(), p[2].to_string());
        }
    }
    let gap: f32 = std::env::var("GAP").ok().and_then(|v| v.parse().ok()).unwrap_or(0.3);
    let verbose = std::env::var("VERBOSE").is_ok();
    let t = Instant::now();
    let mut e = Engine::open(models_dir()).unwrap();
    e.mixed = true;
    e.only = ["fa", "en", "tr", "az"].map(String::from).to_vec();
    println!("open {}ms gap {gap}", t.elapsed().as_millis());
    let (mut wrong, mut total, mut last) = (0, 0, String::from("fa"));
    for arg in std::env::args().skip(1) {
        let (mut audio, mut said) = (Vec::new(), String::new());
        for name in arg.split('+') {
            if !audio.is_empty() {
                audio.resize(audio.len() + (gap * RATE as f32) as usize, 0.0);
            }
            audio.extend(wav::load(&dir.join(format!("{name}.wav"))).unwrap());
            said += refs.get(&format!("{name}.wav")).map_or("", String::as_str);
            said.push(' ');
        }
        let t = Instant::now();
        let mut d = Dictation::start(&mut e, std::env::var("FORCE").ok().as_deref(), &last).unwrap();
        let start = t.elapsed().as_millis();
        let (mut busy, mut worst, mut at) = (0.0f32, 0.0f32, 0);
        let (mut first, mut stall, mut since, mut rewritten, mut drop_) = (0.0f32, 0.0f32, 0.0f32, 0, 0);
        let mut shown: Vec<String> = Vec::new();
        for chunk in audio.chunks(RATE / 10) {
            let t = Instant::now();
            d.push(&mut e, chunk).unwrap();
            let took = t.elapsed().as_secs_f32();
            (busy, worst, at) = (busy + took, worst.max(took), at + chunk.len());
            if verbose && took > 0.3 {
                println!("  slow {:.0}ms at {:.1}s [{}]", took * 1000.0, at as f32 / RATE as f32, d.lang);
            }
            let clock = at as f32 / RATE as f32;
            let now: Vec<String> = d.words().into_iter().map(|w| w.0).collect();
            if now != shown {
                if first == 0.0 {
                    first = clock;
                }
                stall = stall.max(clock - since);
                since = clock;
                let same = shown.iter().zip(&now).take_while(|(a, b)| a == b).count();
                rewritten += shown.len() - same;
                drop_ = drop_.max(shown.len().saturating_sub(now.len()));
                if verbose {
                    println!("  {clock:5.1}s [{}] {}", d.lang, now.join(" "));
                }
                shown = now;
            }
        }
        let t = Instant::now();
        let (lang, words) = d.finish(&mut e).unwrap();
        let finish = t.elapsed().as_millis();
        let secs = audio.len() as f32 / RATE as f32;
        let text = join(&words);
        let (a, b) = (norm(&said), norm(&text));
        let bad = errors(&a, &b);
        (wrong, total, last) = (wrong + bad, total + a.len(), lang.clone());
        println!("{arg} {secs:.1}s start {start}ms rtf {:.2} worst {:.0}ms first {first:.1}s stall {stall:.1}s rewritten {rewritten} drop {drop_} finish {finish}ms [{lang}] screen {} final {} ref {} err {bad}",
            busy / secs, worst * 1000.0, shown.len(), b.len(), a.len());
        println!("  > {text}");
    }
    println!("TOTAL err {wrong}/{total} = {:.1}%", wrong as f32 * 100.0 / total.max(1) as f32);
}
