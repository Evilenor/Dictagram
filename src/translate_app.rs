//! What the Translate page does: typing, pasting, choosing languages, fetching what is missing and
//! asking the translator thread.
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use dictagram::asr::language_name;
use dictagram::translate as tr;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, KillTimer, SetTimer};

use crate::edit;
use crate::settings::translate_ui::{ARM_LANG, EDITING, TrLang, View};
use crate::settings::{self, Item, State, Tab};
use crate::{After, App, COMMON, EVERY, Menu, downloads, popup, sys, translator};

/// The page's timer: it watches the box being typed in.
pub const TICK: usize = 9;
const FROM: u32 = 50_000;
const TO: u32 = 51_000;
const INTO: u32 = 52_000;
/// "All languages…" in each of those lists.
const ALL: u32 = 999;

/// Stands for the page's own box where the editor wants a file.
pub fn marker() -> PathBuf {
    PathBuf::from("dictagram:translate")
}

impl App {
    fn to_code(&self) -> &'static str {
        tr::known(&self.cfg.tab_to).unwrap_or("en")
    }

    /// What is translated from: the choice, else what the text is in, else the language you speak.
    fn from_code(&self) -> &'static str {
        if let Some(code) = tr::known(&self.cfg.tab_from) {
            return code;
        }
        if !self.desk.text.trim().is_empty() {
            return tr::guess(&self.desk.text);
        }
        self.spoken().into_iter().find(|c| *c != self.to_code()).unwrap_or(if self.to_code() == "en" { "fa" } else { "en" })
    }

    /// The languages of this pair that are not on the PC.
    fn desk_missing(&self) -> Vec<&'static str> {
        let (dir, from, to) = (tr::dir(), self.from_code(), self.to_code());
        if from == to {
            return Vec::new();
        }
        [from, to].into_iter().filter(|c| !tr::has(&dir, c)).collect()
    }

    fn translation_rows(&self) -> Vec<TrLang> {
        let here: Vec<&str> = self.installed_translations().iter().map(|l| l.0).collect();
        let keys = sys::keyboard_languages();
        // one look at the folder: a file kept half done shows as Resume
        let files: std::collections::HashMap<String, u64> = std::fs::read_dir(tr::dir())
            .map(|d| d.filter_map(|e| e.ok()).filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok()?.len()))).collect())
            .unwrap_or_default();
        let board = self.board.lock().unwrap();
        let mut list: Vec<TrLang> = tr::languages().map(|code| {
            let parts = tr::parts(code);
            let own = || parts.iter().filter(|p| p.0 != tr::ENGINE);
            let running = downloads::translation_key(code).and_then(|k| board.get(k));
            let state = match running {
                _ if here.contains(&code) => State::Installed,
                Some(t) => t.state(),
                None => match own().filter_map(|p| files.get(p.0).or_else(|| files.get(&format!("{}.gz.part", p.0)))).sum::<u64>() {
                    0 => State::Missing,
                    kept => State::Partial(kept),
                },
            };
            let bytes = own().map(|p| p.1 as u64).sum();
            let used = tr::known(&self.cfg.translate_to) == Some(code);
            TrLang { code, name: language_name(code).to_string(), bytes, mine: code == "en" || keys.contains(&code), used, state }
        }).collect();
        list.sort_by(|a, b| a.name.cmp(&b.name));
        list
    }

    fn installed_translations(&self) -> Vec<(&'static str, String, u64)> {
        let mut kept = self.translations.borrow_mut();
        match kept.as_ref() {
            Some((read, list)) if read.elapsed() < Duration::from_millis(700) => list.clone(),
            _ => {
                let list: Vec<_> = tr::installed(&tr::dir()).into_iter().map(|c| (c, language_name(c).to_string(), tr::parts(c).iter().map(|p| p.1 as u64).sum())).collect();
                *kept = Some((Instant::now(), list.clone()));
                list
            }
        }
    }

    pub(super) fn desk_view(&self) -> View {
        let missing = self.desk_missing();
        let need = (!missing.is_empty()).then(|| {
            let (dir, board) = (tr::dir(), self.board.lock().unwrap());
            // the shared part is counted once for both
            let files: std::collections::BTreeMap<&str, u64> = missing.iter().flat_map(|c| tr::lacking(&dir, c)).map(|p| (p.0, p.1 as u64)).collect();
            let (mut done, mut total, mut failed, mut going) = (0, 0, String::new(), false);
            for c in &missing {
                match downloads::translation_key(c).and_then(|k| board.get(k)) {
                    Some(t) => match &t.phase {
                        downloads::Phase::Failed(e) => failed = e.clone(),
                        _ => (done, total, going) = (done + t.done, total + t.total, true),
                    },
                    None => {}
                }
            }
            let what = format!("{} \u{2192} {}", language_name(self.from_code()), language_name(self.to_code()));
            (what, files.values().sum(), going.then(|| (done * 100 / total.max(1)).min(99) as u32), failed)
        });
        let from_name = match tr::known(&self.cfg.tab_from) {
            Some(code) => language_name(code).to_string(),
            None if self.desk.text.trim().is_empty() => "Auto-Detect".into(),
            None => format!("Auto: {}", language_name(tr::guess(&self.desk.text))),
        };
        View {
            from_name,
            to: self.to_code(),
            to_name: language_name(self.to_code()).to_string(),
            desk: self.desk.clone(),
            tone: self.cfg.translate_tone.clone(),
            speaker: self.cfg.translate_speaker.clone(),
            listener: self.cfg.translate_listener.clone(),
            variant: self.cfg.translate_variant.clone(),
            live_into: if self.cfg.translate_to.is_empty() { "Off".into() } else { language_name(&self.cfg.translate_to).to_string() },
            live: self.cfg.translate_live,
            clip: sys::clip_name(self.cfg.clip_mods, self.cfg.clip_vk),
            capturing_clip: self.capturing_clip,
            need,
            installed: self.installed_translations(),
            list: if self.tab == Tab::Languages { self.translation_rows() } else { Vec::new() },
        }
    }

    /// The text or a choice changed: translate once the typing rests.
    pub(crate) fn desk_changed(&mut self) {
        (self.desk.typed, self.desk.stage, self.desk.quiet) = (Some(Instant::now()), 1, false);
        unsafe { SetTimer(self.page, TICK, 120, None) };
    }

    fn desk_set(&mut self, text: String) {
        self.desk.text = text.chars().take(20_000).collect();
        if self.desk.text.trim().is_empty() {
            (self.desk.out, self.desk.error, self.desk.busy) = Default::default();
            self.desk.id += 1;
            self.desk.stage = 0;
            return;
        }
        self.desk_changed();
    }

    fn desk_ask(&mut self, careful: bool) {
        self.desk.id += 1;
        self.desk.quiet &= careful;
        (self.desk.busy, self.desk.waiting) = (false, false);
        if self.desk.text.trim().is_empty() {
            (self.desk.out, self.desk.error) = Default::default();
            return;
        }
        let (from, to) = (self.from_code(), self.to_code());
        if from == to {
            self.desk.out.clear();
            self.desk.error = format!("This is already {}. Choose another language above.", language_name(to));
            return;
        }
        self.desk.error.clear();
        if !self.desk_missing().is_empty() {
            self.desk.out.clear();
            self.desk.waiting = true;
            return;
        }
        let how = crate::worker::how(&self.cfg, if careful { "best" } else { "balanced" });
        let to = tr::localized(to, &self.cfg.translate_variant).to_string();
        // left to the letters, each line may be in a language of its own
        let from = tr::known(&self.cfg.tab_from);
        self.desk.busy = translator::ask(translator::Ask::Page { id: self.desk.id, from, to, text: self.desk.text.clone(), how });
    }

    /// Every little while, as long as something is typed or due.
    pub(super) fn desk_tick(&mut self) {
        let open = edit::file() == Some(marker());
        if open && let Some(now) = edit::full().filter(|t| *t != self.desk.text) {
            self.desk_set(now);
            self.refresh();
        }
        if let Some(at) = self.desk.typed {
            let quiet = at.elapsed();
            if self.desk.stage == 1 && quiet >= Duration::from_millis(450) {
                // a long text takes a while each time: once is enough
                self.desk.stage = if self.desk.text.chars().count() > 1500 { 0 } else { 2 };
                self.desk_ask(false);
                self.refresh();
            } else if self.desk.stage == 2 && quiet >= Duration::from_millis(1800) && !self.desk.busy {
                self.desk.stage = 0;
                if self.desk.error.is_empty() && !self.desk.waiting {
                    self.desk.quiet = true;
                    self.desk_ask(true);
                    self.refresh();
                }
            }
        }
        if !open && self.desk.stage == 0 {
            unsafe { KillTimer(self.page, TICK) };
        }
    }

    /// An answer of the translator thread.
    pub(crate) fn desk_answer(&mut self, id: u64, out: Result<String, String>, done: bool) {
        if id != self.desk.id {
            return;
        }
        match out {
            // the careful pass replaces a whole translation only when it is whole itself
            Ok(_) if !done && self.desk.quiet => {}
            Ok(text) => (self.desk.out, self.desk.busy) = (text, !done),
            Err(e) => (self.desk.error, self.desk.busy) = (e, false),
        }
        self.refresh();
    }

    /// What was being waited for has arrived.
    pub(crate) fn desk_arrived(&mut self) {
        if self.desk.waiting && self.desk_missing().is_empty() {
            self.desk.waiting = false;
            self.desk_changed();
        }
    }

    /// The box on the input card, where typing, selecting and right-to-left text work as anywhere.
    fn desk_open_box(&mut self) {
        self.paint_page();
        let area = |a: &App| a.page_hits.iter().find(|h| h.1 == Item::TrInput).map(|h| h.0);
        let Some(mut a) = area(self) else { return };
        let top = 66.0 * self.s;
        if a[1] < top {
            self.scroll = (self.scroll - (top - a[1])).max(0.0);
            self.paint_page();
            let Some(now) = area(self) else { return };
            a = now;
        }
        let rtl = if self.desk.text.is_empty() { matches!(self.from_code(), "fa" | "ar" | "he" | "ur" | "ps") } else { dictagram::subs::rtl(&self.desk.text) };
        EDITING.store(true, Relaxed);
        self.paint_page();
        let mut field = edit::open_area(self.page, &self.desk.text, a, self.s, rtl);
        field.of = marker();
        edit::put(field);
        unsafe { SetTimer(self.page, TICK, 120, None) };
    }

    /// The box was closed; `text` is what it held.
    pub(super) fn desk_box_done(&mut self, what: usize, text: String) {
        EDITING.store(false, Relaxed);
        if text != self.desk.text {
            self.desk_set(text);
        }
        // Ctrl + Enter: the careful translation at once
        if what == edit::NOW {
            (self.desk.stage, self.desk.quiet) = (0, false);
            self.desk_ask(true);
        }
        self.refresh();
    }

    pub(super) fn desk_click(&mut self, item: Item) -> Option<After> {
        match item {
            Item::TrInput => self.desk_open_box(),
            Item::TrFrom | Item::TrTo | Item::LiveInto | Item::FileInto => {
                let toggled = self.menu_from == Some(item) && self.menu_closed.is_some_and(|t| t.elapsed() < Duration::from_millis(250));
                if !toggled {
                    EVERY.store(false, Relaxed);
                    let mut at = POINT { x: 0, y: 0 };
                    unsafe { GetCursorPos(&mut at) };
                    let menu = match item {
                        Item::TrFrom => Menu::From,
                        Item::TrTo => Menu::To,
                        Item::FileInto => Menu::Into,
                        _ => Menu::Translate,
                    };
                    self.open_menu(menu, at.x, at.y);
                    self.menu_from = Some(item);
                }
            }
            Item::TrSwap => {
                let (from, to) = (self.from_code(), self.to_code());
                if from != to {
                    (self.cfg.tab_from, self.cfg.tab_to) = (to.into(), from.into());
                    let back = std::mem::take(&mut self.desk.out);
                    if back.is_empty() { self.desk_changed() } else { self.desk_set(back) }
                }
            }
            Item::TrPaste => match sys::clipboard_text(self.page).filter(|t| !t.trim().is_empty()) {
                Some(text) => {
                    (self.desk.out, self.desk.error) = Default::default();
                    self.desk_set(text.replace('\r', "").trim().to_string());
                }
                None => self.status = "There is no text on the clipboard.".into(),
            },
            Item::TrClear => self.desk_set(String::new()),
            Item::TrCopy => {
                if sys::deliver(self.main, &self.desk.out, false, false) {
                    self.status = "Copied the translation.".into();
                }
            }
            Item::TrFile => return Some(After::Subtitles),
            Item::TrGet => {
                let missing = self.desk_missing();
                self.desk.waiting = true;
                self.fetch_translation(&missing);
            }
            Item::TrRemove(code, row) => {
                if super::confirmed(ARM_LANG - row) {
                    self.remove_translation(code);
                }
            }
            Item::TrFetch(code) => self.fetch_translation(&[code]),
            Item::TrPause(code) => {
                if let Some(key) = downloads::translation_key(code) {
                    downloads::pause(&self.board, key);
                }
            }
            Item::TrStop(code) => {
                if let Some(key) = downloads::translation_key(code) {
                    downloads::cancel(&self.board, key);
                }
            }
            Item::TrUse(code) => self.cfg.translate_to = if tr::known(&self.cfg.translate_to) == Some(code) { String::new() } else { code.into() },
            Item::TrMore => {
                settings::translate_ui::MORE.fetch_xor(true, Relaxed);
            }
            Item::LangKind(on) => {
                settings::translate_ui::TRANSLATION.store(on, Relaxed);
                (self.tab, self.scroll) = (Tab::Languages, 0.0);
                self.query.clear();
            }
            Item::Tone(v) => {
                self.cfg.translate_tone = v.into();
                self.desk_changed();
            }
            Item::Speaker(v) => {
                self.cfg.translate_speaker = v.into();
                self.desk_changed();
            }
            Item::Listener(v) => {
                self.cfg.translate_listener = v.into();
                self.desk_changed();
            }
            Item::Variant(v) => {
                self.cfg.translate_variant = v.into();
                self.desk_changed();
            }
            Item::ClipKey(vk) => {
                (self.cfg.clip_vk, self.cfg.clip_mods) = (vk, 0);
                self.cfg.save();
                if !self.bind_clip() {
                    self.status = "Another program already uses that combination.".into();
                }
            }
            Item::ClipCapture => self.capturing_clip = true,
            _ => {}
        }
        None
    }

    fn remove_translation(&mut self, code: &'static str) {
        // let go of the models first, so nothing is read from a file that is being deleted
        translator::ask(translator::Ask::Unload);
        match tr::remove(&tr::dir(), code) {
            Ok(()) => self.status = format!("Deleted the {} translation.", language_name(code)),
            Err(e) => self.status = e,
        }
        // nothing may stay set to a language that is gone
        if tr::known(&self.cfg.translate_to) == Some(code) {
            self.cfg.translate_to.clear();
        }
        if tr::known(&self.cfg.file_into) == Some(code) {
            self.cfg.file_into.clear();
        }
        self.translations.borrow_mut().take();
    }

    /// The lists of languages for the page and for files: what is here first, then the common
    /// ones, then on request all 82.
    pub(crate) fn pick_entries(&self, kind: Menu) -> Vec<popup::Entry> {
        let (base, head, chosen) = match kind {
            Menu::From => (FROM, "Translate from", tr::known(&self.cfg.tab_from)),
            Menu::To => (TO, "Translate to", Some(self.to_code())),
            _ => (INTO, "Also write it in", tr::known(&self.cfg.file_into)),
        };
        let (dir, every) = (tr::dir(), EVERY.load(Relaxed));
        let board = self.board.lock().unwrap();
        let mut list = vec![popup::header(head)];
        match kind {
            Menu::From => list.push(popup::entry(FROM, "Auto-Detect", chosen.is_none())),
            Menu::Into => list.push(popup::entry(INTO, "Off", chosen.is_none())),
            _ => {}
        }
        let all: Vec<&'static str> = tr::languages().collect();
        for ready in [true, false] {
            for (i, code) in all.iter().copied().enumerate() {
                if tr::has(&dir, code) != ready || !(ready || every || chosen == Some(code) || COMMON.contains(&code)) {
                    continue;
                }
                let mut e = popup::entry(base + 1 + i as u32, language_name(code), chosen == Some(code));
                if !ready {
                    e.tag = match downloads::translation_key(code).and_then(|k| board.get(k)) {
                        Some(t) => format!("{}%", t.done * 100 / t.total.max(1)),
                        None => format!("\u{2193} {} MB", tr::lacking(&dir, code).iter().map(|p| p.1 as u64).sum::<u64>() >> 20),
                    };
                }
                list.push(e);
            }
        }
        if !every {
            list.push(popup::entry(base + ALL, "All languages\u{2026}", false));
        }
        list
    }

    /// A choice from one of those lists.
    pub(crate) fn pick_language(&mut self, id: u32) {
        let base = id / 1000 * 1000;
        if id - base == ALL {
            EVERY.store(true, Relaxed);
            let (x, y) = self.menu_at;
            let (kind, from) = (self.menu_kind, self.menu_from);
            self.open_menu(kind, x, y);
            self.menu_from = from;
            return;
        }
        let code = (id - base).checked_sub(1).and_then(|i| tr::languages().nth(i as usize));
        match base {
            FROM => {
                self.cfg.tab_from = code.unwrap_or("").into();
                self.desk_changed();
            }
            TO => {
                if let Some(code) = code {
                    self.cfg.tab_to = code.into();
                    self.desk_changed();
                }
            }
            INTO => {
                self.cfg.file_into = code.unwrap_or("").into();
                // the written language of the recording has to be here too
                if let Some(code) = code {
                    let mut wanted = self.spoken();
                    wanted.push(code);
                    self.fetch_translation(&wanted);
                }
            }
            _ => {}
        }
        self.cfg.save();
        self.refresh();
    }

    /// Files chosen for translation from this page go to Transcribe, set to the page's language.
    pub(crate) fn translate_files(&mut self, paths: Vec<PathBuf>) {
        if self.cfg.file_into.is_empty() {
            self.cfg.file_into = self.to_code().into();
            self.cfg.save();
        }
        let mut wanted = self.spoken();
        wanted.push(tr::known(&self.cfg.file_into).unwrap_or("en"));
        self.fetch_translation(&wanted);
        self.stage(paths);
        settings::EDITING.store(usize::MAX, Relaxed);
        self.scroll = 0.0;
    }

    /// Whether dropped files are only words to translate.
    pub(super) fn are_texts(&self, paths: &[PathBuf]) -> bool {
        self.tab == Tab::Translate && !paths.is_empty() && paths.iter().all(|p| p.extension().is_some_and(|x| tr::TEXTS.contains(&x.to_string_lossy().to_ascii_lowercase().as_str())))
    }
}
