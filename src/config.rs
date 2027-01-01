//! The settings, the words file and the notes beside them: the same on every system.
use std::path::PathBuf;

use dictagram::platform::keyboard_languages;

use crate::keys::*;

/// The Windows virtual keys and modifier bits the settings file is written in.
const HOLD_CTRL: u32 = 2;
const HOLD_SHIFT: u32 = 4;
const KEY_ESCAPE: u32 = 0x1B;
const KEY_SPACE: u32 = 0x20;

#[derive(Clone)]
pub struct Config {
    /// The added font's folder; empty for the carried ones. `font_all`: the whole window too.
    pub font: String,
    pub font_all: bool,
    /// Empty: detect automatically.
    pub lang: String,
    pub mixed: bool,
    pub paragraphs: bool,
    pub paste: bool,
    pub enter: bool,
    /// Put the cursor in a text box when it is not in one, and which box to take.
    pub find_box: bool,
    pub largest_box: bool,
    /// Say how to get the words back when they may not have landed.
    pub paste_note: bool,
    pub autostart: bool,
    /// Look for new versions and download them; installing is still asked.
    pub auto_update: bool,
    /// Seconds of silence that end hands-free dictation; 0 keeps listening.
    pub auto_stop: u32,
    /// Microphone by name; empty: the Windows default.
    pub mic: String,
    /// Keep dictated text on this PC, so none is lost.
    pub history: bool,
    /// Subtitle style for files: standard, short or words.
    pub subtitles: String,
    pub file_langs: String,
    /// Languages put away: never picked unless chosen by hand.
    pub archived: String,
    pub formats: String,
    /// The key combination above also starts and finishes.
    /// The key to talk with: rctrl, ralt, caps, off, or "vk:" and a virtual key number.
    pub talk_key: String,
    /// What that key does: one of `TALK_MODES`.
    pub talk_mode: String,
    /// Size of the dictation panel: small, normal or large.
    pub panel: String,
    /// A soft tick when listening starts and ends.
    pub sounds: bool,
    /// Leave out the full stop at the end of what is pasted.
    pub no_period: bool,
    /// Write numbers as 0-9 whatever the language.
    pub latin_digits: bool,
    /// Say "comma" or "new line" and get the mark, not the words.
    pub voice_commands: bool,
    /// Carry those out in the panel too, while still speaking.
    pub live_commands: bool,
    /// Whose commands "What you can say" lists; empty: picked automatically.
    pub say_lang: String,
    /// Off: connected agents are offered no tools and nothing is loaded.
    pub agent_server: bool,
    /// Seconds the models stay in memory when unused; 0 keeps them.
    pub keep_ready: u32,
    /// Folder for subtitles; empty: next to each file.
    pub out_dir: String,
    /// What the panel shows: "live", "voice" (no words) or "off".
    pub panel_style: String,
    /// The panel sits at the top of the screen instead of the bottom.
    pub panel_top: bool,
    /// The panel, the menus and the pages move; off keeps them still.
    pub motion: bool,
    /// The key that throws a dictation away (0: none), with its modifiers.
    pub cancel_vk: u32,
    /// Pastes the last dictation again; 0 is off. `AGAIN_ARROW` without modifiers: Right Ctrl + ←.
    pub again_vk: u32,
    pub again_mods: u32,
    pub cancel_mods: u32,
    /// The speakers are silent while you speak.
    pub mute: bool,
    /// How words get in: "ctrl-v", "shift-insert", "ctrl-shift-v" or "type".
    pub paste_way: String,
    /// The clipboard gets back what it held before a paste.
    pub keep_clipboard: bool,
    /// Recordings kept for History; 0 keeps none.
    pub keep_audio: u32,
    /// Language a dictation is translated into before it is pasted; "" is off.
    pub translate_to: String,
    /// "", "informal" or "formal".
    pub translate_tone: String,
    /// Who speaks ("", "female", "male") and who is addressed (also "group").
    pub translate_speaker: String,
    pub translate_listener: String,
    /// The written form, such as "en-GB"; "" is the model's own.
    pub translate_variant: String,
    /// The translation forms under your words while you speak.
    pub translate_live: bool,
    /// The Translate page's two sides ("" from: told by the letters).
    pub tab_from: String,
    pub tab_to: String,
    /// Transcripts are also written in this language; "" is off. `file_both` keeps the original
    /// line under it.
    pub file_into: String,
    pub file_both: bool,
    /// Translates the clipboard; 0 is off. `CLIP_ARROW` without modifiers: Right Ctrl + →.
    pub clip_vk: u32,
    pub clip_mods: u32,
}

