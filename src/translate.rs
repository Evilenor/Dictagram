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

/// The switches for who speaks ("female", "male") and who is spoken to ("female", "male",
/// "group"), for languages whose words change with it.
pub fn address(speaker: &str, listener: &str) -> u16 {
    let speaker = match speaker {
        "female" => 1,
        "male" => 1 << 5,
        _ => 0,
    };
    let listener = match listener {
        "female" => 1 << 4,
        "male" => 1 << 6,
        "group" => 1 << 3,
        _ => 0,
    };
    speaker | listener
}

/// The written forms a language can be translated into, the model's own default first.
/// Empty when there is only one.
pub fn variants(code: &str) -> &'static [(&'static str, &'static str)] {
    match code {
        "en" => &[("en", "American"), ("en-GB", "British"), ("en-AU", "Australian"), ("en-CA", "Canadian")],
        "ar" => &[("ar", "Standard"), ("ar-EG", "Egyptian"), ("ar-LB", "Levantine"), ("ar-SA", "Gulf")],
        "zh" => &[("zh", "Simplified"), ("zh-TW", "Traditional, Taiwan"), ("zh-HK", "Traditional, Hong Kong")],
        "es" => &[("es", "Latin American"), ("es-ES", "Spain"), ("es-AR", "Argentina")],
        "de" => &[("de", "Germany"), ("de-AT", "Austria"), ("de-CH", "Switzerland")],
        "fr" => &[("fr", "France"), ("fr-CA", "Canada")],
        "pt" => &[("pt", "Brazil"), ("pt-PT", "Portugal")],
        "sr" => &[("sr", "Cyrillic"), ("sr-Latn", "Latin")],
        "uz" => &[("uz", "Latin"), ("uz-Cyrl", "Cyrillic")],
        _ => &[],
    }
}

/// `code` in the chosen written form, if that form is one of its own.
pub fn localized<'a>(code: &'a str, variant: &'a str) -> &'a str {
    if variants(code).iter().any(|v| v.0 == variant) { variant } else { code }
}

/// How to translate: the model's effort, its switches for tone and address, and the words it
/// must leave as they are.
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

/// The sentences of a text, each with its closing mark and the space after it, so that joining
/// them gives the text back.
pub fn sentences(text: &str) -> Vec<&str> {
    let (mut out, mut from, mut ended) = (Vec::new(), 0, false);
    for (i, c) in text.char_indices() {
        let closes = matches!(c, '!' | '?' | '\u{61f}' | '\u{3002}' | '\u{ff01}' | '\u{ff1f}' | '\u{6d4}' | '\u{964}' | '\n')
            // a dot inside 3.5 or example.com ends nothing
            || c == '.' && text[i + 1..].chars().next().is_none_or(char::is_whitespace);
        if ended && !closes && !c.is_whitespace() {
            out.push(&text[from..i]);
            (from, ended) = (i, false);
        }
        ended |= closes;
    }
    if from < text.len() {
        out.push(&text[from..]);
    }
    out
}

