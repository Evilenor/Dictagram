//! Translation on this PC with dkaraush/tinytranslate: which files a language needs, the models
//! in memory, and subtitles carried into another language. Nothing here goes online.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tinytranslate::{SharedCore, TranslateOptions, Translator};

use crate::asr::language_name;
use crate::subs::{self, Cue};
pub use crate::translate_packs::PACKS;

pub type Pack = (&'static str, u32, &'static str);

/// The part every language shares.
pub const ENGINE: &str = "core.ttpack";

pub const QUALITIES: [&str; 3] = ["fast", "balanced", "best"];

/// How many readings the model weighs at once.
pub fn beam(quality: &str) -> usize {
    match quality {
        "fast" => 1,
        "best" => 4,
        _ => 2,
    }
}

/// The model's switches for how the translation addresses people ("" leaves it to the model).
pub fn tone(formality: &str) -> u16 {
    match formality {
        "informal" => 1 << 1,
        "formal" => 1 << 2,
        _ => 0,
    }
}

/// How to translate: the model's effort, how it addresses people, and the words it must leave
/// as they are.
#[derive(Clone)]
pub struct How {
    pub beam: usize,
    pub tone: u16,
    pub keep: Vec<String>,
}

impl Default for How {
    fn default() -> How {
        How { beam: 2, tone: 0, keep: Vec::new() }
    }
}

/// The names among the person's own words (words.txt): what has a capital is kept as written.
pub fn names(words: &str) -> Vec<String> {
    let lines = words.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    lines.map(|l| l.split_once('=').map_or(l, |(_, written)| written).trim()).filter(|w| w.chars().any(char::is_uppercase)).map(String::from).collect()
}

fn latin(c: char) -> bool {
    c.is_alphabetic() && (c as u32) < 0x250
}

/// The languages written in Latin letters.
const LATIN: &str = "af az bs ca cs cy da de en es et fi fr gl hr hu id is it jv ku lt lv ms mt nl no pl pt ro sk sl so sq sv tk tl tr uz vi";

/// The stretches of `text` that must come out as they went in: the person's own names, and in a
/// sentence of another script, Latin words with a capital ("Dictagram", "Claude Code").
fn spans(text: &str, from: &str, keep: &[String]) -> Vec<(usize, usize)> {
    let inner = |c: char| latin(c) || c.is_ascii_digit() || ".-_+#'@/:".contains(c);
    let foreign = !LATIN.split(' ').any(|c| c == from) && text.chars().any(|c| c.is_alphabetic() && !latin(c));
    let mut found: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        if !inner(c) {
            at += c.len_utf8();
            continue;
        }
        let run = &text[at..at + text[at..].find(|c| !inner(c)).unwrap_or(text.len() - at)];
        let word = run.trim_end_matches(['.', ':', '\'', '-', '/']);
        // addresses are the model's to carry: it knows them
        let name = foreign && word.chars().any(char::is_uppercase) && !word.contains('@') && !word.contains("://");
        if name {
            match found.last_mut() {
                Some(last) if &text[last.1..at] == " " => last.1 = at + word.len(),
                _ => found.push((at, at + word.len())),
            }
        }
        at += run.len();
    }
    for own in keep.iter().filter(|w| !w.is_empty()) {
        for (start, _) in text.match_indices(own.as_str()) {
            let end = start + own.len();
            let joined = |c: Option<char>| c.is_some_and(latin);
            if !joined(text[..start].chars().next_back()) && !joined(text[end..].chars().next()) {
                found.push((start, end));
            }
        }
    }
    found.sort_unstable();
    found.dedup_by(|next, kept| {
        let over = next.0 < kept.1;
        if over {
            kept.1 = kept.1.max(next.1);
        }
        over
    });
    found
}

/// `text` with those stretches marked as code, which the model never translates. None when there
/// is nothing to keep, or the text holds what would be read as markup.
fn marked<'a>(text: &'a str, from: &str, keep: &[String]) -> Option<(String, Vec<&'a str>)> {
    if text.contains(['<', '>', '&']) {
        return None;
    }
    let spans = spans(text, from, keep);
    if spans.is_empty() {
        return None;
    }
    let (mut out, mut at) = (String::new(), 0);
    for &(start, end) in &spans {
        out.push_str(&text[at..start]);
        out.push_str("<code>");
        out.push_str(&text[start..end]);
        out.push_str("</code>");
        at = end;
    }
    out.push_str(&text[at..]);
    Some((out, spans.into_iter().map(|(start, end)| &text[start..end]).collect()))
}

