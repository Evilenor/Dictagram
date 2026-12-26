//! Timed words to subtitle cues (SRT) and synced lyrics (LRC).
use tinyasr::Word;

pub struct Cue {
    pub start: f32,
    pub end: f32,
    pub words: Vec<Word>,
}

/// A new cue after a pause, a sentence end, 42 characters or 6 seconds.
pub fn cues(words: &[Word]) -> Vec<Cue> {
    let mut out: Vec<Cue> = Vec::new();
    for w in words {
        let fits = out.last().is_some_and(|c| {
            let last = c.words.last().unwrap();
            let len: usize = c.words.iter().map(|x| x.text.chars().count() + 1).sum();
            w.start - last.end < 0.8 && len + w.text.chars().count() <= 42 && w.start - c.start < 6.0 && !last.text.ends_with(['.', '?', '!', '؟', '。'])
        });
        match out.last_mut() {
            Some(c) if fits => c.words.push(w.clone()),
            _ => out.push(Cue { start: w.start, end: 0.0, words: vec![w.clone()] }),
        }
    }
    let starts: Vec<f32> = out.iter().map(|c| c.start).collect();
    for (i, c) in out.iter_mut().enumerate() {
        let end = c.words.last().map_or(c.start, |w| w.end) + 0.5;
        c.end = starts.get(i + 1).map_or(end, |&next| end.min(next));
    }
    out
}

fn text(c: &Cue) -> String {
    crate::asr::join(&c.words).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn stamp(t: f32) -> String {
    let ms = (t.max(0.0) * 1000.0) as u64;
    format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000)
}

pub fn srt(cues: &[Cue]) -> String {
    cues.iter().enumerate().map(|(i, c)| format!("{}\n{} --> {}\n{}\n\n", i + 1, stamp(c.start), stamp(c.end), text(c))).collect()
}

pub fn lrc(cues: &[Cue]) -> String {
    cues.iter()
        .map(|c| {
            let cs = (c.start.max(0.0) * 100.0) as u64;
            format!("[{:02}:{:02}.{:02}]{}\n", cs / 6000, cs / 100 % 60, cs % 100, text(c))
        })
        .collect()
}