/// Whether this launch follows an update, and the version you came from while its news is unread.
/// Updates nobody looked at add up, so a long jump lists everything in between.
pub fn versions_seen(now: &str, used_before: bool) -> (bool, String) {
    let dir = data_dir();
    let read = |f: &str| std::fs::read_to_string(dir.join(f)).unwrap_or_default().trim().to_string();
    let (mut before, unread) = (read("version.txt"), read("news.txt"));
    let _ = std::fs::write(dir.join("version.txt"), now);
    // before 0.1.5 the version was not written down
    if before.is_empty() {
        before = if used_before { "0.1.4" } else { now }.into();
    }
    let updated = crate::update::newer(now, &before);
    let since = if unread.is_empty() { before } else { unread };
    let _ = std::fs::write(dir.join("news.txt"), &since);
    (updated, since)
}

pub fn news_read(now: &str) {
    let _ = std::fs::write(data_dir().join("news.txt"), now);
}

pub fn data_dir() -> PathBuf {
    let d = dictagram::data_dir();
    let _ = std::fs::create_dir_all(&d);
    d
}

impl Config {
    /// As installed: Right Ctrl.
    pub fn new() -> Config {
        Config { font: String::new(), font_all: false, lang: String::new(), mixed: true, paragraphs: true, paste: true, enter: false, find_box: true, largest_box: false, paste_note: true, autostart: false, auto_update: true, auto_stop: 0, mic: String::new(), history: true, subtitles: String::new(), file_langs: String::new(), archived: String::new(), formats: "srt".into(), talk_key: "rctrl".into(), talk_mode: "tap-hold".into(), panel: "normal".into(), sounds: false, no_period: false, latin_digits: false, voice_commands: true, live_commands: true, say_lang: String::new(), agent_server: true, keep_ready: 30, out_dir: String::new(), panel_style: "live".into(), panel_top: false, motion: true, cancel_vk: KEY_ESCAPE, cancel_mods: 0, mute: true, paste_way: "ctrl-v".into(), keep_clipboard: false, keep_audio: 5, translate_to: String::new(), translate_tone: String::new(), again_vk: AGAIN_ARROW, again_mods: 0, translate_speaker: String::new(), translate_listener: String::new(), translate_variant: String::new(), translate_live: true, tab_from: String::new(), tab_to: "en".into(), file_into: String::new(), file_both: false, clip_vk: CLIP_ARROW, clip_mods: 0 }
    }

    pub fn load() -> Config {
        Config::read(&std::fs::read_to_string(data_dir().join("settings.txt")).unwrap_or_default())
    }

