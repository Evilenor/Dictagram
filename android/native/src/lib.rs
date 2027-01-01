//! The Android side of Dictagram: the same recognizer, and the same panel drawn by the same code.
#![allow(dead_code)] // the shared files also serve the Windows app

#[path = "../../../src/canvas.rs"]
mod canvas;
#[path = "../../../src/glow.rs"]
mod glow;
#[path = "../../../src/mark.rs"]
mod mark;
#[path = "../../../src/overlay.rs"]
mod overlay;

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

use dictagram::Word;
use dictagram::asr::{self, Dictation, Engine, Kind};
use dictagram::subs::Style;
use jni::JNIEnv;
use jni::objects::{JClass, JObject, JShortArray, JString};
use jni::sys::{jboolean, jfloat, jint, jlong, jstring};
use tinytranslate::{TranslateOptions, Translator};

struct Speech {
    live: Option<Dictation>,
    engine: Engine,
    /// spoken punctuation and edits: none when they are turned off
    spoken: Option<asr::Spoken>,
    /// whether they are carried out while the words are still coming
    shown: bool,
    latin_digits: bool,
}

/// The commands of "en,fa,…": the later language wins a phrase two of them share.
fn spoken_of(codes: &str) -> Option<asr::Spoken> {
    let langs: Vec<String> = codes.split(',').filter(|c| !c.is_empty()).map(String::from).collect();
    (!langs.is_empty()).then(|| asr::Spoken::new(&langs))
}

/// The panel keeps a command's words for good. There are only as many as the command table has.
fn kept(s: &str) -> &'static str {
    static KEPT: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut all = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(found) = all.iter().find(|k| **k == s) {
        return found;
    }
    let made: &'static str = Box::leak(s.into());
    all.push(made);
    made
}

struct Panel {
    painter: canvas::Painter,
    hits: Vec<(canvas::Area, overlay::Hit)>,
}

/// Errors and panics become Java exceptions instead of taking the keyboard down.
fn guard<T: Copy>(env: &mut JNIEnv, or: T, f: impl FnOnce(&mut JNIEnv) -> Result<T, String>) -> T {
    let why = match catch_unwind(AssertUnwindSafe(|| f(env))) {
        Ok(Ok(v)) => return v,
        Ok(Err(why)) => why,
        Err(_) => "the speech engine stopped unexpectedly".into(),
    };
    let _ = env.throw_new("java/lang/RuntimeException", why);
    or
}

fn read(env: &mut JNIEnv, s: &JString) -> Result<String, String> {
    env.get_string(s).map(Into::into).map_err(|e| e.to_string())
}

fn give(env: &mut JNIEnv, s: &str) -> Result<jstring, String> {
    env.new_string(s).map(|s| s.into_raw()).map_err(|e| e.to_string())
}

/// SAFETY: `h` came from `Box::into_raw` below and Kotlin uses it from one thread.
fn at<'a, T>(h: jlong) -> Result<&'a mut T, String> {
    unsafe { (h as *mut T).as_mut() }.ok_or_else(|| "the speech engine is not open".into())
}

/// What the panel needs, as one string Kotlin only carries: language, then a record per word, then
/// one per command carried out ('C'). A small letter marks a word that a command wrote.
fn encode(lang: &str, live: &asr::Live) -> String {
    let mut out = lang.to_string();
    for (i, (text, kind, join)) in live.words.iter().enumerate() {
        let k = match kind { Kind::Final => 'F', Kind::Open => 'O', Kind::Tail => 'T' };
        out.push('\u{1f}');
        out.push(if live.made.get(i) == Some(&true) { k.to_ascii_lowercase() } else { k });
        out.push(if *join { '1' } else { '0' });
        out.push_str(text);
    }
    for c in &live.commands {
        out.push_str(&format!("\u{1f}C{}\u{1e}{}\u{1e}{}", c.got, c.said, c.removed));
    }
    out
}

