//! The settings page: dark cards with switches and one row per language pack.
use cosmic_text::Align;
use tiny_skia::{Color, Pixmap};

use crate::canvas::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Item {
    Shortcut,
    Language,
    Mixed,
    Paste,
    Enter,
    Autostart,
    File,
    Words,
    Download(usize),
    Remove(usize),
}

pub enum State {
    Missing,
    Loading(u32),
    Installed,
}

pub struct PackRow { pub pack: usize,
    pub names: String,
    pub mb: u32,
    pub state: State,
}

pub struct Model {
    pub shortcut: String,
    pub language: String,
    pub mixed: bool,
    pub paste: bool,
    pub enter: bool,
    pub autostart: bool,
    pub packs: Vec<PackRow>,
    pub status: String,
}

const WHITE: Rgba = [240, 242, 245, 255];
const GREY: Rgba = [134, 142, 154, 255];
const BLUE: Rgba = [64, 167, 243, 255];
const CARD: Rgba = [33, 36, 42, 255];

struct Page<'a> {
    p: &'a mut Painter,
    pix: Pixmap,
    hits: Vec<(Area, Item)>,
    s: f32,
    y: f32,
    w: f32,
}

impl Page<'_> {
    fn text(&mut self, t: &str, x: f32, y: f32, w: f32, size: f32, c: Rgba, bold: bool, align: Option<Align>) -> f32 {
        let s = self.s;
        self.p.text(&mut self.pix, t, x, y, w, size * s, c, bold, align).1
    }

    fn title(&mut self, t: &str) {
        let (s, y, w) = (self.s, self.y, self.w);
        self.text(t, 26.0 * s, y + 14.0 * s, w, 13.5, BLUE, true, None);
        self.y += 42.0 * s;
    }

    /// A row of a card: label and note on the left; returns its rectangle.
    fn row(&mut self, label: &str, note: &str, item: Option<Item>) -> Area {
        let s = self.s;
        let h = if note.is_empty() { 50.0 * s } else { 62.0 * s };
        let a = [14.0 * s, self.y, self.w - 28.0 * s, h];
        fill(&mut self.pix, a, 14.0 * s, CARD);
        let top = if note.is_empty() { 14.0 * s } else { 9.0 * s };
        self.text(label, a[0] + 16.0 * s, a[1] + top, a[2] - 130.0 * s, 15.0, WHITE, false, None);
        if !note.is_empty() {
            self.text(note, a[0] + 16.0 * s, a[1] + 33.0 * s, a[2] - 90.0 * s, 12.0, GREY, false, None);
        }
        if let Some(i) = item {
            self.hits.push((a, i));
        }
        self.y += h + 4.0 * s;
        a
    }

    fn value(&mut self, a: Area, t: &str, c: Rgba) {
        let s = self.s;
        self.text(t, a[0] + a[2] - 236.0 * s, a[1] + a[3] / 2.0 - 11.0 * s, 220.0 * s, 14.0, c, true, Some(Align::Right));
    }

    fn switch(&mut self, label: &str, note: &str, on: bool, item: Item) {
        let s = self.s;
        let a = self.row(label, note, Some(item));
        let (x, y) = (a[0] + a[2] - 56.0 * s, a[1] + a[3] / 2.0 - 11.0 * s);
        fill(&mut self.pix, [x, y, 40.0 * s, 22.0 * s], 11.0 * s, if on { BLUE } else { [84, 90, 100, 255] });
        disc(&mut self.pix, x + if on { 29.0 * s } else { 11.0 * s }, y + 11.0 * s, 8.5 * s, [255, 255, 255, 255]);
    }
}

/// Draws the visible part of the page; returns it with the clickable places and the full height.
pub fn draw(p: &mut Painter, m: &Model, w: u32, h: u32, s: f32, scroll: f32) -> (Pixmap, Vec<(Area, Item)>, f32) {
    let mut pix = Pixmap::new(w.max(1), h.max(1)).expect("page size");
    pix.fill(Color::from_rgba8(20, 22, 26, 255));
    let mut g = Page { p, pix, hits: Vec::new(), s, y: -scroll, w: w as f32 };

    let y = g.y;
    g.text("Dictagram", 26.0 * s, y + 18.0 * s, g.w, 24.0, WHITE, true, None);
    g.text("Offline dictation. Your voice never leaves this PC.", 26.0 * s, y + 56.0 * s, g.w, 13.0, GREY, false, None);
    g.y += 84.0 * s;
    if !m.status.is_empty() {
        let a = g.row(&m.status, "", None);
        outline(&mut g.pix, a, 14.0 * s, BLUE, s);
    }

    g.title("Dictation");
    let a = g.row("Shortcut", "Press it to start, press again to send", Some(Item::Shortcut));
    g.value(a, &m.shortcut, BLUE);
    let a = g.row("Spoken language", "Automatic picks it sentence by sentence", Some(Item::Language));
    g.value(a, &m.language, BLUE);
    g.switch("Mixed speech", "Catch English words inside other languages", m.mixed, Item::Mixed);
    g.switch("Paste into the active app", "Ctrl+V where your cursor is", m.paste, Item::Paste);
    g.switch("Press Enter after pasting", "Sends chat messages by itself", m.enter, Item::Enter);
    g.switch("Start with Windows", "", m.autostart, Item::Autostart);
    g.row("My words and names…", "One per line; recognition leans toward them", Some(Item::Words));

    g.title("Files");
    g.row("Transcribe an audio file…", "Text, subtitles (.srt) and timed lyrics (.lrc). Or drop it here", Some(Item::File));

    g.title("Languages");
    for pack in &m.packs { let i = pack.pack;
        let a = g.row(&pack.names, &format!("{} MB", pack.mb), None);
        let area = [a[0] + a[2] - 120.0 * s, a[1], 120.0 * s, a[3]];
        match pack.state {
            State::Missing => {
                g.value(a, "Download", BLUE);
                g.hits.push((area, Item::Download(i)));
            }
            State::Loading(pc) => {
                g.value(a, &format!("{pc}%"), WHITE);
                fill(&mut g.pix, [a[0] + 16.0 * s, a[1] + a[3] - 5.0 * s, (a[2] - 32.0 * s) * pc as f32 / 100.0, 3.0 * s], 1.5 * s, BLUE);
            }
            State::Installed => {
                g.value(a, "✓  Remove", GREY);
                g.hits.push((area, Item::Remove(i)));
            }
        }
    }

    let y = g.y;
    g.text("Recognizer: tinyasr, open-sourced by Telegram · GPL-3.0 · not affiliated with Telegram", 26.0 * s, y + 12.0 * s, g.w - 52.0 * s, 11.5, GREY, false, None);
    g.y += 60.0 * s;
    let full = g.y + scroll;
    (g.pix, g.hits, full)
}