fn unmarked(text: &str) -> String {
    let text = text.replace("<code>", "").replace("</code>", "");
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

/// The language a text is in, as far as its letters tell. Latin letters without a telling one
/// are taken for English.
pub fn guess(text: &str) -> &'static str {
    const SCRIPTS: [(u32, u32, &str); 27] = [
        (0x0041, 0x024F, "en"), (0x0370, 0x03FF, "el"), (0x0400, 0x04FF, "ru"), (0x0530, 0x058F, "hy"), (0x0590, 0x05FF, "he"),
        (0x0600, 0x06FF, "ar"), (0x0900, 0x097F, "hi"), (0x0980, 0x09FF, "bn"), (0x0A00, 0x0A7F, "pa"), (0x0A80, 0x0AFF, "gu"),
        (0x0B00, 0x0B7F, "or"), (0x0B80, 0x0BFF, "ta"), (0x0C00, 0x0C7F, "te"), (0x0C80, 0x0CFF, "kn"), (0x0D00, 0x0D7F, "ml"),
        (0x0D80, 0x0DFF, "si"), (0x0E00, 0x0E7F, "th"), (0x0E80, 0x0EFF, "lo"), (0x1000, 0x109F, "my"), (0x10A0, 0x10FF, "ka"),
        (0x1200, 0x137F, "am"), (0x1780, 0x17FF, "km"), (0x3040, 0x30FF, "ja"), (0x3400, 0x9FFF, "zh"), (0xAC00, 0xD7AF, "ko"),
        (0x0259, 0x0259, "az"), (0x018F, 0x018F, "az"),
    ];
    let mut count = [0usize; SCRIPTS.len()];
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        if let Some(i) = SCRIPTS.iter().position(|s| (s.0..=s.1).contains(&(c as u32))) {
            count[i] += 1;
        }
    }
    let most = (0..SCRIPTS.len()).rev().max_by_key(|&i| count[i]).filter(|&i| count[i] > 0).map_or("en", |i| SCRIPTS[i].2);
    let has = |letters: &str| text.chars().any(|c| letters.contains(c));
    match most {
        // kana beside Chinese characters is Japanese
        "zh" if text.chars().any(|c| ('\u{3040}'..='\u{30FF}').contains(&c)) => "ja",
        "en" | "az" if has("əƏ") => "az",
        "en" if has("ğĞışŞİ") => "tr",
        "ar" if has("ٹڈڑںھہے") => "ur",
        "ar" if has("ښټډړڼ") => "ps",
        // Persian writes its own ye and kaf, and four letters Arabic has not
        "ar" if has("پچژگیک") => "fa",
        "ru" if has("іїєґІЇЄҐ") => "uk",
        "ru" if has("ўЎ") => "be",
        "ru" if has("ҷӣӯҶӢӮ") => "tg",
        "ru" if has("әғқңөұүһ") => "kk",
        other => other,
    }
}

/// Where the translation files live: beside the speech models.
pub fn dir() -> PathBuf {
    crate::models_dir().join("translate")
}

fn pack(name: &str) -> Option<Pack> {
    PACKS.iter().copied().find(|p| p.0 == name)
}

/// Every language that can be translated from and into, by code.
pub fn languages() -> impl Iterator<Item = &'static str> {
    PACKS.iter().filter_map(|p| p.0.strip_suffix("_out.ttpack"))
}

/// The code the files use for `code`, which may carry a region ("en-GB") or an old spelling.
pub fn known(code: &str) -> Option<&'static str> {
    let base = code.split(['-', '_']).next().unwrap_or(code).to_ascii_lowercase();
    let base = match base.as_str() {
        "iw" => "he",
        "in" => "id",
        "nb" | "nn" => "no",
        "fil" => "tl",
        other => other,
    };
    languages().find(|c| *c == base)
}

/// The files of one language: its words, what reads it and what writes it.
pub fn parts(code: &str) -> Vec<Pack> {
    ["", "_in", "_out"].iter().filter_map(|s| pack(&format!("{code}{s}.ttpack"))).collect()
}

fn here(dir: &Path, name: &str) -> bool {
    std::fs::metadata(dir.join(name)).is_ok_and(|m| m.len() > 0)
}

/// Ready to translate both from and into `code`.
pub fn has(dir: &Path, code: &str) -> bool {
    let parts = parts(code);
    parts.len() == 3 && here(dir, ENGINE) && parts.iter().all(|p| here(dir, p.0))
}