/// The language of one sentence of speech heard as `spoken`: letters of another script say it
/// is another (an English sentence in Persian speech), else it is what was heard.
pub fn of_sentence(sentence: &str, spoken: Option<&'static str>) -> &'static str {
    let guessed = guess(sentence);
    let Some(spoken) = spoken else { return guessed };
    let script = |code: &str| match code {
        "fa" | "ar" | "ur" | "ps" => 1,
        "ru" | "uk" | "be" | "bg" | "sr" | "mk" | "kk" | "ky" | "tg" | "tt" | "ba" | "mn" => 2,
        "zh" | "yue" | "ja" => 3,
        "hi" | "mr" | "ne" => 4,
        "bn" | "as" => 5,
        "el" | "hy" | "he" | "pa" | "gu" | "or" | "ta" | "te" | "kn" | "ml" | "si" | "th" | "lo" | "my" | "ka" | "am" | "km" | "ko" => 6,
        _ => 0,
    };
    // two languages of one script of their own are told apart by guess() itself
    if script(spoken) == script(guessed) && (script(spoken) != 6 || spoken == guessed) { spoken } else { guessed }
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

    /// The files were moved: what is in memory is let go and read from there next time.
    pub fn follow(&mut self, dir: PathBuf) {
        if dir != self.dir {
            self.unload();
            self.dir = dir;
        }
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

    /// A translation of words still being spoken: quick, and given up as soon as `stale` says
    /// newer words have arrived. None when given up or when there is nothing to say.
    pub fn preview(&mut self, from: &str, to: &str, text: &str, how: &How, stale: &dyn Fn() -> bool) -> Option<String> {
        let (source, target) = (known(from)?, known(to)?);
        if text.trim().is_empty() {
            return None;
        }
        if source == target {
            return Some(text.trim().to_string());
        }
        let options = TranslateOptions { beam: how.beam.clamp(1, 4), ctrl_mask: how.tone | tinytranslate::ctrl_mask_for_locale(to), ..Default::default() };
        let out = catch_unwind(AssertUnwindSafe(|| {
            let model = self.load(source, target).ok()?;
            let marks = marked(text, source, &how.keep);
            let (input, options) = match &marks {
                Some((input, _)) => (input.as_str(), TranslateOptions { is_html: true, ..options }),
                None => (text, options),
            };
            let mut stream = model.start_stream(input, options);
            let mut last = String::new();
            loop {
                if stale() {
                    return None;
                }
                match stream.next_step() {
                    Some(so_far) => last = so_far,
                    None => break,
                }
            }
            Some(if marks.is_some() { unmarked(&last) } else { last })
        }));
        let out = out.unwrap_or_else(|_| {
            self.unload();
            None
        })?;
        let out = out.trim();
        (!out.is_empty()).then(|| out.to_string())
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

/// The files that can be translated as they are, without listening to anything.
pub const TEXTS: [&str; 3] = ["srt", "vtt", "txt"];

/// Writes the translation of a .srt, .vtt or .txt file beside it (or into `dir`), named after
/// the language, and returns what it was translated from and the new file. Nothing that is
/// already there is written over.
#[allow(clippy::too_many_arguments)]
pub fn file(
    engine: &mut Engine,
    path: &Path,
    from: Option<&str>,
    to: &str,
    both: bool,
    how: &How,
    dir: Option<&Path>,
    step: &mut dyn FnMut(f32) -> bool,
) -> Result<(&'static str, PathBuf), String> {
    let kind = path.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if !TEXTS.contains(&kind.as_str()) {
        return Err("only .srt, .vtt and .txt files are translated; transcribe audio and video first".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("cannot be read: {e}"))?;
    let text = String::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".to_string())?;
    let text = text.trim_start_matches('\u{feff}');
    let read = (kind != "txt").then(|| read_subtitles(text));
    if read.as_ref().is_some_and(Vec::is_empty) {
        return Err("there are no subtitle lines in it".into());
    }
    let spoken = match &read {
        Some(cues) => cues.iter().flat_map(|c| c.lines.iter()).take(200).cloned().collect::<Vec<_>>().join(" "),
        None => text.to_string(),
    };
    let named = from.is_some();
    let from = match from {
        Some(code) => known(code).ok_or_else(|| format!("there is no translation from '{code}'"))?,
        None => guess(&spoken),
    };
    let target = known(to).ok_or_else(|| format!("there is no translation into '{to}'"))?;
    if from == target {
        return Err(format!("it is already {}; choose another language", language_name(from)));
    }
    // talk.fa.srt becomes talk.en.srt, never talk.fa.en.srt
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = stem.strip_suffix(&format!(".{from}")).unwrap_or(&stem);
    let dir = match dir {
        Some(dir) => {
            std::fs::create_dir_all(dir).map_err(|e| format!("cannot write to {}: {e}", dir.display()))?;
            dir.to_path_buf()
        }
        None => path.parent().map(Path::to_path_buf).unwrap_or_default(),
    };
    let written = match read {
        Some(read) => {
            let mut line_by_line = |line: &str| {
                // unless the language was named, a sentence in another one is read as what it is
                let heard = if named { from } else { of_sentence(line, Some(from)) };
                if heard != from && heard != target && !has(&engine.dir, heard) {
                    return Ok(line.to_string());
                }
                engine.translate(heard, to, line, how)
            };
            let out = cues(&read, both, 0, &mut line_by_line, &mut |done, all| step(done as f32 / all.max(1) as f32))?;
            crate::write_new(&dir.join(format!("{stem}.{to}.{kind}")), &out, &kind, None)?.remove(0)
        }
        None => {
            // line by line, so a long file shows how far it is and keeps its lines
            let lines: Vec<&str> = text.lines().collect();
            let mut out = String::new();
            for (i, line) in lines.iter().enumerate() {
                if !step(i as f32 / lines.len() as f32) {
                    return Err("stopped".into());
                }
                if !line.trim().is_empty() {
                    out.push_str(&engine.translate(from, to, line, how)?);
                    if both {
                        out.push('\n');
                        out.push_str(line);
                    }
                }
                out.push('\n');
            }
            let mut target = dir.join(format!("{stem}.{to}.txt"));
            let mut n = 1;
            while target.exists() {
                target = dir.join(format!("{stem}.{to}.dictagram{n}.txt"));
                n += 1;
            }
            std::fs::write(&target, out).map_err(|e| format!("{}: {e}", target.display()))?;
            target
        }
    };
    Ok((from, written))
}

/// Translates subtitles without moving them: the lines of one sentence go to the model together
/// and the answer is shared out over the same times. `both` keeps the original under it.
/// `step` hears how many lines are done, and stops the work by answering false.
/// `most` above zero keeps every translated line to that many columns: a longer one becomes two or
/// more that follow each other inside the same time. With `both` the times stay as they are.
pub fn cues(
    source: &[Cue],
    both: bool,
    most: usize,
    translate: &mut dyn FnMut(&str) -> Result<String, String>,
    step: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<Vec<Cue>, String> {
    let said = |c: &Cue| c.lines.join(" ");
    let mut out = Vec::with_capacity(source.len());
    let mut from = 0;
    for i in 1..=source.len() {
        let long = || source[from..i].iter().map(|c| c.lines.iter().map(|l| l.chars().count()).sum::<usize>()).sum::<usize>() > 220;
        if i < source.len() && !subs::ends(&said(&source[i - 1])) && source[i].start - source[i - 1].end < 0.8 && i - from < 6 && !long() {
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
        let alone = most > 0 && !both;
        match shared_out(&translated, &weights) {
            Some(pieces) => {
                for (c, piece) in group.iter().zip(pieces) {
                    if alone {
                        out.extend(one_line(c.start, c.end, &piece, most));
                        continue;
                    }
                    let mut lines = wrapped(&piece);
                    if both {
                        lines.extend(c.lines.iter().cloned());
                    }
                    out.push(Cue { start: c.start, end: c.end, lines });
                }
            }
            // too short to share out: one line over the whole sentence
            None if alone => out.extend(one_line(group[0].start, group[group.len() - 1].end, &translated, most)),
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

/// A translation too long for its line is shown as several, one after another, each for its share
/// of the time. When that would flash past too fast to read, it stays and takes two rows.
fn one_line(start: f32, end: f32, text: &str, most: usize) -> Vec<Cue> {
    let whole = |lines| vec![Cue { start, end, lines }];
    let first = subs::width(text).div_ceil(most).max(1);
    if first == 1 {
        return whole(vec![text.to_string()]);
    }
    for n in first..first + 3 {
        if (end - start) / (n as f32) < 0.8 {
            break;
        }
        let Some(parts) = shared_out(text, &vec![1; n]) else { break };
        if parts.iter().all(|p| subs::width(p) <= most) {
            let all = parts.iter().map(|p| subs::width(p)).sum::<usize>().max(1);
            let mut at = start;
            return parts
                .into_iter()
                .map(|p| {
                    let from = at;
                    at += (end - start) * subs::width(&p) as f32 / all as f32;
                    Cue { start: from, end: at.min(end), lines: vec![p] }
                })
                .collect();
        }
    }
    whole(wrapped(text))
}

/// One line as it is, or two of about the same length when it is too long to read in one.
pub fn wrapped(line: &str) -> Vec<String> {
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
    fn a_persian_file_stays_persian_without_persian_only_letters() {
        // the engine said English for the file, the letters say Persian
        let main = of_sentence("بعد از نسترن هیچی دیگه برام نمونده. خونمون، پر از گل بود.", Some("en"));
        assert_eq!(main, "fa");
        assert_eq!(of_sentence("خونمون،", Some(main)), "fa");
        assert_eq!(of_sentence("This one is English.", Some(main)), "en");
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
        let out = cues(&source, false, 0, &mut |t| { asked.push(t.to_string()); Ok(if t == "next." { "بعدی".into() } else { "یک دو سه چهار پنج شش هفت هشت".into() }) }, &mut |_, _| true).unwrap();
        assert_eq!(asked, ["one two three four five six seven eight.", "next."]);
        assert_eq!(out.len(), 3);
        assert_eq!((out[0].start, out[1].end), (0.0, 2.0));
        assert_eq!(format!("{} {}", out[0].lines.concat(), out[1].lines.concat()), "یک دو سه چهار پنج شش هفت هشت");
        let both = cues(&source[2..], true, 42, &mut |_| Ok("بعدی".into()), &mut |_, _| true).unwrap();
        assert_eq!(both[0].lines, ["بعدی", "next."]);
        let long = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen";
        let split = cues(&[cue(1.0, 7.0, "x.")], false, 42, &mut |_| Ok(long.into()), &mut |_, _| true).unwrap();
        assert!(split.len() > 1 && split.iter().all(|c| c.lines.len() == 1 && c.lines[0].len() <= 42), "one line each");
        assert_eq!(split.iter().map(|c| c.lines[0].as_str()).collect::<Vec<_>>().join(" "), long, "no word lost");
        assert!(split[0].start == 1.0 && split.last().unwrap().end <= 7.0 && split.windows(2).all(|p| p[0].end <= p[1].start + 1e-3), "inside its time");
        let quick = cues(&[cue(1.0, 1.9, "x.")], false, 42, &mut |_| Ok(long.into()), &mut |_, _| true).unwrap();
        assert_eq!((quick.len(), quick[0].lines.len()), (1, 2), "too brief to cut: two rows that stay");
        assert_eq!(cues(&source, false, 0, &mut |t| Ok(t.into()), &mut |done, _| done == 0).unwrap_err(), "stopped");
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
    fn speech_is_split_into_sentences_that_join_back() {
        for text in ["Hello there. How are you? Fine!", "سلام. خوبی؟ من خوبم", "Version 3.5 is on example.com now.  Next\nline", "今天很好。明天呢？", "", "no end"] {
            assert_eq!(sentences(text).concat(), text);
        }
        assert_eq!(sentences("Version 3.5 is out. Yes"), ["Version 3.5 is out. ", "Yes"]);
        assert_eq!(sentences("سلام. خوبی؟ من خوبم").len(), 3);
        assert_eq!(of_sentence("سلام", Some("fa")), "fa");
        assert_eq!(of_sentence("I will be there.", Some("fa")), "en");
        assert_eq!(of_sentence("Sabah gorusuruz", Some("tr")), "tr");
        assert_eq!(of_sentence("من فردا می‌آیم", Some("en")), "fa");
        assert_eq!(of_sentence("안녕", Some("el")), "ko");
        assert_eq!(of_sentence("Привет", None), "ru");
    }

    #[test]
    fn who_is_speaking_and_the_written_form() {
        assert_eq!(address("female", "male"), 1 | 1 << 6);
        assert_eq!(address("male", "group"), 1 << 5 | 1 << 3);
        assert_eq!(address("", ""), 0);
        assert_eq!(localized("en", "en-GB"), "en-GB");
        assert_eq!(localized("de", "en-GB"), "de");
        for code in languages() {
            // every written form is one the model tells apart, the first being its default
            for (i, (locale, _)) in variants(code).iter().enumerate() {
                assert_eq!(known(locale), Some(code));
                assert_eq!(tinytranslate::ctrl_mask_for_locale(locale) == 0, i == 0, "{locale}");
            }
        }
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
        let live = e.preview("fa", "en", "من امروز روی Dictagram کار کردم.", &How::default(), &|| false).unwrap();
        println!("preview => {live:?}");
        assert!(live.contains("Dictagram") && !live.contains('<'));
        assert_eq!(e.preview("fa", "en", "سلام", &How::default(), &|| true), None);
        e.unload();
        assert!(!e.loaded());
    }
}
