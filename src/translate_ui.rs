//! The Translate page: two languages, what you wrote and what it says in the other one, and the
//! settings that shape every translation.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

use super::*;
use super::models_ui::{Mark, Tile};

/// The edit box is on the input card: the card does not draw its own text then.
pub static EDITING: AtomicBool = AtomicBool::new(false);
/// Less the language's place in the list, while "delete" waits for its second click.
pub const ARM_LANG: usize = usize::MAX - 5000;

/// What the page is working on; it stays while you visit other pages.
/// Languages shows the translation models, not the speech ones.
pub static TRANSLATION: AtomicBool = AtomicBool::new(false);
/// Voice and tone is open.
pub static MORE: AtomicBool = AtomicBool::new(false);

#[derive(Clone)]
pub struct TrLang {
    pub code: &'static str,
    pub name: String,
    pub bytes: u64,
    pub mine: bool,
    pub used: bool,
    pub state: State,
}

#[derive(Clone, Default)]
pub struct Desk {
    pub text: String,
    pub out: String,
    pub error: String,
    pub busy: bool,
    /// The newest request; answers to older ones are dropped.
    pub id: u64,
    /// When the text or a choice last changed.
    pub typed: Option<Instant>,
    /// 0 nothing to ask, 1 a quick translation, 2 the careful one after a longer pause.
    pub stage: u8,
    /// A full translation is shown: the careful pass replaces it only when it is whole.
    pub quiet: bool,
    /// A language is being downloaded for this text.
    pub waiting: bool,
}

/// What the page shows.
#[derive(Clone)]
pub struct View {
    pub from_name: String,
    pub to: &'static str,
    pub to_name: String,
    pub desk: Desk,
    pub tone: String,
    pub speaker: String,
    pub listener: String,
    pub variant: String,
    pub live_into: String,
    pub live: bool,
    pub clip: String,
    pub capturing_clip: bool,
    /// The download this pair still needs: what, how large, how far, and why it failed.
    pub need: Option<(String, u64, Option<u32>, String)>,
    /// Downloaded languages: code, name, bytes.
    pub installed: Vec<(&'static str, String, u64)>,
    /// All of them, filled while Languages shows translation.
    pub list: Vec<TrLang>,
}

const INK: Rgba = [190, 220, 255, 255];
const PAPER: Rgba = [28, 30, 38, 255];

impl Page<'_> {
    pub(super) fn translate_page(&mut self, v: &View) {
        self.pair(v);
        if let Some(need) = &v.need {
            self.need_card(need);
        }
        self.source_card(v);
        self.result_card(v);
        let more = MORE.load(Relaxed);
        let plain = v.tone.is_empty() && v.speaker.is_empty() && v.listener.is_empty();
        let about = if plain { "Automatic. Formal or informal, and who is speaking to whom" } else { "Adjusted to your choices" };
        self.group(vec![row("Voice and tone", about, Right::Value(if more { "Hide" } else { "Change" }.into()), Item::TrMore)]);
        if more {
        let pick = |name: &'static str, value: &'static str, current: &str, item: Item| (name, current == value, item);
        let tones = [("Automatic", ""), ("Informal", "informal"), ("Formal", "formal")].map(|(n, t)| pick(n, t, &v.tone, Item::Tone(t)));
        self.chips("Tone", "How the translation addresses people", &tones);
        let speakers = [("Automatic", ""), ("Woman", "female"), ("Man", "male")].map(|(n, t)| pick(n, t, &v.speaker, Item::Speaker(t)));
        self.chips("Who is speaking", "For languages whose words change with it", &speakers);
        let listeners = [("Automatic", ""), ("Woman", "female"), ("Man", "male"), ("A group", "group")].map(|(n, t)| pick(n, t, &v.listener, Item::Listener(t)));
        self.chips("Speaking to", "Who the words are meant for", &listeners);
        let forms = dictagram::translate::variants(v.to);
        if !forms.is_empty() {
            let chosen = dictagram::translate::localized(v.to, &v.variant);
            let list: Vec<(&str, bool, Item)> = forms.iter().map(|&(code, name)| (name, chosen == code, Item::Variant(code))).collect();
            self.chips("Written form", "Which way of writing to translate into", &list);
        }
        }
        self.title("While you dictate");
        let live_note = if v.live_into == "Off" { "Speak one language, paste another" } else { "The words are translated before they are pasted" };
        self.group(vec![
            row("Translate what I say", live_note, Right::Value(v.live_into.clone()), Item::LiveInto),
            row("Show the translation as you speak", "It forms under your words in the panel", Right::Switch(v.live), Item::TrLive),
        ]);
        let waiting = v.capturing_clip;
        let standard = !waiting && v.clip == crate::keys::clip_name(0, crate::keys::CLIP_ARROW);
        let other = if waiting { "Press\u{2026}" } else if v.clip.is_empty() || standard { "Other\u{2026}" } else { v.clip.as_str() };
        let keys = [("Right Ctrl + \u{2192}", standard, Item::ClipKey(crate::keys::CLIP_ARROW)), (other, waiting || (!v.clip.is_empty() && !standard), Item::ClipCapture), ("Off", !waiting && v.clip.is_empty(), Item::ClipKey(0))];
        let about = if waiting { "Ctrl or Alt with a key, or an F key. Esc leaves it as it was" } else { "Copy any text, press it, then paste the translation" };
        self.chips("Translate the clipboard", about, &keys);
        let here = format!("{} on this PC. Add or remove them in Languages", v.installed.len());
        self.group(vec![row("Translation languages", &here, Right::Value("Manage".into()), Item::LangKind(true))]);
    }