    pub(crate) fn read(text: &str) -> Config {
        let mut c = Config::new();
        // 0.1.5 wrote "mute=false" for everyone who never chose it; that is turned on once
        let mut chosen = false;
        // up to 0.1.7 "voice_commands=false" was written for everyone: both are turned on once
        let mut voiced = false;
        let mut old = (HOLD_CTRL | HOLD_SHIFT, KEY_SPACE);
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k {
                "mods" => old.0 = v.parse().unwrap_or(old.0),
                "vk" => old.1 = v.parse().unwrap_or(old.1),
                "lang" => c.lang = v.to_string(),
                "font" => c.font = v.to_string(),
                "font_all" => c.font_all = v == "true",
                "mixed" => c.mixed = v == "true",
                "paragraphs" => c.paragraphs = v == "true",
                "paste" => c.paste = v == "true",
                "enter" => c.enter = v == "true",
                "find_box" => c.find_box = v == "true",
                "largest_box" => c.largest_box = v == "true",
                "paste_note" => c.paste_note = v == "true",
                "autostart" => c.autostart = v == "true",
                "auto_update" => c.auto_update = v == "true",
                "auto_stop" => c.auto_stop = v.parse().unwrap_or(0),
                "mic" => c.mic = v.to_string(),
                "history" => c.history = v == "true",
                "subtitles" => c.subtitles = v.to_string(),
            "file_langs" => c.file_langs = v.to_string(),
            "archived" => c.archived = v.to_string(),
            "formats" => c.formats = v.to_string(),
                "talk_key" => c.talk_key = v.to_string(),
                "talk_mode" if TALK_MODES.contains(&v) => c.talk_mode = v.to_string(),
                "panel" => c.panel = v.to_string(),
                "sounds" => c.sounds = v == "true",
                "no_period" => c.no_period = v == "true",
                "latin_digits" => c.latin_digits = v == "true",
                "voice_commands" => c.voice_commands = v == "true",
                    "live_commands" => c.live_commands = v == "true",
                "say_lang" => c.say_lang = v.to_string(),
                "agent_server" => c.agent_server = v != "false",
                "keep_ready" => c.keep_ready = v.parse().unwrap_or(c.keep_ready),
                "out_dir" => c.out_dir = v.to_string(),
                "panel_style" if PANEL_STYLES.contains(&v) => c.panel_style = v.to_string(),
                "panel_top" => c.panel_top = v == "true",
                "motion" => c.motion = v == "true",
                "paste_again_vk" => c.again_vk = v.parse().unwrap_or(c.again_vk),
                "paste_again_mods" => c.again_mods = v.parse().unwrap_or(c.again_mods),
                "cancel_vk" => c.cancel_vk = v.parse().unwrap_or(c.cancel_vk),
                "cancel_mods" => c.cancel_mods = v.parse().unwrap_or(0),
                "mute" => c.mute = v == "true",
                "mute_set" => chosen = true,
                "voice_set" => voiced = true,
                "paste_way" if PASTE_WAYS.contains(&v) => c.paste_way = v.to_string(),
                "keep_clipboard" => c.keep_clipboard = v == "true",
                "keep_audio" => c.keep_audio = v.parse().unwrap_or(c.keep_audio),
                "translate_to" => c.translate_to = v.to_string(),
                "translate_tone" => c.translate_tone = v.to_string(),
                "translate_speaker" => c.translate_speaker = v.to_string(),
                "translate_listener" => c.translate_listener = v.to_string(),
                "translate_variant" => c.translate_variant = v.to_string(),
                "translate_live" => c.translate_live = v != "false",
                "tab_from" => c.tab_from = v.to_string(),
                "tab_to" if !v.is_empty() => c.tab_to = v.to_string(),
                "file_into" => c.file_into = v.to_string(),
                "file_both" => c.file_both = v == "true",
                "clip_vk" => c.clip_vk = v.parse().unwrap_or(c.clip_vk),
                "clip_mods" => c.clip_mods = v.parse().unwrap_or(c.clip_mods),
                _ => {}
            }
        }
        c.mute |= !chosen;
        c.voice_commands |= !voiced;
        c.live_commands |= !voiced;
        // a damaged file must never turn a plain letter into a shortcut for the whole PC
        if c.again_vk != 0 && (c.again_mods, c.again_vk) != (0, AGAIN_ARROW) && !shortcut_fits(c.again_mods, c.again_vk) {
            (c.again_mods, c.again_vk) = (0, AGAIN_ARROW);
        }
        if c.clip_vk != 0 && (c.clip_mods, c.clip_vk) != (0, CLIP_ARROW) && !shortcut_fits(c.clip_mods, c.clip_vk) {
            (c.clip_mods, c.clip_vk) = (0, CLIP_ARROW);
        }
        // up to 0.1.5 a second, press-to-start shortcut existed; with no talk key it was the only way in
        if c.talk_key == "off" {
            let kept = (old.0 < 16 && old.1 < 256).then(|| talk_name(old.1 | old.0 << 16)).flatten();
            match kept {
                Some(name) => (c.talk_key, c.talk_mode) = (name, "tap".into()),
                None => c.talk_key = "rctrl".into(),
            }
        }
        c
    }

    pub fn save(&self) {
        let c = self;
        let text = format!(
            "lang={}\nmixed={}\nparagraphs={}\npaste={}\nenter={}\nautostart={}\nauto_update={}\nauto_stop={}\nmic={}\nhistory={}\nsubtitles={}\narchived={}\nfile_langs={}\nformats={}\ntalk_key={}\ntalk_mode={}\npanel={}\nsounds={}\nno_period={}\nlatin_digits={}\nvoice_commands={}\nagent_server={}\nkeep_ready={}\nfind_box={}\nlargest_box={}\npaste_note={}\nout_dir={}\n",
            c.lang, c.mixed, c.paragraphs, c.paste, c.enter, c.autostart, c.auto_update, c.auto_stop, c.mic, c.history, c.subtitles, c.archived, c.file_langs, c.formats, c.talk_key, c.talk_mode, c.panel, c.sounds, c.no_period, c.latin_digits, c.voice_commands, c.agent_server, c.keep_ready, c.find_box, c.largest_box, c.paste_note, c.out_dir
        );
        let more = format!(
            "panel_style={}\npanel_top={}\nmotion={}\ncancel_vk={}\ncancel_mods={}\nmute={}\npaste_way={}\nkeep_clipboard={}\nkeep_audio={}\npaste_again_vk={}\npaste_again_mods={}\nlive_commands={}\nsay_lang={}\nfont={}\nfont_all={}\nmute_set=1\nvoice_set=1\ntranslate_to={}\ntranslate_tone={}\n",
            c.panel_style, c.panel_top, c.motion, c.cancel_vk, c.cancel_mods, c.mute, c.paste_way, c.keep_clipboard, c.keep_audio, c.again_vk, c.again_mods, c.live_commands, c.say_lang, c.font, c.font_all, c.translate_to, c.translate_tone
        );
        let translation = format!(
            "translate_speaker={}\ntranslate_listener={}\ntranslate_variant={}\ntranslate_live={}\ntab_from={}\ntab_to={}\nfile_into={}\nfile_both={}\nclip_vk={}\nclip_mods={}\n",
            c.translate_speaker, c.translate_listener, c.translate_variant, c.translate_live, c.tab_from, c.tab_to, c.file_into, c.file_both, c.clip_vk, c.clip_mods
        );
        let _ = std::fs::write(data_dir().join("settings.txt"), text + &more + &translation);
    }

    pub fn panel_scale(&self) -> f32 {
        match self.panel.as_str() {
            "small" => 0.85,
            "large" => 1.2,
            _ => 1.0,
        }
    }

}

