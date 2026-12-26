//! Models, language detection, live text and the accurate pass. No network, nothing written to disk.
//! Speech is handled one sentence at a time: each gets its own language, and a second "ear"
//! re-listens to the stretches the first language could not write (mixed Persian + English).
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use tinyasr::{DEFAULT_BEAM, DEFAULT_CONTEXT_SCORE, Event, Models, Options, Session, Transcription, Word, lid};

pub const RATE: usize = 16_000;
/// tinylid answers at these amounts of speech (ms) and after pauses, as Telegram's dictation does.
const STEPS: [usize; 4] = [1000, 2000, 5000, 10000];
const SWITCH: f32 = 0.8;
/// A hole this long (s) between two words may be speech the first ear could not write.
const HOLE: f32 = 0.7;

const NAMES: &str = "am:Amharic ar:Arabic as:Assamese az:Azerbaijani ba:Bashkir be:Belarusian bg:Bulgarian bn:Bengali \
bs:Bosnian cs:Czech da:Danish de:German el:Greek en:English es:Spanish et:Estonian fa:Persian fi:Finnish fr:French \
gu:Gujarati he:Hebrew hi:Hindi hr:Croatian hu:Hungarian hy:Armenian id:Indonesian is:Icelandic it:Italian ja:Japanese \
ka:Georgian kk:Kazakh km:Khmer kn:Kannada ko:Korean ku:Kurdish ky:Kyrgyz lo:Lao lt:Lithuanian lv:Latvian mk:Macedonian \
ml:Malayalam mn:Mongolian mr:Marathi ms:Malay my:Burmese nl:Dutch no:Norwegian or:Odia pa:Punjabi pl:Polish pt:Portuguese \
ro:Romanian ru:Russian si:Sinhala sk:Slovak sl:Slovenian sq:Albanian sr:Serbian sv:Swedish ta:Tamil te:Telugu tg:Tajik \
th:Thai tk:Turkmen tr:Turkish tt:Tatar uk:Ukrainian ur:Urdu uz:Uzbek vi:Vietnamese yue:Cantonese zh:Chinese";

pub fn language_name(code: &str) -> &str {
    NAMES.split_whitespace().find_map(|p| p.split_once(':').filter(|(c, _)| *c == code).map(|x| x.1)).unwrap_or(code)
}

fn min_confidence(speech_ms: usize) -> f32 {
    match speech_ms {
        0..1000 => 2.0,
        1000..2000 => 0.85,
        2000..5000 => 0.75,
        5000..10000 => 0.6,
        _ => 0.5,
    }
}

pub fn join<'a>(words: impl IntoIterator<Item = &'a Word>) -> String {
    let mut s = String::new();
    for w in words {
        if !s.is_empty() && !w.join && !w.text.starts_with('\n') && !s.ends_with('\n') {
            s.push(' ');
        }
        s.push_str(&w.text);
    }
    s
}

pub struct Engine {
    dir: PathBuf,
    lid: lid::Model,
    loaded: HashMap<PathBuf, &'static Models>,
    threads: usize,
    /// Your own names and jargon: the decoder is biased toward them.
    pub phrases: Vec<String>,
    /// Second ear for mixed speech.
    pub mixed: bool,
    /// The last language that was not English: the second ear when a sentence is detected as English.
    home: String,
}