    /// Speech models and translation models, one switch apart.
    pub(super) fn kind_switch(&mut self, translation: bool) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        fill(&mut self.pix, [x, y, w, 46.0 * s], 23.0 * s, CARD);
        let half = (w - 8.0 * s) / 2.0;
        for (i, name) in ["Speech to text", "Translation"].into_iter().enumerate() {
            let a = [x + 4.0 * s + half * i as f32, y + 4.0 * s, half, 38.0 * s];
            let item = Item::LangKind(i == 1);
            if (i == 1) == translation {
                crate::canvas::face(&mut self.pix, a, 19.0 * s, s, 1.0);
            } else if self.hover == Some(item) {
                fill(&mut self.pix, a, 19.0 * s, [255, 255, 255, 20]);
            }
            self.text(name, a[0], a[1] + 9.0 * s, half, 14.0, WHITE, true, Some(Align::Center));
            self.hits.push((a, item));
        }
        self.y += 58.0 * s;
    }

    /// Every translation language: on this PC first, then the keyboards', then the rest.
    pub(super) fn translation_list(&mut self, query: &str, v: &View) {
        let q = query.to_lowercase();
        let row_of = |(i, l): (usize, &TrLang)| {
            let size = mb(l.bytes);
            let note = if l.used { format!("Your dictation is translated into this  \u{b7}  {size}") } else { format!("Ready offline  \u{b7}  {size}") };
            let right = if l.used { Right::Chosen } else { Right::Pill("Translate to") };
            // the same bin as the speech models
            Row { label: l.name.clone(), note, right, item: Some(Item::TrUse(l.code)), extra: Some(("Delete", Item::TrRemove(l.code, i))), badge: Some(l.code) }
        };
        let all = || v.list.iter().enumerate();
        let here = |l: &TrLang| matches!(l.state, State::Installed);
        let tile = |l: &TrLang| {
            let size = mb(l.bytes);
            let (mark, item, cancel, note) = match &l.state {
                State::Loading { queued: true, .. } => (Mark::Busy(0), Item::TrPause(l.code), Some(Item::TrStop(l.code)), "Waiting for its turn".to_string()),
                State::Loading { done, total, .. } => {
                    let pc = (done * 100 / (*total).max(1)).min(99) as u32;
                    (Mark::Busy(pc), Item::TrPause(l.code), Some(Item::TrStop(l.code)), format!("{pc}%  \u{b7}  {} of {}", mb(*done), mb(*total)))
                }
                State::Partial(have) => (Mark::Resume, Item::TrFetch(l.code), Some(Item::TrStop(l.code)), format!("Paused, {} kept", mb(*have))),
                State::Failed(e) => (Mark::Resume, Item::TrFetch(l.code), Some(Item::TrStop(l.code)), e.clone()),
                _ => (Mark::Get, Item::TrFetch(l.code), None, size),
            };
            Tile { code: l.code, name: l.name.clone(), note, mark, item, cancel }
        };
        let found = |l: &TrLang| l.name.to_lowercase().contains(&q) || l.code == q;
        let shown = |l: &TrLang| q.is_empty() || found(l);
        if !v.list.iter().any(shown) {
            self.title("No language by that name");
        }
        let installed: Vec<Row> = all().filter(|(_, l)| here(l) && shown(l)).map(row_of).collect();
        if !installed.is_empty() {
            self.title("On this PC");
            self.group(installed);
        }
        for (title, mine) in [("For your keyboards", true), ("Add a language", false)] {
            let tiles: Vec<Tile> = v.list.iter().filter(|l| !here(l) && l.mine == mine && shown(l)).map(tile).collect();
            if !tiles.is_empty() {
                self.title(title);
                self.grid(None, tiles);
            }
        }
    }

    /// The two languages, with the button that turns them round.
    fn pair(&mut self, v: &View) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let each = (w - 56.0 * s) / 2.0;
        for (label, name, left, item) in [("From", &v.from_name, x, Item::TrFrom), ("To", &v.to_name, x + each + 56.0 * s, Item::TrTo)] {
            let a = [left, y, each, 52.0 * s];
            crate::overlay::slab(&mut self.pix, a, 26.0 * s, [12, 12, 15], true, s);
            if self.hover == Some(item) {
                fill(&mut self.pix, a, 26.0 * s, [255, 255, 255, 20]);
            }
            self.text(label, left + 20.0 * s, y + 7.0 * s, each - 56.0 * s, 11.0, GREY, false, None);
            let name = self.fit(name, each - 56.0 * s, 14.5);
            self.text(&name, left + 20.0 * s, y + 23.0 * s, each - 56.0 * s, 14.5, WHITE, true, None);
            self.p.glyph(&mut self.pix, '\u{E70D}', left + each - 22.0 * s, y + 26.0 * s, 10.0 * s, GREY);
            self.hits.push((a, item));
        }
        let (cx, cy) = (x + each + 28.0 * s, y + 26.0 * s);
        let a = [cx - 20.0 * s, cy - 20.0 * s, 40.0 * s, 40.0 * s];
        crate::canvas::face(&mut self.pix, a, 20.0 * s, s, 1.0);
        if self.hover == Some(Item::TrSwap) {
            fill(&mut self.pix, a, 20.0 * s, [255, 255, 255, 40]);
        }
        self.p.glyph(&mut self.pix, '\u{E8AB}', cx, cy, 15.0 * s, WHITE);
        self.hits.push((a, Item::TrSwap));
        self.y += 62.0 * s;
    }

    fn need_card(&mut self, need: &(String, u64, Option<u32>, String)) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let (what, bytes, percent, failed) = need;
        self.card([x, y, w, 70.0 * s], 18.0);
        let title = self.fit(&format!("{what} is not on this PC yet"), w - 160.0 * s, 14.0);
        self.text(&title, x + 18.0 * s, y + 13.0 * s, w - 160.0 * s, 14.0, WHITE, true, None);
        let note = if failed.is_empty() { format!("{}, downloaded once, then it works offline", mb(*bytes)) } else { failed.clone() };
        let note = self.fit(&note, w - 160.0 * s, 12.0);
        self.text(&note, x + 18.0 * s, y + 38.0 * s, w - 160.0 * s, 12.0, if failed.is_empty() { GREY } else { RED }, false, None);
        let a = [x + w - 128.0 * s, y + 19.0 * s, 110.0 * s, 32.0 * s];
        match percent {
            Some(pc) => {
                fill(&mut self.pix, a, 16.0 * s, [255, 255, 255, 36]);
                fill(&mut self.pix, [a[0], a[1], (a[2] * *pc as f32 / 100.0).max(32.0 * s), a[3]], 16.0 * s, [65, 156, 255, 190]);
                self.text(&format!("{pc}%"), a[0], a[1] + 6.0 * s, a[2], 13.0, WHITE, true, Some(Align::Center));
            }
            None => {
                crate::canvas::face(&mut self.pix, a, 16.0 * s, s, 1.0);
                if self.hover == Some(Item::TrGet) {
                    fill(&mut self.pix, a, 16.0 * s, [255, 255, 255, 40]);
                }
                self.text(if failed.is_empty() { "Download" } else { "Retry" }, a[0], a[1] + 6.0 * s, a[2], 13.0, WHITE, true, Some(Align::Center));
                self.hits.push((a, Item::TrGet));
            }
        }
        self.y += 80.0 * s;
    }

    /// A quiet button at the foot of a card; returns how wide it is.
    fn small(&mut self, label: &str, x: f32, y: f32, item: Item) -> f32 {
        let s = self.s;
        let wide = (label.chars().count() as f32 * 7.2 + 26.0) * s;
        let a = [x, y, wide, 28.0 * s];
        fill(&mut self.pix, a, 14.0 * s, [255, 255, 255, if self.hover == Some(item) { 48 } else { 20 }]);
        self.text(label, x, y + 5.0 * s, wide, 12.5, WHITE, true, Some(Align::Center));
        self.hits.push((a, item));
        wide
    }

    fn source_card(&mut self, v: &View) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let a = [x, y, w, 176.0 * s];
        let editing = EDITING.load(Relaxed);
        fill(&mut self.pix, a, 20.0 * s, PAPER);
        outline(&mut self.pix, a, 20.0 * s, if editing { [90, 150, 255, 255] } else { EDGE }, 1.4 * s);
        let inner = [x + 14.0 * s, y + 12.0 * s, w - 28.0 * s, 118.0 * s];
        if !editing {
            if v.desk.text.is_empty() {
                self.text("Type or paste here, or drop a subtitle or text file", inner[0] + 4.0 * s, inner[1] + 2.0 * s, inner[2] - 8.0 * s, 14.5, GREY, false, None);
            } else {
                // only the start is laid out: a whole book must not slow the page
                let shown: String = v.desk.text.chars().take(1200).collect();
                self.p.words = true;
                let mut block = self.p.rich(&[(shown, WHITE)], 14.5 * s, inner[2] - 8.0 * s, false, None);
                let bottom = (inner[1] + inner[3]).min(self.pix.height() as f32);
                self.p.put(&mut self.pix, &mut block, inner[0] + 4.0 * s, inner[1] + 2.0 * s, inner[1].max(0.0), bottom);
                self.p.words = false;
            }
        }
        self.hits.push((inner, Item::TrInput));
        let foot = y + 138.0 * s;
        let mut at = x + 14.0 * s;
        at += self.small("Paste", at, foot, Item::TrPaste) + 8.0 * s;
        if !v.desk.text.is_empty() {
            at += self.small("Clear", at, foot, Item::TrClear) + 8.0 * s;
        }
        self.small("Translate a file\u{2026}", at, foot, Item::TrFile);
        let count = v.desk.text.chars().count();
        if count > 0 {
            self.text(&format!("{count} characters"), x + w - 170.0 * s, foot + 6.0 * s, 154.0 * s, 11.5, GREY, false, Some(Align::Right));
        }
        self.y += 186.0 * s;
    }

    fn result_card(&mut self, v: &View) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let wide = w - 36.0 * s;
        let shown: String = v.desk.out.chars().take(4000).collect();
        self.p.words = true;
        let mut block = (!shown.is_empty()).then(|| self.p.rich(&[(shown, INK)], 15.0 * s, wide, false, None));
        self.p.words = false;
        let text = block.as_ref().map_or(22.0 * s, |b| b.height);
        let h = (text + 68.0 * s).max(116.0 * s);
        let bottom = self.pix.height() as f32;
        // a very long translation is only as tall as the window where it is painted
        let (top, end) = (y.max(-40.0 * s), (y + h).min(bottom + 40.0 * s));
        if end > top {
            self.card([x, top, w, end - top], 20.0);
        }
        match &mut block {
            Some(block) => {
                self.p.words = true;
                self.p.put(&mut self.pix, block, x + 18.0 * s, y + 14.0 * s, 0.0, bottom);
                self.p.words = false;
            }
            None => {
                let hint = if v.desk.busy { "Translating\u{2026}" } else { "The translation appears here" };
                self.text(hint, x + 18.0 * s, y + 14.0 * s, wide, 14.5, GREY, false, None);
            }
        }
        let foot = y + h - 40.0 * s;
        let (note, colour) = if !v.desk.error.is_empty() {
            (v.desk.error.as_str(), RED)
        } else if v.desk.busy {
            ("Translating\u{2026}", LINK)
        } else {
            ("Offline, on this PC", GREY)
        };
        let note = self.fit(note, w - 190.0 * s, 12.0);
        self.text(&note, x + 18.0 * s, foot + 6.0 * s, w - 190.0 * s, 12.0, colour, false, None);
        if !v.desk.out.is_empty() {
            self.small("Copy translation", x + w - 150.0 * s, foot, Item::TrCopy);
        }
        self.y += h + 12.0 * s;
    }
}