fn decode(state: &str) -> (String, asr::Live) {
    let mut parts = state.split('\u{1f}');
    let lang = parts.next().unwrap_or("").to_string();
    let mut live = asr::Live::default();
    for p in parts {
        let mut c = p.chars();
        let Some(first) = c.next() else { continue };
        if first == 'C' {
            let mut said = c.as_str().splitn(3, '\u{1e}');
            if let (Some(got), Some(said), Some(removed)) = (said.next(), said.next(), said.next()) {
                live.commands.push(asr::Command { said: kept(said), got: kept(got), removed: removed.into() });
            }
            continue;
        }
        let kind = match first.to_ascii_uppercase() { 'F' => Kind::Final, 'O' => Kind::Open, _ => Kind::Tail };
        let Some(join) = c.next() else { continue };
        live.words.push((c.as_str().to_string(), kind, join == '1'));
        live.made.push(first.is_ascii_lowercase());
    }
    (lang, live)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_open<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, dir: JString<'a>) -> jlong {
    guard(&mut env, 0, |env| {
        let engine = Engine::open(read(env, &dir)?.into())?;
        Ok(Box::into_raw(Box::new(Speech { live: None, engine, spoken: None, shown: false, latin_digits: false })) as jlong)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_close(_: JNIEnv, _: JClass, h: jlong) {
    if h != 0 {
        drop(unsafe { Box::from_raw(h as *mut Speech) });
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_start<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong, forced: JString<'a>, first: JString<'a>) {
    guard(&mut env, (), |env| {
        let (forced, first) = (read(env, &forced)?, read(env, &first)?);
        let s: &mut Speech = at(h)?;
        s.live = None;
        s.live = Some(Dictation::start(&mut s.engine, Some(forced.as_str()).filter(|f| !f.is_empty()), &first)?);
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_feed<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong, pcm: JShortArray<'a>, n: jint) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let mut raw = vec![0i16; n.max(0) as usize];
        env.get_short_array_region(&pcm, 0, &mut raw).map_err(|e| e.to_string())?;
        let chunk: Vec<f32> = raw.iter().map(|&x| x as f32 / 32768.0).collect();
        let s: &mut Speech = at(h)?;
        let live = s.live.as_mut().ok_or("no dictation is running")?;
        live.push(&mut s.engine, &chunk)?;
        let words = live.words();
        let name = if live.sure() || !words.is_empty() { asr::language_name(&live.lang) } else { "" };
        let state = match s.spoken.as_ref().filter(|_| s.shown) {
            Some(spoken) => encode(name, &asr::live(&words, s.latin_digits, spoken)),
            None => encode(name, &asr::Live { words, ..Default::default() }),
        };
        give(env, &state)
    })
}

/// The language was changed while speaking ("" is automatic).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_language<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong, forced: JString<'a>) {
    guard(&mut env, (), |env| {
        let forced = read(env, &forced)?;
        let s: &mut Speech = at(h)?;
        if let Some(live) = s.live.as_mut() {
            live.set_forced(&mut s.engine, Some(forced.as_str()).filter(|f| !f.is_empty()))?;
        }
        Ok(())
    })
}

/// The code of the language being spoken ("" while it is still unsure).
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_spoken(mut env: JNIEnv, _: JClass, h: jlong) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let s: &mut Speech = at(h)?;
        let code = s.live.as_ref().filter(|l| l.sure()).map_or("", |l| l.lang.as_str());
        give(env, code)
    })
}

/// The language's code, a unit separator, and the text to type.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_finish<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong, no_period: jboolean, latin_digits: jboolean,
) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let s: &mut Speech = at(h)?;
        let live = s.live.take().ok_or("no dictation is running")?;
        let (lang, words) = live.finish(&mut s.engine)?;
        let text = asr::tidy(&asr::join(&words), no_period != 0, latin_digits != 0, s.spoken.as_ref());
        give(env, &format!("{lang}\u{1f}{text}"))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_cancel(_: JNIEnv, _: JClass, h: jlong) {
    if let Ok(s) = at::<Speech>(h) {
        s.live = None;
    }
}

