//! The first dictation on Linux: tap or hold Right Ctrl, speak, and the words are typed where you
//! are; Escape throws them away. A stand-in that proves the panel, the key, the microphone and
//! pasting on a real desktop. The behaviour in main.rs takes its place once it is shared
//! (docs/linux/PLAN.md).
#![allow(dead_code, non_snake_case)] // the app uses more of these modules than this does

#[path = "../audio.rs"]
mod audio;
#[path = "../canvas.rs"]
mod canvas;
#[path = "../changelog.rs"]
mod changelog;
#[path = "../config.rs"]
mod config;
#[path = "../downloads.rs"]
mod downloads;
#[path = "../fonts.rs"]
mod fonts;
#[path = "../glow.rs"]
mod glow;
#[path = "../history.rs"]
mod history;
#[path = "../jobs.rs"]
mod jobs;
#[path = "../keys.rs"]
mod keys;
#[path = "../mark.rs"]
mod mark;
#[path = "../overlay.rs"]
mod overlay;
#[path = "../player.rs"]
mod player;
#[path = "../popup.rs"]
mod popup;
#[path = "../settings.rs"]
mod settings;
#[path = "../translator.rs"]
mod translator;
#[path = "../unpack.rs"]
mod unpack;
#[path = "../update.rs"]
mod update;
#[path = "../words.rs"]
mod words;
#[path = "../worker.rs"]
mod worker;

use std::sync::atomic::Ordering::{Relaxed, SeqCst};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dictagram::asr;
use dictagram::download;
use dictagram::platform::x11::{Desktop, ESCAPE, RIGHT_CTRL};

use worker::{Cmd, Shared};

/// A press shorter than this starts hands-free dictation; a longer one ends on release.
const TAP: Duration = Duration::from_millis(350);
/// How long a message stays on the panel.
const SAID: Duration = Duration::from_millis(2500);

/// One dictation, from the key press until its words are typed.
struct Take {
    id: u64,
    mic: Option<audio::Mic>,
    born: Instant,
    /// When the talk key went down, while that press is still the one that started this.
    held: Option<Instant>,
    /// When speaking ended.
    ended: Option<Instant>,
}

fn start(id: u64, cfg: &config::Config, shared: &Mutex<Shared>, tx: &Sender<Cmd>) -> Result<Take, String> {
    {
        let mut s = shared.lock().unwrap();
        s.words.clear();
        s.lang.clear();
        s.error.clear();
        (s.sure, s.polishing, s.words_of) = (false, false, id);
    }
    let forced = (!cfg.lang.is_empty()).then(|| cfg.lang.clone());
    let _ = tx.send(Cmd::Start { id, forced, mixed: cfg.mixed, paragraphs: cfg.paragraphs, words: config::phrases(), langs: cfg.usable() });
    let mic = audio::start(tx.clone(), &cfg.mic)?;
    Ok(Take { id, mic: Some(mic), born: Instant::now(), held: Some(Instant::now()), ended: None })
}

fn finish(take: &mut Take, tx: &Sender<Cmd>) {
    take.held = None;
    take.ended = Some(Instant::now());
    let (mic, tx, id) = (take.mic.take(), tx.clone(), take.id);
    // closing waits for the last words, so the panel keeps moving meanwhile
    std::thread::spawn(move || {
        drop(mic);
        let _ = tx.send(Cmd::Stop(id));
    });
}

fn view(take: Option<&Take>, message: &str, cfg: &config::Config, shared: &Mutex<Shared>, spoken_commands: &asr::Spoken) -> overlay::View {
    let (words, lang) = match take {
        Some(t) => {
            let s = shared.lock().unwrap();
            if s.words_of == t.id { (s.words.clone(), s.lang.clone()) } else { Default::default() }
        }
        None => Default::default(),
    };
    let live = if cfg.voice_commands && cfg.live_commands { asr::live(&words, cfg.latin_digits, spoken_commands) } else { asr::Live { words, ..Default::default() } };
    let age = take.map_or(1.0, |t| t.born.elapsed().as_secs_f32());
    let ended = take.and_then(|t| t.ended);
    let spoken = take.map_or(Duration::ZERO, |t| ended.unwrap_or_else(Instant::now) - t.born);
    overlay::View {
        language: if lang.is_empty() { "Detecting\u{2026}".into() } else { asr::language_name(&lang).into() },
        was: String::new(),
        swap: 1.0,
        age,
        copied: false,
        words: live.words,
        ms: spoken.as_millis(),
        level: f32::from_bits(audio::LEVEL.load(Relaxed)),
        paused: false,
        finishing: ended.is_some(),
        polishing: false,
        clock: ended.map_or(age, |e| e.elapsed().as_secs_f32()),
        message: message.into(),
        into: String::new(),
        translated: String::new(),
        update: false,
        made: live.made,
        commands: live.commands,
    }
}