/// Installed languages, without the Russian and Ukrainian that ride along in the English pack
/// unless this PC has a keyboard for them.
impl Config {
    pub fn parked(&self, code: &str) -> bool {
        self.archived.split(',').any(|c| c == code)
    }

    /// Installed languages that may be picked without being asked for.
    pub fn active(&self) -> Vec<String> {
        let all = languages();
        let on: Vec<String> = all.iter().filter(|c| !self.parked(c)).cloned().collect();
        if on.is_empty() { all } else { on }
    }

    /// Languages whose spoken commands are heard: the one picked, else the active ones, and always
    /// English. The one you have a keyboard for comes last, so it wins a phrase two languages share.
    pub fn command_langs(&self) -> Vec<String> {
        let mut list = if self.lang.is_empty() { self.active() } else { vec![self.lang.clone()] };
        list.retain(|l| l != "en");
        list.push("en".into());
        list.reverse();
        list
    }

    /// The active ones, and the one chosen by hand even if it is archived.
    pub fn usable(&self) -> Vec<String> {
        let mut list = self.active();
        if !self.lang.is_empty() && !list.contains(&self.lang) {
            list.push(self.lang.clone());
        }
        list
    }
}

pub const PANEL_STYLES: [&str; 3] = ["live", "voice", "off"];