impl Engine {
    pub fn open(dir: PathBuf) -> Result<Engine, String> {
        let read = |n: &str| std::fs::read(dir.join(n)).map_err(|e| format!("{n}: {e}"));
        let vad = read("silero_vad.onnx")?;
        let mut lid = lid::Model::from_bytes(&read("tinylid.bin")?).map_err(|e| format!("tinylid.bin: {e}"))?;
        lid.set_vad(&vad).map_err(|e| format!("silero_vad.onnx: {e}"))?;
        let threads = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).clamp(1, 6));
        lid.set_threads(threads);
        Ok(Engine { dir, lid, loaded: HashMap::new(), threads, phrases: Vec::new(), mixed: true, home: "fa".into() })
    }

    fn packs(&self) -> Vec<(String, PathBuf)> {
        let Ok(dir) = std::fs::read_dir(&self.dir) else { return Vec::new() };
        dir.flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "tzf"))
            .filter_map(|p| Some((p.file_stem()?.to_str()?.to_string(), p))).filter(|(n, _)| n != "en-fa")
            .collect()
    }

    /// Every language of the installed packs.
    pub fn langs(&self) -> Vec<String> {
        let mut all: Vec<String> = self.packs().iter().flat_map(|(n, _)| n.split('-').map(String::from).collect::<Vec<_>>()).collect();
        all.sort();
        all.dedup();
        all
    }

    pub fn pack(&self, lang: &str) -> Option<PathBuf> {
        let preferred = match lang {
            "en" => "en-ru-uk",
            "fa" => "en-fa",
            _ => "",
        };
        let packs = self.packs();
        packs
            .iter()
            .find(|(n, _)| n == preferred)
            .or_else(|| packs.iter().filter(|(n, _)| n.split('-').any(|c| c == lang)).min_by_key(|(n, _)| n.len()))
            .map(|x| x.1.clone())
    }

    fn models(&mut self, lang: &str) -> Result<&'static Models, String> {
        let path = self.pack(lang).ok_or_else(|| format!("No model for {}", language_name(lang)))?;
        if let Some(m) = self.loaded.get(&path) {
            return Ok(m);
        }
        let mut m = Models::load_file(&path, self.dir.join("silero_vad.onnx")).map_err(|e| format!("{}: {e}", path.display()))?;
        m.set_threads(self.threads);
        // optional: splits long text into paragraphs, as Telegram does
        let para = self.dir.join("tinypar.tpar");
        if para.exists() {
            let _ = m.set_para_file(Some(&para));
        }
        let m: &'static Models = Box::leak(Box::new(m)); // at most one per pack, kept for the program's life
        self.loaded.insert(path, m);
        Ok(m)
    }

    fn speech_ms(&self, audio: &[f32]) -> usize {
        self.lid.speech(&audio[..audio.len().min(RATE * 60)]).map_or(0, |s| s.len() / (RATE / 1000))
    }

    fn detect(&self, audio: &[f32]) -> Option<(String, f32)> {
        let all = self.langs();
        let c: Vec<&str> = all.iter().map(String::as_str).collect();
        self.lid.detect(&audio[..audio.len().min(RATE * 60)], &c)
    }

    /// The most accurate pass in one language: full context, beam search.
    fn words(&mut self, audio: &[f32], lang: &str) -> Result<Vec<Word>, String> {
        let m = self.models(lang)?;
        let mut t = Transcription::new(m, lang, DEFAULT_BEAM)?;
        let phrases: Vec<&str> = self.phrases.iter().map(String::as_str).collect();
        t.set_context_phrases(&phrases, DEFAULT_CONTEXT_SCORE);
        t.push(audio);
        t.finish();
        Ok(t.flatten().collect())
    }

    /// One finished sentence: decides its language, writes it, then fills the holes with the second ear.
    pub fn sentence(&mut self, audio: &[f32], hint: &str, forced: bool) -> Result<(String, Vec<Word>), String> {
        let ms = self.speech_ms(audio);
        if ms == 0 {
            return Ok((hint.into(), Vec::new()));
        }
        let mut lang = hint.to_string();
        if !forced {
            if let Some((l, p)) = self.detect(audio) {
                if p >= min_confidence(ms).min(0.6) {
                    lang = l;
                }
            }
        }
        if lang != "en" {
            self.home = lang.clone();
        }
        let mut words = self.words(audio, &lang)?;
        let second = if lang == "en" { self.home.clone() } else { "en".into() };
        if self.mixed && second != lang && self.pack(&second).is_some() {
            self.fill_holes(audio, &second, &mut words)?;
        }
        Ok((lang, words))
    }

    fn fill_holes(&mut self, audio: &[f32], lang: &str, words: &mut Vec<Word>) -> Result<(), String> {
        let mut holes = Vec::new();
        let mut from = 0.0f32;
        for (i, w) in words.iter().enumerate() {
            if w.start - from > HOLE {
                holes.push((i, from, w.start));
            }
            from = w.end + 0.2; // `end` is where the last token starts
        }
        let total = audio.len() as f32 / RATE as f32;
        if total - from > HOLE {
            holes.push((words.len(), from, total));
        }
        for (at, a, b) in holes.into_iter().rev() {
            let (i, j) = ((a * RATE as f32) as usize, ((b * RATE as f32) as usize).min(audio.len()));
            if i >= j || self.speech_ms(&audio[i..j]) < 350 {
                continue;
            }
            let mut extra = self.words(&audio[i..j], lang)?;
            for w in &mut extra {
                w.start += a;
                w.end += a;
            }
            words.splice(at..at, extra);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Will not change.
    Final,
    /// Re-decoded with context, may still change.
    Open,
    /// Newest words from the streaming pass.
    Tail,
}

/// One dictation: finished sentences plus the sentence being spoken.
pub struct Dictation {
    /// Audio of the open sentence only.
    audio: Vec<f32>,
    /// Seconds of audio already made final.
    offset: f32,
    session: Option<Session<'static>>,
    pub lang: String,
    forced: bool,
    sure: bool,
    done: Vec<Word>,
    committed: Vec<Word>,
    open: Vec<Word>,
    tail: Vec<Word>,
    checked_at: usize,
    step: usize,
    prev_ms: usize,
    answered_ms: usize,
}

impl Dictation {
    /// `first`: the language to show text in until tinylid is sure (the last one used).
    pub fn start(e: &mut Engine, forced: Option<&str>, first: &str) -> Result<Dictation, String> {
        let lang = match forced {
            Some(l) => l.to_string(),
            None if e.pack(first).is_some() => first.to_string(),
            None => e.langs().first().cloned().ok_or("No language model installed")?,
        };
        let mut d = Dictation {
            audio: Vec::new(), offset: 0.0, session: None, lang: String::new(), forced: forced.is_some(), sure: false,
            done: Vec::new(), committed: Vec::new(), open: Vec::new(), tail: Vec::new(),
            checked_at: 0, step: 0, prev_ms: 0, answered_ms: 0,
        };
        d.restart(e, &lang)?;
        Ok(d)
    }

    fn restart(&mut self, e: &mut Engine, lang: &str) -> Result<(), String> {
        let m = e.models(lang)?;
        let t0 = Instant::now();
        let opt = Options { clock: Some(Box::new(move || t0.elapsed().as_secs_f64())), ..Options::default() };
        let mut s = Session::new(m, lang, opt)?;
        let phrases: Vec<&str> = e.phrases.iter().map(String::as_str).collect();
        s.set_context_phrases(&phrases, DEFAULT_CONTEXT_SCORE);
        self.lang = lang.to_string();
        self.committed.clear();
        self.open.clear();
        self.tail.clear();
        let replay = s.push(&self.audio);
        self.session = Some(s);
        self.apply(replay);
        Ok(())
    }

    /// The language was changed while speaking.
    pub fn set_forced(&mut self, e: &mut Engine, forced: Option<&str>) -> Result<(), String> {
        self.forced = forced.is_some();
        (self.sure, self.checked_at, self.step, self.prev_ms, self.answered_ms) = (false, 0, 0, 0, 0);
        match forced {
            Some(l) if l != self.lang => self.restart(e, l),
            _ => Ok(()),
        }
    }

    /// True when the session made a sentence final.
    fn apply(&mut self, events: Vec<Event>) -> bool {
        let mut committed = false;
        for ev in events {
            match ev {
                Event::Commit(w) => {
                    committed |= !w.is_empty();
                    self.committed.extend(w);
                    self.open.clear();
                    self.tail.clear();
                }
                Event::Replace(w) => self.committed = w,
                Event::Partial { open, tail } => {
                    self.open = open;
                    self.tail = tail;
                }
                Event::Eou { .. } => {}
            }
        }
        committed
    }

    pub fn push(&mut self, e: &mut Engine, chunk: &[f32]) -> Result<(), String> {
        self.audio.extend_from_slice(chunk);
        let events = self.session.as_mut().map(|s| s.push(chunk)).unwrap_or_default();
        if self.apply(events) {
            return self.close(e);
        }
        if !self.forced && self.audio.len() >= self.checked_at + RATE * 7 / 10 {
            self.identify(e)?;
        }
        Ok(())
    }

    /// The open sentence ended: give it the accurate pass and start the next one.
    fn close(&mut self, e: &mut Engine) -> Result<(), String> {
        let len = self.audio.len();
        let cut = self.open.iter().chain(&self.tail).next().map_or(len, |w| (((w.start - 0.1).max(0.0) * RATE as f32) as usize).min(len));
        let rest = self.audio.split_off(cut);
        let head = std::mem::replace(&mut self.audio, rest);
        self.take(e, &head)?;
        (self.checked_at, self.step, self.prev_ms, self.answered_ms, self.sure) = (0, 0, 0, 0, false);
        let lang = self.lang.clone();
        self.restart(e, &lang)
    }

    /// Pause: everything heard so far gets the accurate pass, then listening starts afresh.
    pub fn flush(&mut self, e: &mut Engine) -> Result<(), String> {
        if self.audio.is_empty() {
            return Ok(());
        }
        let head = std::mem::take(&mut self.audio);
        self.take(e, &head)?;
        (self.checked_at, self.step, self.prev_ms, self.answered_ms, self.sure) = (0, 0, 0, 0, false);
        let lang = self.lang.clone();
        self.restart(e, &lang)
    }

    fn take(&mut self, e: &mut Engine, head: &[f32]) -> Result<(), String> {
        let (lang, mut words) = e.sentence(head, &self.lang, self.forced)?;
        for w in &mut words {
            w.start += self.offset;
            w.end += self.offset;
        }
        self.offset += head.len() as f32 / RATE as f32;
        self.done.extend(words);
        self.lang = lang;
        Ok(())
    }

    fn identify(&mut self, e: &mut Engine) -> Result<(), String> {
        self.checked_at = self.audio.len();
        if self.audio.len() > RATE * 30 {
            return Ok(());
        }
        let ms = e.speech_ms(&self.audio);
        let due = self.step < STEPS.len() && ms >= STEPS[self.step];
        let pause = ms >= STEPS[0] && ms.saturating_sub(self.prev_ms) < 100 && ms.saturating_sub(self.answered_ms) >= 100;
        self.prev_ms = ms;
        if !(due || pause) {
            return Ok(());
        }
        while self.step < STEPS.len() && STEPS[self.step] <= ms {
            self.step += 1;
        }
        self.answered_ms = ms;
        if let Some((lang, p)) = e.detect(&self.audio) {
            if p >= min_confidence(ms) {
                if lang == self.lang {
                    self.sure = true;
                } else if !(self.sure && p < SWITCH) {
                    self.restart(e, &lang)?;
                    self.sure = true;
                }
            }
        }
        Ok(())
    }

    pub fn words(&self) -> Vec<(String, Kind, bool)> {
        let tag = |w: &[Word], k: Kind| w.iter().map(move |w| (w.text.clone(), k, w.join)).collect::<Vec<_>>();
        [tag(&self.done, Kind::Final), tag(&self.committed, Kind::Open), tag(&self.open, Kind::Open), tag(&self.tail, Kind::Tail)].concat()
    }

    /// Ends the dictation and returns the last language and every word with its time.
    pub fn finish(mut self, e: &mut Engine) -> Result<(String, Vec<Word>), String> {
        self.session = None;
        let head = std::mem::take(&mut self.audio);
        self.take(e, &head)?;
        Ok((self.lang, self.done))
    }
}