pub fn installed(dir: &Path) -> Vec<&'static str> {
    languages().filter(|c| has(dir, c)).collect()
}

/// What is still to fetch for a language, the shared part first.
pub fn lacking(dir: &Path, code: &str) -> Vec<Pack> {
    pack(ENGINE).into_iter().chain(parts(code)).filter(|p| !here(dir, p.0)).collect()
}

/// Deletes a language, and the shared part with the last one.
pub fn remove(dir: &Path, code: &str) -> Result<(), String> {
    let gone = |name: &str| match std::fs::remove_file(dir.join(name)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("could not delete {name}: {e}")),
        _ => Ok(()),
    };
    parts(code).iter().try_for_each(|p| gone(p.0))?;
    if installed(dir).is_empty() {
        gone(ENGINE)?;
    }
    Ok(())
}

/// The translator with its models. The shared part is loaded once; the two directions used
/// last stay ready, so dictating back and forth does not load anything again.
pub struct Engine {
    dir: PathBuf,
    threads: usize,
    core: Option<Arc<SharedCore>>,
    /// The one used last is at the end.
    ready: Vec<(&'static str, &'static str, Translator)>,
}

impl Engine {
    pub fn new(dir: PathBuf) -> Engine {
        let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(1, 4));
        Engine { dir, threads, core: None, ready: Vec::new() }
    }

    pub fn loaded(&self) -> bool {
        self.core.is_some()
    }

    pub fn unload(&mut self) {
        self.ready.clear();
        self.core = None;
    }

    fn load(&mut self, from: &'static str, to: &'static str) -> Result<&Translator, String> {
        if let Some(i) = self.ready.iter().position(|r| r.0 == from && r.1 == to) {
            let used = self.ready.remove(i);
            self.ready.push(used);
        } else {
            if let Some(code) = [from, to].into_iter().find(|c| !has(&self.dir, c)) {
                return Err(format!("The {} translation is not downloaded", language_name(code)));
            }
            let core = match &self.core {
                Some(core) => core.clone(),
                None => Arc::new(SharedCore::from_file(self.dir.join(ENGINE))?),
            };
            let file = |name: String| self.dir.join(name);
            let mut made = Translator::load_with_core(
                core.clone(),
                file(format!("{from}.ttpack")),
                file(format!("{from}_in.ttpack")),
                file(format!("{to}.ttpack")),
                file(format!("{to}_out.ttpack")),
            )?;
            made.set_threads(self.threads);
            if self.ready.len() >= 2 {
                self.ready.remove(0);
            }
            self.core = Some(core);
            self.ready.push((from, to, made));
        }
        self.ready.last().map(|r| &r.2).ok_or_else(|| "no translator".into())
    }

    /// Translates `text`, keeping its line breaks. `to` may carry a region, such as "en-GB".
    pub fn translate(&mut self, from: &str, to: &str, text: &str, how: &How) -> Result<String, String> {
        let (Some(source), Some(target)) = (known(from), known(to)) else {
            return Err(format!("There is no translation from {} into {}", language_name(from), language_name(to)));
        };
        if source == target || text.trim().is_empty() {
            return Ok(text.to_string());
        }
        let options = TranslateOptions { beam: how.beam.clamp(1, 4), ctrl_mask: how.tone | tinytranslate::ctrl_mask_for_locale(to), ..Default::default() };
        let out = catch_unwind(AssertUnwindSafe(|| {
            let model = self.load(source, target)?;
            if let Some((text, kept)) = marked(text, source, &how.keep) {
                let out = unmarked(&model.translate_with_options(&text, TranslateOptions { is_html: true, ..options }));
                // a name that got lost on the way is worse than one the model spelled itself
                if kept.iter().all(|k| out.contains(k)) {
                    return Ok(out);
                }
            }
            Ok::<_, String>(model.translate_with_options(text, options))
        }));
        let out = out.unwrap_or_else(|_| {
            self.unload();
            Err("The translator stopped unexpectedly".into())
        })?;
        let out = out.trim();
        if out.is_empty() { Err("Nothing came out of the translator".into()) } else { Ok(out.to_string()) }
    }
}