pub const PASTE_WAYS: [&str; 4] = ["ctrl-v", "shift-insert", "ctrl-shift-v", "type"];

pub(crate) const WORDS_HELP: &str = "# Dictagram: my words
# One name or term per line: recognition leans toward it (Evilenor, Dictagram, ...).
# Or  heard = written  : whenever the left side comes out, the right side is written instead.
# Lines starting with # are ignored. Saved changes apply to the next dictation.
#
# Examples (remove the # to use them):
# پرزنتیشن = presentation
# آپدیت = update
# گیت هاب = GitHub
";

pub fn words_file() -> PathBuf {
    let f = data_dir().join("words.txt");
    if !f.exists() {
        let _ = std::fs::write(&f, WORDS_HELP.replace('\n', "\r\n"));
    }
    f
}

/// Custom names and jargon, and "heard = written" pairs, from words.txt.
pub fn phrases() -> (Vec<String>, dictagram::asr::Rules) {
    let text = std::fs::read_to_string(data_dir().join("words.txt")).unwrap_or_default();
    let (mut words, mut rules) = (Vec::new(), Vec::new());
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        match line.split_once('=') {
            Some((heard, written)) => rules.extend(dictagram::asr::rule(heard, written)),
            None => words.push(line.to_string()),
        }
    }
    (words, rules)
}

/// The name this copy goes by. A test build keeps to its own, so it never touches yours.
pub const APP: &str = if cfg!(feature = "uitest") { "Dictagram-uitest" } else { "Dictagram" };

#[cfg(feature = "uitest")]
pub fn probe(file: &str, text: &str) {
    if let Some(d) = std::env::var_os("DG_HITS") {
        let _ = std::fs::write(PathBuf::from(d).join(file), text);
    }
}

/// Like probe, but adds to the file: for things that happen more than once.
#[cfg(feature = "uitest")]
pub fn note(file: &str, text: &str) {
    use std::io::Write;
    if let Some(d) = std::env::var_os("DG_HITS") {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(PathBuf::from(d).join(file)) {
            let _ = f.write_all(text.as_bytes());
        }
    }
}

/// What went wrong, in a short file with no dictated words in it.
pub fn trouble(line: &str) {
    use std::io::Write;
    let path = data_dir().join("run.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 64 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = writeln!(file, "{now} {line}");
    }
}

/// Every language of the installed packs: the ones you have a keyboard for first.
pub fn installed() -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(dictagram::models_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".tzf")?.to_string()))
        .flat_map(|n| n.split('-').map(String::from).collect::<Vec<_>>())
        .collect();
    all.sort();
    all.dedup();
    let keys = keyboard_languages();
    // the English layout is usually only the default one, so your other keyboards lead
    all.sort_by_key(|c| if c == "en" { 50 } else { keys.iter().position(|k| *k == c.as_str()).unwrap_or(99) });
    all
}

pub fn languages() -> Vec<String> {
    let keys = keyboard_languages();
    installed().into_iter().filter(|c| !matches!(c.as_str(), "ru" | "uk") || keys.contains(&c.as_str())).collect()
}