/// The person's choices: their words ("a name" or "heard = written", one a line), paragraphs,
/// whether a second language may fill the gaps, whether this device reads the fast way, and whether it
/// also has the word-by-word pass.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_configure<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong, words: JString<'a>, paragraphs: jboolean, mixed: jboolean, quick: jboolean,
    stream: jboolean, mine: JString<'a>, commands: JString<'a>, live: jboolean, latin_digits: jboolean,
) {
    guard(&mut env, (), |env| {
        let text = read(env, &words)?;
        let (mine, commands) = (read(env, &mine)?, read(env, &commands)?);
        let s: &mut Speech = at(h)?;
        let (mut phrases, mut rules) = (Vec::new(), Vec::new());
        let lines = text.trim_start_matches('\u{feff}').lines().map(str::trim);
        for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
            match line.split_once('=') {
                Some((heard, written)) => rules.extend(asr::rule(heard, written)),
                None => phrases.push(line.to_string()),
            }
        }
        s.engine.phrases = phrases;
        s.engine.rules = rules;
        s.engine.mixed = mixed != 0;
        s.engine.quick = quick != 0;
        s.engine.stream = stream != 0;
        s.engine.set_paragraphs(paragraphs != 0);
        // until speech says otherwise, your first language not in Latin letters judges
        s.engine.prefer(&mine.split(',').filter(|c| !c.is_empty()).collect::<Vec<_>>());
        s.spoken = spoken_of(&commands);
        s.shown = live != 0;
        s.latin_digits = latin_digits != 0;
        Ok(())
    })
}

// One word of a file's transcript travels as "start RS end RS join RS text"; words are US apart.
fn pack_words(words: &[Word]) -> String {
    words
        .iter()
        .map(|w| format!("{}\u{1e}{}\u{1e}{}\u{1e}{}", w.start, w.end, u8::from(w.join), w.text))
        .collect::<Vec<_>>()
        .join("\u{1f}")
}

fn unpack_words(packed: &str) -> Vec<Word> {
    packed
        .split('\u{1f}')
        .filter_map(|record| {
            let mut field = record.splitn(4, '\u{1e}');
            let start = field.next()?.parse().ok()?;
            let end = field.next()?.parse().ok()?;
            let join = field.next()? == "1";
            Some(Word { text: field.next()?.to_string(), start, end, join })
        })
        .collect()
}

/// One piece of a file (mono, at its own `rate`): the language's code, a unit separator, and the
/// words with their times counted from the start of the piece.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_transcribe<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong, pcm: JShortArray<'a>, n: jint, rate: jint, forced: JString<'a>, hint: JString<'a>,
) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let (forced, hint) = (read(env, &forced)?, read(env, &hint)?);
        let mut raw = vec![0i16; n.max(0) as usize];
        env.get_short_array_region(&pcm, 0, &mut raw).map_err(|e| e.to_string())?;
        let audio: Vec<f32> = raw.iter().map(|&x| x as f32 / 32768.0).collect();
        let audio = dictagram::wav::to_16k(audio, rate.max(0) as u32)?;
        let s: &mut Speech = at(h)?;
        let forced = Some(forced.as_str()).filter(|f| !f.is_empty());
        let (lang, words) = dictagram::transcribe(&mut s.engine, &audio, forced, &hint, &mut |_, _| true)?;
        give(env, &format!("{lang}\u{1f}{}", pack_words(&words)))
    })
}

/// A finished text as dictation types it: the person's choices about the last full stop and digits.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_tidy<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, text: JString<'a>, no_period: jboolean, latin_digits: jboolean, commands: JString<'a>,
) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let (text, commands) = (read(env, &text)?, read(env, &commands)?);
        give(env, &asr::tidy(&text, no_period != 0, latin_digits != 0, spoken_of(&commands).as_ref()))
    })
}

/// What can be said, for the settings: "gives\tin English\tin `code`" a line, "/" between two ways.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_commandList<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, code: JString<'a>,
) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let code = read(env, &code)?;
        let rows: Vec<String> = dictagram::lexicon::listed(&code).iter()
            .map(|(gives, english, own)| format!("{gives}\t{english}\t{own}"))
            .collect();
        give(env, &rows.join("\n"))
    })
}