/// The timed lines of an .srt or .vtt file, without formatting tags.
pub fn read_subtitles(text: &str) -> Vec<Cue> {
    fn seconds(stamp: &str) -> Option<f32> {
        let stamp = stamp.split_whitespace().next()?.replace(',', ".");
        stamp.split(':').try_fold(0.0, |total, part| Some(total * 60.0 + part.parse::<f32>().ok()?))
    }
    fn bare(line: &str) -> String {
        let (mut out, mut tag) = (String::new(), false);
        for c in line.chars() {
            match c {
                '<' | '{' => tag = true,
                '>' | '}' if tag => tag = false,
                '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200E}' | '\u{200F}' => {}
                c if !tag => out.push(c),
                _ => {}
            }
        }
        out.trim().to_string()
    }
    let text = text.trim_start_matches('\u{feff}').replace('\r', "");
    let mut cues = Vec::new();
    for block in text.split("\n\n") {
        let mut lines = block.lines().skip_while(|l| !l.contains("-->"));
        let Some((from, to)) = lines.next().and_then(|l| l.split_once("-->")) else { continue };
        let (Some(start), Some(end)) = (seconds(from), seconds(to)) else { continue };
        let lines: Vec<String> = lines.map(bare).filter(|l| !l.is_empty()).collect();
        if !lines.is_empty() {
            cues.push(Cue { start, end, lines });
        }
    }
    cues
}