fn run() -> Result<(), String> {
    let mut desk = Desktop::open()?;
    let talk = desk.keycode(RIGHT_CTRL).ok_or("This keyboard has no Right Ctrl")?;
    let escape = desk.keycode(ESCAPE);
    let cfg = config::Config::load();
    overlay::look(&cfg.panel_style, cfg.panel_top, cfg.motion);
    let spoken_commands = asr::Spoken::new(&cfg.command_langs());
    let shared = Arc::new(Mutex::new(Shared::default()));
    let tx = worker::spawn(shared.clone(), || {});
    let mut painter = canvas::Painter::new();
    let scale = desk.scale();
    let (mut take, mut message) = (None::<Take>, None::<(String, Instant)>);
    // the talk key is down; the panel is on screen
    let (mut down, mut shown, mut id) = (false, false, 0);
    eprintln!("Ready: tap or hold Right Ctrl to dictate, Escape to cancel.");
    loop {
        while let Some((code, pressed)) = desk.key()? {
            if code == talk && pressed && !down {
                down = true;
                match &mut take {
                    None => {
                        id += 1;
                        message = None;
                        match start(id, &cfg, &shared, &tx) {
                            Ok(t) => take = Some(t),
                            Err(e) => message = Some((e, Instant::now())),
                        }
                    }
                    Some(t) if t.ended.is_none() => finish(t, &tx),
                    Some(_) => {}
                }
            } else if code == talk && !pressed {
                down = false;
                if let Some(t) = take.as_mut()
                    && let Some(since) = t.held.take()
                    && since.elapsed() >= TAP
                {
                    finish(t, &tx);
                }
            } else if code != talk && pressed && take.as_ref().is_some_and(|t| t.ended.is_none()) && (Some(code) == escape || down) {
                // Escape, or the talk key used as Ctrl for a shortcut: nothing is typed
                worker::CANCELLED.store(id, SeqCst);
                let _ = tx.send(Cmd::Cancel);
                let mic = take.take().and_then(|mut t| t.mic.take());
                std::thread::spawn(move || drop(mic));
            }
        }
        let (result, error) = {
            let mut s = shared.lock().unwrap();
            let at = s.results.iter().position(|r| Some(r.0) == take.as_ref().map(|t| t.id));
            (at.map(|i| s.results.remove(i)), std::mem::take(&mut s.error))
        };
        if !error.is_empty() {
            eprintln!("{error}");
            message = Some((error, Instant::now()));
            take = None;
        }
        if let Some((_, text, ..)) = result {
            take = None;
            if !text.trim().is_empty() {
                // a translation comes back already tidied
                let text = if cfg.translate_to.is_empty() { asr::tidy(&text, cfg.no_period, cfg.latin_digits, cfg.voice_commands.then_some(&spoken_commands)) } else { text };
                // a sentence that follows the last one gets a space, as on Windows
                let text = if desk.follows_on() && text.starts_with(char::is_alphanumeric) { format!(" {text}") } else { text };
                match desk.paste(&text) {
                    Ok(()) => eprintln!("typed {} characters", text.chars().count()),
                    Err(e) => message = Some((e, Instant::now())),
                }
            }
        }
        let said = message.as_ref().filter(|m| m.1.elapsed() < SAID).map_or("", |m| &m.0);
        if take.is_some() || !said.is_empty() {
            let (pix, _) = overlay::draw(&mut painter, &view(take.as_ref(), said, &cfg, &shared, &spoken_commands), scale, None);
            let (left, top, width, height) = desk.work_area();
            let x = left + (width - pix.width() as i32) / 2;
            let y = if cfg.panel_top { top + ((8.0 - overlay::empty_above()) * scale) as i32 } else { top + height - pix.height() as i32 };
            desk.show(pix.data(), pix.width(), pix.height(), x, y)?;
            shown = true;
        } else if shown {
            desk.hide();
            shown = false;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