/// The words of a whole file as "srt", "vtt", "txt", "lrc" or "json".
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_subtitles<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, words: JString<'a>, format: JString<'a>, style: JString<'a>,
) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let (words, format, style) = (read(env, &words)?, read(env, &format)?, read(env, &style)?);
        give(env, &dictagram::render(&format, &unpack_words(&words), Style::from_name(&style)))
    })
}

/// The subtitle lines of a file, for correcting by hand: start, end and words with U+001E between them, and
/// U+001F between lines.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_cues<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, words: JString<'a>, style: JString<'a>,
) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let (words, style) = (read(env, &words)?, read(env, &style)?);
        let rows: Vec<String> = dictagram::subs::cues(&unpack_words(&words), Style::from_name(&style))
            .iter()
            .map(|c| format!("{}\u{1e}{}\u{1e}{}", c.start, c.end, c.text()))
            .collect();
        give(env, &rows.join("\u{1f}"))
    })
}

/// Lines as [`Java_io_github_evilenor_dictagram_Native_cues`] packs them, perhaps corrected, as a file.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_renderCues<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, cues: JString<'a>, format: JString<'a>,
) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let (cues, format) = (read(env, &cues)?, read(env, &format)?);
        // a line and its translation travel as one cue: two lines where the format has them, else one
        let two = !matches!(format.as_str(), "lrc" | "json" | "txt");
        let cues: Vec<dictagram::subs::Cue> = cues
            .split('\u{1f}')
            .filter_map(|row| {
                let mut field = row.splitn(3, '\u{1e}');
                let (start, end) = (field.next()?.parse().ok()?, field.next()?.parse().ok()?);
                let text = field.next()?;
                let lines = if two { text.split('\n').map(str::to_string).collect() } else { vec![text.replace('\n', " / ")] };
                Some(dictagram::subs::Cue { start, end, lines })
            })
            .collect();
        give(env, &dictagram::dressed(&format, &cues))
    })
}