/// Translates subtitles without moving them: the lines of one sentence go to the model together
/// and the answer is shared out over the same times. `both` keeps the original under it.
/// `step` hears how many lines are done, and stops the work by answering false.
pub fn cues(
    source: &[Cue],
    both: bool,
    translate: &mut dyn FnMut(&str) -> Result<String, String>,
    step: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<Vec<Cue>, String> {
    let said = |c: &Cue| c.lines.join(" ");
    let mut out = Vec::with_capacity(source.len());
    let mut from = 0;
    for i in 1..=source.len() {
        let long = || source[from..i].iter().map(|c| c.lines.iter().map(|l| l.chars().count()).sum::<usize>()).sum::<usize>() > 220;
        if i < source.len() && !subs::ends(&said(&source[i - 1])) && source[i].start - source[i - 1].end < 0.8 && i - from < 4 && !long() {
            continue;
        }
        if !step(from, source.len()) {
            return Err("stopped".into());
        }
        let group = &source[from..i];
        from = i;
        let sentence = group.iter().map(said).collect::<Vec<_>>().join(" ");
        let translated = translate(&sentence)?.replace('\n', " ");
        let weights: Vec<usize> = group.iter().map(|c| said(c).chars().count().max(1)).collect();
        match shared_out(&translated, &weights) {
            Some(pieces) => out.extend(group.iter().zip(pieces).map(|(c, piece)| {
                let mut lines = wrapped(&piece);
                if both {
                    lines.extend(c.lines.iter().cloned());
                }
                Cue { start: c.start, end: c.end, lines }
            })),
            // too short to share out: one line over the whole sentence
            None => {
                let mut lines = wrapped(&translated);
                if both {
                    lines.extend(wrapped(&sentence));
                }
                out.push(Cue { start: group[0].start, end: group[group.len() - 1].end, lines });
            }
        }
    }
    step(source.len(), source.len());
    Ok(out)
}

/// Cuts `text` into as many pieces as there are weights, each about its share, between words
/// (between characters where the writing has no spaces). None when there is too little to share.
fn shared_out(text: &str, weights: &[usize]) -> Option<Vec<String>> {
    if weights.len() == 1 {
        return Some(vec![text.to_string()]);
    }
    let spaced = !text.chars().any(subs::spaceless);
    let units: Vec<String> = if spaced {
        text.split_whitespace().map(String::from).collect()
    } else {
        // punctuation stays with the character before it
        let mut units: Vec<String> = Vec::new();
        for c in text.chars() {
            match units.last_mut() {
                // a name or a number written in Latin letters stays in one piece
                Some(last) if !c.is_alphanumeric() || c.is_ascii_alphanumeric() && last.ends_with(|l: char| l.is_ascii_alphanumeric()) => last.push(c),
                _ => units.push(c.to_string()),
            }
        }
        units
    };
    if units.len() < weights.len() {
        return None;
    }
    let total: usize = units.iter().map(|u| u.chars().count()).sum();
    let all: usize = weights.iter().sum();
    let (mut out, mut at, mut taken, mut weight) = (Vec::new(), 0, 0, 0);
    for (n, w) in weights.iter().enumerate() {
        weight += w;
        let aim = total * weight / all;
        // at least one unit here, and one left for every piece still to come
        let last = units.len() - (weights.len() - n - 1);
        let start = at;
        while at < last && (at == start || taken + units[at].chars().count() / 2 < aim || n + 1 == weights.len()) {
            taken += units[at].chars().count();
            at += 1;
        }
        out.push(units[start..at].join(if spaced { " " } else { "" }));
    }
    Some(out)
}

/// One line as it is, or two of about the same length when it is too long to read in one.
fn wrapped(line: &str) -> Vec<String> {
    if subs::width(line) <= 44 {
        return vec![line.to_string()];
    }
    let middle = line.len() / 2;
    let cut = line.match_indices(' ').map(|m| m.0).min_by_key(|&i| i.abs_diff(middle));
    match cut {
        Some(i) => vec![line[..i].to_string(), line[i + 1..].to_string()],
        None => vec![line.to_string()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(start: f32, end: f32, text: &str) -> Cue {
        Cue { start, end, lines: vec![text.into()] }
    }

    #[test]
    fn every_language_has_its_three_files() {
        let all: Vec<_> = languages().collect();
        assert_eq!(all.len(), 82);
        assert!(all.iter().all(|c| parts(c).len() == 3));
        assert!(pack(ENGINE).is_some());
        assert_eq!((known("en-GB"), known("iw"), known("nb"), known("xx")), (Some("en"), Some("he"), Some("no"), None));
        // every language that can be dictated can be translated
        for code in ["fa", "az", "tr", "en", "ar", "yue", "zh", "ku", "tt", "ba"] {
            assert_eq!(known(code), Some(code));
        }
    }

    #[test]
    fn what_is_lacking_shrinks_as_files_arrive() {
        let dir = std::env::temp_dir().join(format!("dictagram-translate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(lacking(&dir, "fa").len(), 4);
        for p in lacking(&dir, "fa") {
            std::fs::write(dir.join(p.0), b"x").unwrap();
        }
        assert!(has(&dir, "fa") && lacking(&dir, "fa").is_empty());
        assert_eq!(installed(&dir), ["fa"]);
        assert_eq!(lacking(&dir, "en").len(), 3, "the shared part is already here");
        remove(&dir, "fa").unwrap();
        assert!(installed(&dir).is_empty() && !dir.join(ENGINE).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn subtitle_files_are_read() {
        let srt = "\u{feff}1\r\n00:00:01,500 --> 00:00:02,000\r\n<i>Hello</i>\r\nthere\r\n\r\n2\r\n00:01:00,000 --> 00:01:01,000\r\n\u{202B}سلام\u{202C}\r\n";
        let cues = read_subtitles(srt);
        assert_eq!(cues.len(), 2);
        assert_eq!((cues[0].start, cues[0].lines.join("|")), (1.5, "Hello|there".into()));
        assert_eq!((cues[1].start, cues[1].lines.concat()), (60.0, "سلام".into()));
        assert_eq!(read_subtitles("WEBVTT\n\n00:02.000 --> 00:03.500 align:start\nhi\n")[0].end, 3.5);
    }

    #[test]
    fn a_sentence_is_translated_whole_and_shared_over_its_times() {
        let source = [cue(0.0, 1.0, "one two three four"), cue(1.0, 2.0, "five six seven eight."), cue(5.0, 6.0, "next.")];
        let mut asked = Vec::new();
        let out = cues(&source, false, &mut |t| { asked.push(t.to_string()); Ok(if t == "next." { "بعدی".into() } else { "یک دو سه چهار پنج شش هفت هشت".into() }) }, &mut |_, _| true).unwrap();
        assert_eq!(asked, ["one two three four five six seven eight.", "next."]);
        assert_eq!(out.len(), 3);
        assert_eq!((out[0].start, out[1].end), (0.0, 2.0));
        assert_eq!(format!("{} {}", out[0].lines.concat(), out[1].lines.concat()), "یک دو سه چهار پنج شش هفت هشت");
        let both = cues(&source[2..], true, &mut |_| Ok("بعدی".into()), &mut |_, _| true).unwrap();
        assert_eq!(both[0].lines, ["بعدی", "next."]);
        assert_eq!(cues(&source, false, &mut |t| Ok(t.into()), &mut |done, _| done == 0).unwrap_err(), "stopped");
    }

    #[test]
    fn sharing_out_never_loses_or_repeats_a_word() {
        for (text, weights) in [("a b c", vec![5, 5, 5]), ("alpha beta gamma delta", vec![1, 30]), ("今天天气很好。", vec![3, 3])] {
            let pieces = shared_out(text, &weights).unwrap();
            assert!(pieces.iter().all(|p| !p.is_empty()), "{text}");
            let joined = pieces.join(if text.contains(' ') { " " } else { "" });
            assert_eq!(joined, text);
        }
        assert!(shared_out("one", &[1, 1]).is_none());
        assert_eq!(wrapped("short").len(), 1);
        assert_eq!(wrapped("a line that is far too long to be read in one go by anyone at all").len(), 2);
    }

    #[test]
    fn the_letters_tell_the_language() {
        for (text, code) in [("سلام، چطوری؟", "fa"), ("مرحبا كيف حالك", "ar"), ("یہ اچھا ہے", "ur"), ("Hello there", "en"), ("Yarın görüşürüz", "tr"), ("Sabah görüşərik", "az"), ("Привет", "ru"), ("Привіт", "uk"), ("今天天气很好", "zh"), ("今日はいい天気", "ja"), ("안녕", "ko"), ("שלום", "he"), ("123", "en")] {
            assert_eq!(guess(text), code, "{text}");
        }
    }

    #[test]
    fn names_are_marked_and_ordinary_words_are_not() {
        let mine = names("# a comment\nElvin\ngit hub = GitHub\nپرزنتیشن = presentation\nکلمه\n");
        assert_eq!(mine, ["Elvin", "GitHub"]);
        let of = |t: &'static str, from: &str, keep: &[String]| marked(t, from, keep).map(|m| m.1);
        assert_eq!(of("من روی Dictagram و Claude Code کار کردم.", "fa", &[]), Some(vec!["Dictagram", "Claude Code"]));
        assert_eq!(of("با GPT-4 و C++ و Node.js.", "fa", &[]), Some(vec!["GPT-4", "C++", "Node.js"]));
        assert_eq!(of("пишу в GitHub", "ru", &[]), Some(vec!["GitHub"]));
        // lowercase words, addresses and sentences in Latin letters are the model's
        assert_eq!(of("یه pull request به test@Example.com بفرست", "fa", &[]), None);
        assert_eq!(of("Ask Maria in London.", "en", &[]), None);
        assert_eq!(of("Ask Maria in London.", "fa", &[]), None);
        assert_eq!(of("Sag سلام zu Maria", "de", &[]), None);
        assert_eq!(of("a < b و Dictagram", "fa", &[]), None);
        // the person's own names stay in any language, and only as whole words
        assert_eq!(of("Ask Elvin, not Elvina.", "en", &mine), Some(vec!["Elvin"]));
        assert_eq!(marked("سلام Dictagram‌ها", "fa", &[]).unwrap().0, "سلام <code>Dictagram</code>‌ها");
        assert_eq!(unmarked("ask <code>Elvin</code> &amp; me"), "ask Elvin & me");
    }

    /// Needs real packs: `DICTAGRAM_TT=<folder with fa and en> cargo test --release -- --ignored translates_for_real`
    #[test]
    #[ignore]
    fn translates_for_real() {
        let mut e = Engine::new(PathBuf::from(std::env::var_os("DICTAGRAM_TT").unwrap()));
        let run = |e: &mut Engine, from: &str, to: &str, text: &str| {
            let t = std::time::Instant::now();
            let out = e.translate(from, to, text, &How::default()).unwrap();
            println!("{from}>{to} {} ms: {text:?} => {out:?}", t.elapsed().as_millis());
            out
        };
        assert!(run(&mut e, "fa", "en", "سلام، حالت چطوره؟").to_lowercase().contains("how"));
        assert!(run(&mut e, "en", "fa", "Good morning.\nSee you at 5 tomorrow.").contains('\n'));
        assert!(run(&mut e, "fa", "en", "من امروز روی Dictagram کار کردم و یه pull request فرستادم به GitHub.").contains("Dictagram"));
        let lines = run(&mut e, "fa", "en", "Dictagram خیلی سریع کار می‌کنه.\nبا Elvin فردا جلسه داریم.");
        assert!(lines.contains("Dictagram") && lines.contains("Elvin") && lines.contains('\n') && !lines.contains('<'));
        run(&mut e, "en", "fa", "Email me at test@example.com or open https://dictagram.app today.");
        run(&mut e, "fa", "en", "با علی و نسترن فردا ساعت ده جلسه داریم");
        assert_eq!(e.translate("fa", "fa", "همان", &How::default()).unwrap(), "همان");
        assert!(e.translate("fa", "ja", "سلام", &How::default()).unwrap_err().contains("Japanese"));
        e.unload();
        assert!(!e.loaded());
    }
}
