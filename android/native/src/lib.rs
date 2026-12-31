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

use dictagram::asr::{self, Dictation, Engine, Kind};
use jni::JNIEnv;
use jni::objects::{JClass, JObject, JShortArray, JString};
use jni::sys::{jboolean, jfloat, jint, jlong, jstring};
use tinytranslate::{TranslateOptions, Translator};

struct Speech {
    live: Option<Dictation>,
    engine: Engine,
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

/// What the panel needs, as one string Kotlin only carries: language, then a record per word.
fn encode(lang: &str, words: &[(String, Kind, bool)]) -> String {
    let mut out = lang.to_string();
    for (text, kind, join) in words {
        let k = match kind { Kind::Final => 'F', Kind::Open => 'O', Kind::Tail => 'T' };
        out.push('\u{1f}');
        out.push(k);
        out.push(if *join { '1' } else { '0' });
        out.push_str(text);
    }
    out
}

fn decode(state: &str) -> (String, Vec<(String, Kind, bool)>) {
    let mut parts = state.split('\u{1f}');
    let lang = parts.next().unwrap_or("").to_string();
    let words = parts
        .filter_map(|p| {
            let mut c = p.chars();
            let kind = match c.next()? { 'F' => Kind::Final, 'O' => Kind::Open, _ => Kind::Tail };
            let join = c.next()? == '1';
            Some((c.as_str().to_string(), kind, join))
        })
        .collect();
    (lang, words)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_open<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, dir: JString<'a>) -> jlong {
    guard(&mut env, 0, |env| {
        let engine = Engine::open(read(env, &dir)?.into())?;
        Ok(Box::into_raw(Box::new(Speech { live: None, engine })) as jlong)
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
        give(env, &encode(name, &words))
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
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_finish<'a>(mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let s: &mut Speech = at(h)?;
        let live = s.live.take().ok_or("no dictation is running")?;
        let (lang, words) = live.finish(&mut s.engine)?;
        give(env, &format!("{lang}\u{1f}{}", asr::tidy(&asr::join(&words), false, false)))
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_cancel(_: JNIEnv, _: JClass, h: jlong) {
    if let Ok(s) = at::<Speech>(h) {
        s.live = None;
    }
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
    mut env: JNIEnv<'a>, _: JClass<'a>, h: jlong, text: JString<'a>, beam: jint,
) -> jstring {
    guard(&mut env, std::ptr::null_mut(), |env| {
        let text = read(env, &text)?;
        let t: &mut Translator = at(h)?;
        let options = TranslateOptions { beam: beam.clamp(1, 4) as usize, ..Default::default() };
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
    paused: jboolean, finishing: jboolean, scale: jfloat, bitmap: JObject<'a>,
) {
    guard(&mut env, (), |env| {
        let (language, words) = decode(&read(env, &state)?);
        let view = overlay::View {
            language: if language.is_empty() { "Detecting\u{2026}".into() } else { language },
            was: String::new(),
            swap: 1.0,
            age,
            copied: false,
            words,
            ms: 0,
            level,
            paused: paused != 0,
            finishing: finishing != 0,
            polishing: false,
            clock: age,
            message: read(env, &message)?,
            update: false,
        };
        let p: &mut Panel = at(h)?;
        let (pix, mut hits) = overlay::draw(&mut p.painter, &view, scale, None);
        let top = blit(env, &bitmap, &pix)?;
        for (a, _) in &mut hits {
            a[1] += top;
        }
        p.hits = hits;
        Ok(())
    })
}

/// Which button is under the finger: the order of `overlay::Hit`, or -1.
#[unsafe(no_mangle)]
pub extern "system" fn Java_io_github_evilenor_dictagram_Native_panelHit(_: JNIEnv, _: JClass, h: jlong, x: jfloat, y: jfloat) -> jint {
    let Ok(p) = at::<Panel>(h) else { return -1 };
    p.hits.iter().find(|(a, _)| canvas::inside(*a, x, y)).map_or(-1, |(_, hit)| *hit as jint)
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
        dst.fill(0);
        let row = 4 * pix.width().min(info.width) as usize;
        let top = info.height.saturating_sub(pix.height());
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