/// One direction, loaded from the packs in `dir`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_translatorOpen<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, dir: JString<'a>, from: JString<'a>, to: JString<'a>, threads: jint,
) -> jlong {
    guard(&mut env, 0, |env| {
        let (dir, from, to) = (read(env, &dir)?, read(env, &from)?, read(env, &to)?);
        let pack = |name: String| std::path::Path::new(&dir).join(format!("{name}.ttpack"));
        let mut t = Translator::load_files(
            pack("core".into()), pack(from.clone()), pack(format!("{from}_in")), pack(to.clone()), pack(format!("{to}_out")),
        )?;
        t.set_threads(threads.max(1) as usize);
        Ok(Box::into_raw(Box::new(t)) as jlong)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_translate<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong, text: JString<'a>, beam: jint, mask: jint,
) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let text = read(env, &text)?;
        let t: &mut Translator = at(h)?;
        let options = TranslateOptions { beam: beam.clamp(1, 4) as usize, ctrl_mask: mask as u16, ..Default::default() };
        give(env, &t.translate_with_options(&text, options))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_translatorClose(_: JNIEnv, _: JClass, h: jlong) {
    if h != 0 {
        drop(unsafe { Box::from_raw(h as *mut Translator) });
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_panelNew(mut env: JNIEnv, _: JClass) -> jlong {
    guard(&mut env, 0, |_| {
        Ok(Box::into_raw(Box::new(Panel { painter: canvas::Painter::new(), hits: Vec::new() })) as jlong)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_panelDraw<'a>(
    mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong, state: JString<'a>, message: JString<'a>, level: jfloat, age: jfloat,
    ms: jint, paused: jboolean, finishing: jboolean, copied: jboolean, motion: jboolean, scale: jfloat, width: jfloat,
    lines: jfloat, into: JString<'a>, code: JString<'a>, translated: JString<'a>, bitmap: JObject<'a>,
) -> jint {
    guard(&mut env, 0, |env| {
        let (language, said) = decode(&read(env, &state)?);
        let view = overlay::View {
            made: said.made,
            commands: said.commands,
            language: if language.is_empty() { "Detecting\u{2026}".into() } else { language },
            was: String::new(),
            swap: 1.0,
            age,
            copied: copied != 0,
            words: said.words,
            ms: ms.max(0) as _,
            level,
            paused: paused != 0,
            finishing: finishing != 0,
            polishing: false,
            clock: age,
            message: read(env, &message)?,
            update: false,
        };
        let phone = overlay::Phone {
            width,
            lines,
            into: read(env, &into)?,
            code: read(env, &code)?,
            translated: read(env, &translated)?,
        };
        overlay::look("", false, motion != 0);
        let p: &mut Panel = at(h)?;
        let (pix, mut hits) = overlay::draw_phone(&mut p.painter, &view, scale, &phone);
        let top = blit(env, &bitmap, &pix)?;
        for (a, _) in &mut hits {
            a[1] += top;
        }
        p.hits = hits;
        // the highest thing drawn is the row of pills, 8 dp down the picture
        Ok((top + 8.0 * scale) as jint)
    })
}

/// Every button of the last drawn frame as "which,x,y,wide,high;", `which` being its place in `overlay::Hit`:
/// asked for right after drawing, on the same thread, so that touches never reach into the panel.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_panelHits<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let p: &mut Panel = at(h)?;
        let all: String =
            p.hits.iter().map(|(a, hit)| format!("{},{},{},{},{};", *hit as jint, a[0], a[1], a[2], a[3])).collect();
        give(env, &all)
    })
}

#[repr(C)]
#[derive(Default)]
struct BitmapInfo {
    width: u32,
    height: u32,
    stride: u32,
    format: i32,
    flags: u32,
}

#[link(name = "jnigraphics")]
unsafe extern "C" {
    fn AndroidBitmap_getInfo(env: *mut jni::sys::JNIEnv, bitmap: jni::sys::jobject, info: *mut BitmapInfo) -> i32;
    fn AndroidBitmap_lockPixels(env: *mut jni::sys::JNIEnv, bitmap: jni::sys::jobject, addr: *mut *mut c_void) -> i32;
    fn AndroidBitmap_unlockPixels(env: *mut jni::sys::JNIEnv, bitmap: jni::sys::jobject) -> i32;
}

/// Copies the panel to the bottom of an ARGB_8888 bitmap (same bytes as tiny-skia: premultiplied RGBA).
fn blit(env: &mut JNIEnv, bitmap: &JObject, pix: &tiny_skia::Pixmap) -> Result<f32, String> {
    let (raw_env, raw) = (env.get_raw(), bitmap.as_raw());
    let mut info = BitmapInfo::default();
    let mut addr = std::ptr::null_mut();
    // SAFETY: the pixels are used only between lock and unlock, within stride * height
    unsafe {
        if AndroidBitmap_getInfo(raw_env, raw, &mut info) != 0 || info.format != 1 {
            return Err("the panel needs an ARGB_8888 bitmap".into());
        }
        if AndroidBitmap_lockPixels(raw_env, raw, &mut addr) != 0 {
            return Err("the panel bitmap could not be locked".into());
        }
        let dst = std::slice::from_raw_parts_mut(addr as *mut u8, (info.stride * info.height) as usize);
        let row = 4 * pix.width().min(info.width) as usize;
        let top = info.height.saturating_sub(pix.height());
        // the rows the panel covers are written over whole: only those above it need clearing
        if row == 4 * info.width as usize { dst[..(info.stride * top) as usize].fill(0) } else { dst.fill(0) }
        let skip = pix.height().saturating_sub(info.height);
        for y in 0..pix.height().min(info.height) {
            let from = (4 * pix.width() * (y + skip)) as usize;
            let to = (info.stride * (y + top)) as usize;
            dst[to..to + row].copy_from_slice(&pix.data()[from..from + row]);
        }
        AndroidBitmap_unlockPixels(raw_env, raw);
        Ok(top as f32 - skip as f32)
    }
}
