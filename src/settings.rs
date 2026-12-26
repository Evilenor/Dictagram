//! The settings window: a floating sidebar and grouped cards, in the manner of Telegram on iPad and Mac.
use cosmic_text::Align;
use tiny_skia::{Color, Pixmap};

use crate::canvas::*;

use crate::jobs::{Job, JobState};

#[derive(Clone, Copy, PartialEq)]
pub enum Tab { Dictation, Files, Languages, Models, History }

#[derive(Clone, Copy, PartialEq)]
pub enum Item {
    Tab(Tab), Shortcut, Language, Mixed, Paragraphs, Paste, Enter, Autostart, Words,
    File, Stop, Copy, Folder, Close, Auto, Select(&'static str), Download(usize), Remove(usize),
    Pause(usize), Discard(usize), CopyLink(usize), Row(usize), ModelsOpen, ModelsMove, Import,
    Mic, Silence, KeepHistory, ClearHistory, Entry(usize),
}

pub enum State {
    Missing,
    /// Half downloaded and not running: bytes kept.
    Partial(u64),
    Loading { done: u64, total: u64, speed: f32, waiting: Option<u64>, core: bool, queued: bool },
    Failed(String),
    Installed,
}

/// One downloadable model file, as the Models page lists it.
pub struct Pack {
    pub pack: usize,
    pub file: &'static str,
    pub title: String,
    pub bytes: u32,
    pub state: State,
}

pub struct Lang {
    pub code: &'static str,
    pub pack: usize,
    pub name: &'static str,
    pub native: &'static str,
    pub mb: u32,
    /// Other languages that come in the same download.
    pub with: String,
    pub state: State,
    /// There is a keyboard for it on this PC.
    pub suggested: bool,
    pub selected: bool,
}

pub struct Model {
    pub tab: Tab,
    pub job: Option<Job>,
    pub shortcut: String,
    pub language: String,
    pub mixed: bool,
    pub paragraphs: bool,
    pub paste: bool,
    pub enter: bool,
    pub autostart: bool,
    pub mic: String,
    pub silence: String,
    pub packs: Vec<Pack>,
    pub folder: String,
    pub space: String,
    pub keep_history: bool,
    /// (when, text), newest first.
    pub history: Vec<(String, String)>,
    pub languages: Vec<Lang>,
    pub query: String,
    pub status: String,
    pub hover: Option<Item>,
    /// The switch that is moving, and how far it got (0..1).
    pub flip: Option<(Item, f32)>,
    /// How far a newly shown page has slid in (0..1).
    pub entered: f32,
}

const WHITE: Rgba = [244,245,248,255];
const GREY: Rgba = [136,139,150,255];
const BLUE: Rgba = [42,139,232,255];
const LINK: Rgba = [94,176,246,255];
const GREEN: Rgba = [76,190,110,255];
const RED: Rgba = [232,115,122,255];
const PURPLE: Rgba = [160,130,230,255];
const CARD: Rgba = [22,23,28,255];
const EDGE: Rgba = [255,255,255,18];
const LIGHT: Rgba = [255,255,255,14];

enum Right { Switch(bool), Value(String), Nothing, Pill(&'static str), Chosen, Progress(u32) }

struct Row {
    label: String,
    note: String,
    right: Right,
    item: Option<Item>,
    /// Language code for a round avatar.
    badge: Option<&'static str>,
    /// A quiet action shown under the pointer, beside the main one.
    extra: Option<(&'static str, Item)>,
}

fn row(label: &str, note: &str, right: Right, item: Item) -> Row {
    Row { label: label.into(), note: note.into(), right, item: Some(item), extra: None, badge: None }
}

fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// What a download is doing, in one line.
fn progress_note(state: &State) -> String {
    match *state {
        State::Loading { queued: true, .. } => "Waiting for its turn".into(),
        State::Loading { done, total, waiting: Some(s), .. } => format!("No connection, trying again in {s} s  \u{b7}  {} of {} kept", mb(done), mb(total)),
        State::Loading { done, total, speed, core, .. } => {
            let what = if core { "Core files first  \u{b7}  " } else { "" };
            let left = if speed > 1.0 { (total.saturating_sub(done) as f32 / speed) as u64 } else { 0 };
            let eta = match left { 0 => String::new(), 1..60 => format!("  \u{b7}  {left} s left"), _ => format!("  \u{b7}  {} min left", left.div_ceil(60)) };
            format!("{what}{} of {}  \u{b7}  {:.0} KB/s{eta}", mb(done), mb(total), speed / 1000.0)
        }
        _ => String::new(),
    }
}

/// The main button and the quiet one for a model file in this state.
fn actions(state: &State, pack: usize) -> (Right, Option<Item>, Option<(&'static str, Item)>) {
    match *state {
        State::Missing => (Right::Pill("Download"), Some(Item::Download(pack)), Some(("Copy link", Item::CopyLink(pack)))),
        State::Partial(_) => (Right::Pill("Resume"), Some(Item::Download(pack)), Some(("Discard", Item::Discard(pack)))),
        State::Failed(_) => (Right::Pill("Retry"), Some(Item::Download(pack)), Some(("Discard", Item::Discard(pack)))),
        State::Loading { done, total, .. } => (Right::Progress((done * 100 / total.max(1)).min(99) as u32), Some(Item::Pause(pack)), Some(("Cancel", Item::Discard(pack)))),
        State::Installed => (Right::Nothing, None, Some(("Delete", Item::Remove(pack)))),
    }
}

#[derive(Clone, Copy)]
enum Icon { Mic, Page, Globe, Box, Clock, Key, Lines, Check, Enter, Power, Swap, Folder }

fn hue(i: Icon) -> Rgba {
    match i {
        Icon::Mic | Icon::Check => [42,139,232,255],
        Icon::Page | Icon::Folder => [240,150,55,255],
        Icon::Globe | Icon::Swap => [150,105,230,255],
        Icon::Box | Icon::Enter => [52,185,110,255],
        Icon::Clock | Icon::Power => [230,92,100,255],
        Icon::Key | Icon::Lines => [40,175,200,255],
    }
}

fn icon_of(i: Item) -> Option<Icon> {
    Some(match i {
        Item::Shortcut => Icon::Key, Item::Language => Icon::Globe, Item::Mixed => Icon::Swap,
        Item::Paragraphs | Item::Words => Icon::Lines, Item::Mic | Item::Auto => Icon::Mic,
        Item::Silence | Item::KeepHistory | Item::ClearHistory => Icon::Clock,
        Item::Paste => Icon::Check, Item::Enter => Icon::Enter, Item::Autostart => Icon::Power,
        Item::ModelsOpen | Item::ModelsMove => Icon::Folder, Item::Import => Icon::Box,
        _ => return None,
    })
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

struct Page<'a> {
    p: &'a mut Painter,
    pix: Pixmap,
    hits: Vec<(Area, Item)>,
    s: f32,
    x: f32,
    y: f32,
    w: f32,
    hover: Option<Item>,
    flip: Option<(Item, f32)>,
    glow: f32,
}

impl Page<'_> {
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, t: &str, x: f32, y: f32, w: f32, size: f32, c: Rgba, bold: bool, align: Option<Align>) -> f32 {
        let s = self.s;
        self.p.text(&mut self.pix, t, x, y, w, size * s, c, bold, align).1
    }

    /// `t` cut to a single line of this width.
    fn fit(&mut self, t: &str, width: f32, size: f32) -> String {
        let (px, mut keep, mut out) = (size * self.s, t.chars().count(), t.to_string());
        while keep > 4 && self.p.rich(&[(out.clone(), WHITE)], px, width, false, None).height > px * 1.9 {
            keep = keep * 9 / 10;
            out = format!("{}\u{2026}", t.chars().take(keep).collect::<String>().trim_end());
        }
        out
    }

    fn card(&mut self, a: Area, r: f32) {
        fill(&mut self.pix, a, r * self.s, CARD);
        sheen(&mut self.pix, a, r * self.s, [150, 200, 255, 52], [170, 125, 255, 12], 0.8, self.s);
    }

    /// Telegram's own icon masks, tinted.
    fn icon(&mut self, kind: Icon, x: f32, y: f32, c: Rgba) {
        let s = self.s;
        let strokes: &[[f32; 4]] = match kind {
            // a tray with an arrow into it
            Icon::Box => &[[14.0, 5.0, 14.0, 17.0], [9.5, 12.5, 14.0, 17.0], [18.5, 12.5, 14.0, 17.0], [5.0, 17.0, 5.0, 22.0], [5.0, 22.0, 23.0, 22.0], [23.0, 22.0, 23.0, 17.0]],
            Icon::Clock => &[[14.0, 8.5, 14.0, 14.0], [14.0, 14.0, 18.0, 16.5]],
            Icon::Key => &[[4.0,8.0,24.0,8.0],[24.0,8.0,24.0,20.0],[24.0,20.0,4.0,20.0],[4.0,20.0,4.0,8.0],[10.0,16.0,18.0,16.0]],
            Icon::Lines => &[[7.0,9.0,21.0,9.0],[7.0,14.0,21.0,14.0],[7.0,19.0,16.0,19.0]],
            Icon::Check => &[[7.0,14.0,12.0,19.0],[12.0,19.0,21.0,9.0]],
            Icon::Enter => &[[21.0,8.0,21.0,16.0],[21.0,16.0,8.0,16.0],[8.0,16.0,12.0,12.0],[8.0,16.0,12.0,20.0]],
            Icon::Power => &[[14.0,6.0,14.0,13.0]],
            Icon::Swap => &[[7.0,11.0,21.0,11.0],[21.0,11.0,17.0,7.0],[21.0,17.0,7.0,17.0],[7.0,17.0,11.0,21.0]],
            Icon::Folder => &[[6.0,8.0,11.0,8.0],[11.0,8.0,14.0,11.0],[14.0,11.0,22.0,11.0],[22.0,11.0,22.0,20.0],[22.0,20.0,6.0,20.0],[6.0,20.0,6.0,8.0]],
            _ => &[],
        };
        if !strokes.is_empty() {
            for l in strokes {
                line(&mut self.pix, (x + l[0] * s, y + l[1] * s), (x + l[2] * s, y + l[3] * s), c, 1.8 * s);
            }
            if matches!(kind, Icon::Clock) {
                ring(&mut self.pix, x + 14.0 * s, y + 14.0 * s, 9.5 * s, c, 1.8 * s);
            }
            if matches!(kind, Icon::Power) {
                ring(&mut self.pix, x + 14.0 * s, y + 15.0 * s, 7.5 * s, c, 1.8 * s);
            }
            return;
        }
        let png: &[u8] = match kind {
            Icon::Mic => include_bytes!("../assets/telegram/mic.png"),
            Icon::Page => include_bytes!("../assets/telegram/file.png"),
            Icon::Globe => include_bytes!("../assets/telegram/globe.png"),
            _ => return,
        };
        let Ok(mut i) = Pixmap::decode_png(png) else { return };
        for p in i.pixels_mut() {
            let a = p.alpha();
            let m = |v: u8| (v as u16 * a as u16 / 255) as u8;
            if let Some(q) = tiny_skia::PremultipliedColorU8::from_rgba(m(c[0]), m(c[1]), m(c[2]), a) { *p = q; }
        }
        let k = 24.0 * self.s / i.width().max(i.height()) as f32;
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
        let at = tiny_skia::Transform::from_row(k, 0.0, 0.0, k, x + 2.0 * self.s, y + 2.0 * self.s);
        self.pix.draw_pixmap(0, 0, i.as_ref(), &paint, at, None);
    }

    /// A rounded colour tile with a white glyph.
    fn tile(&mut self, i: Icon, x: f32, y: f32) {
        let s = self.s;
        let h = hue(i);
        fill(&mut self.pix, [x, y, 30.0 * s, 30.0 * s], 9.0 * s, [h[0], h[1], h[2], 42]);
        self.icon(i, x + s, y + s, h);
    }

    /// The popup's own face, laid out for a wide window.
    fn hero(&mut self, shortcut: &str) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let time = START.get_or_init(std::time::Instant::now).elapsed().as_secs_f32();
        let level = 0.3 + 0.18 * (time * 2.1).sin();
        let field = [x, y, w, 128.0 * s];
        crate::glow::draw(&mut self.pix, field, 18.0 * s, s, time, level, false);
        self.card(field, 18.0);
        crate::glow::sparks(&mut self.pix, field, 18.0 * s, level, s);
        let (cx, cy) = (x + 62.0 * s, y + 64.0 * s);
        for i in 0..2 {
            let p = (time * 0.6 + i as f32 * 0.5).fract();
            ring(&mut self.pix, cx, cy, (27.0 + 18.0 * p) * s, [110, 180, 255, (90.0 * (1.0 - p)) as u8], 1.4 * s);
        }
        disc(&mut self.pix, cx, cy, 26.0 * s, BLUE);
        self.icon(Icon::Mic, cx - 14.0 * s, cy - 14.0 * s, [255, 255, 255, 255]);
        self.text(&format!("Hold {shortcut} and speak"), x + 122.0 * s, y + 24.0 * s, w - 134.0 * s, 18.0, WHITE, true, None);
        self.text("Double-tap for hands-free. Nothing leaves this PC.", x + 122.0 * s, y + 52.0 * s, w - 134.0 * s, 12.0, GREY, false, None);
        for col in 0..56 {
            let f = col as f32 / 55.0;
            let wave = (f * std::f32::consts::PI).sin() * (0.35 + 0.65 * (f * 19.0 - time * 4.0).sin().abs()) * 5.0;
            let mix = |a: f32, b: f32| (a + (b - a) * f) as u8;
            for row in 0..5 {
                let lit = ((row - 2i32).abs() as f32) * 2.0 < wave;
                let c = if lit { [mix(70.0, 165.0), mix(215.0, 120.0), 240, 255] } else { [255, 255, 255, 14] };
                disc(&mut self.pix, x + (125.0 + 7.0 * col as f32) * s, y + (80.0 + 7.0 * row as f32) * s, 2.0 * s, c);
            }
        }
        self.y += 140.0 * s;
    }

    fn title(&mut self, t: &str) {
        let (s, x, y, w) = (self.s, self.x, self.y, self.w);
        self.text(t, x + 16.0 * s, y + 8.0 * s, w, 14.0, LINK, true, None);
        self.y += 34.0 * s;
    }

    fn switch(&mut self, x: f32, y: f32, on: bool, item: Option<Item>) {
        let s = self.s;
        let t = match self.flip { Some((i, t)) if Some(i) == item => ease(t), _ => 1.0 };
        let at = if on { t } else { 1.0 - t };
        let blend = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * at) as u8;
        let c = [blend(90, BLUE[0]), blend(90, BLUE[1]), blend(90, BLUE[2]), 255];
        fill(&mut self.pix, [x + 2.0 * s, y + 4.0 * s, 38.0 * s, 16.0 * s], 8.0 * s, c);
        let cx = x + (11.0 + 20.0 * at) * s;
        disc(&mut self.pix, cx, y + 12.0 * s, 11.0 * s, c);
        disc(&mut self.pix, cx, y + 12.0 * s, 9.0 * s, CARD);
    }

    fn group(&mut self, rows: Vec<Row>) {
        let (s, x, w) = (self.s, self.x, self.w);
        let height = |r: &Row| if r.note.is_empty() { 48.0 * s } else { 58.0 * s };
        let total: f32 = rows.iter().map(height).sum();
        self.card([x, self.y, w, total], 16.0);
        let screen = self.pix.height() as f32;
        for (i, r) in rows.iter().enumerate() {
            let (y, h) = (self.y, height(r));
            self.y += h;
            // only what is on screen is laid out: the language list is long
            if y + h < 0.0 || y > screen {
                continue;
            }
            let over = (r.item.is_some() && self.hover == r.item) || r.extra.is_some_and(|e| self.hover == Some(e.1));
            if over {
                fill(&mut self.pix, [x + 4.0 * s, y + 3.0 * s, w - 8.0 * s, h - 6.0 * s], 12.0 * s, [255, 255, 255, (16.0 * self.glow) as u8]);
            }
            let icon = r.item.and_then(icon_of);
            let lead = if icon.is_some() || r.badge.is_some() { 44.0 * s } else { 0.0 };
            if i > 0 {
                line(&mut self.pix, (x + 16.0 * s + lead, y), (x + w - 16.0 * s, y), EDGE, s);
            }
            let top = if r.note.is_empty() { 13.0 } else { 8.0 };
            if let Some(code) = r.badge {
                const HUES: [Rgba; 6] = [[229,100,85,255],[240,150,55,255],[150,105,230,255],[76,185,90,255],[50,170,200,255],[60,140,230,255]];
                let n = code.bytes().map(|b| b as usize).sum::<usize>() % 6;
                disc(&mut self.pix, x + 31.0 * s, y + h / 2.0, 17.0 * s, HUES[n]);
                self.text(&code.to_uppercase(), x + 11.0 * s, y + h / 2.0 - 9.0 * s, 40.0 * s, 11.5, [255, 255, 255, 255], true, Some(Align::Center));
            } else if let Some(i) = icon {
                self.tile(i, x + 16.0 * s, y + h / 2.0 - 15.0 * s);
            }
            // one line each: what does not fit ends in an ellipsis
            let free = w - if matches!(r.right, Right::Nothing) && r.extra.is_none() { 32.0 * s } else { 214.0 * s } - lead;
            let label = self.fit(&r.label, free, 14.5);
            self.text(&label, x + 16.0 * s + lead, y + top * s, free, 14.5, WHITE, false, None);
            if !r.note.is_empty() {
                let note = self.fit(&format!("\u{200e}{}", r.note), free, 12.0);
                self.text(&note, x + 16.0 * s + lead, y + 31.0 * s, free, 12.0, GREY, false, None);
            }
            match &r.right {
                Right::Switch(on) => self.switch(x + w - 58.0 * s, y + h / 2.0 - 12.0 * s, *on, r.item),
                Right::Value(t) => {
                    self.text(t, x + w - 276.0 * s, y + h / 2.0 - 10.0 * s, 260.0 * s, 13.5, LINK, true, Some(Align::Right));
                }
                Right::Pill(t) => {
                    let a = [x + w - 108.0 * s, y + h / 2.0 - 15.0 * s, 92.0 * s, 30.0 * s];
                    fill(&mut self.pix, a, 15.0 * s, if over { [80,165,250,255] } else { BLUE });
                    self.text(t, a[0], a[1] + 5.0 * s, a[2], 13.0, [255,255,255,255], true, Some(Align::Center));
                }
                Right::Chosen => {
                    let (cx, cy) = (x + w - 32.0 * s, y + h / 2.0);
                    line(&mut self.pix, (cx - 7.0 * s, cy), (cx - 2.0 * s, cy + 5.0 * s), LINK, 2.4 * s);
                    line(&mut self.pix, (cx - 2.0 * s, cy + 5.0 * s), (cx + 8.0 * s, cy - 5.0 * s), LINK, 2.4 * s);
                }
                Right::Progress(pc) => {
                    let a = [x + w - 108.0 * s, y + h / 2.0 - 15.0 * s, 92.0 * s, 30.0 * s];
                    fill(&mut self.pix, a, 15.0 * s, [94, 176, 246, 36]);
                    fill(&mut self.pix, [a[0], a[1], (a[2] * *pc as f32 / 100.0).max(30.0 * s), a[3]], 15.0 * s, [94, 176, 246, 100]);
                    self.text(&format!("{pc}%"), a[0], a[1] + 5.0 * s, a[2], 13.0, [255, 255, 255, 255], true, Some(Align::Center));
                }
                Right::Nothing => {}
            }
            if let Some(item) = r.item {
                self.hits.push(([x, y, w, h], item));
            }
            if let Some((label, item)) = r.extra.filter(|_| over) {
                let from_right = if matches!(r.right, Right::Nothing) { 96.0 } else { 196.0 };
                let a = [x + w - from_right * s, y + h / 2.0 - 15.0 * s, 80.0 * s, 30.0 * s];
                let hot = if label == "Copy link" { WHITE } else { RED };
                self.text(label, a[0], a[1] + 5.0 * s, a[2], 13.0, if self.hover == Some(item) { hot } else { GREY }, true, Some(Align::Center));
                self.hits.push((a, item));
            }
        }
        self.y += 8.0 * s;
    }

    fn search(&mut self, query: &str) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let a = [x, y, w, 38.0 * s];
        fill(&mut self.pix, a, 19.0 * s, CARD);
        outline(&mut self.pix, a, 19.0 * s, if query.is_empty() { EDGE } else { [94, 176, 246, 190] }, 1.2 * s);
        ring(&mut self.pix, x + 21.0 * s, y + 18.0 * s, 6.0 * s, GREY, 1.6 * s);
        line(&mut self.pix, (x + 25.5 * s, y + 22.5 * s), (x + 30.0 * s, y + 27.0 * s), GREY, 1.6 * s);
        let (shown, colour) = if query.is_empty() { ("Type to search languages", GREY) } else { (query, WHITE) };
        self.text(shown, x + 40.0 * s, y + 9.0 * s, w - 56.0 * s, 13.5, colour, false, None);
        self.y += 50.0 * s;
    }

    fn languages(&mut self, m: &Model) {
        self.search(&m.query);
        let row_of = |l: &Lang| {
            let mut note = if l.native == l.name { String::new() } else { format!("{}\u{200e}  \u{b7}  ", l.native) };
            note += &match &l.state {
                State::Installed => "Downloaded".to_string(),
                State::Failed(e) => e.clone(),
                State::Partial(done) => format!("Paused, {} of {} MB kept", mb(*done), l.mb),
                state @ State::Loading { .. } => progress_note(state),
                State::Missing => format!("{} MB", l.mb),
            };
            if !l.with.is_empty() && matches!(l.state, State::Missing | State::Installed) {
                note += &format!("  \u{b7}  with {}", l.with);
            }
            let (right, item, extra) = match l.state {
                State::Installed if l.selected => (Right::Chosen, Some(Item::Select(l.code)), None),
                State::Installed => (Right::Pill("Select"), Some(Item::Select(l.code)), None),
                _ => actions(&l.state, l.pack),
            };
            Row { label: l.name.to_string(), note, right, item, extra, badge: Some(l.code) }
        };
        let query = m.query.to_lowercase();
        if !query.is_empty() {
            let found: Vec<Row> = m.languages.iter().filter(|l| l.name.to_lowercase().contains(&query) || l.native.to_lowercase().contains(&query) || l.code == query).map(row_of).collect();
            if found.is_empty() {
                self.title("No language by that name");
            } else {
                self.title("Results");
                self.group(found);
            }
            return;
        }
        let installed: Vec<Row> = m.languages.iter().filter(|l| matches!(l.state, State::Installed)).map(row_of).collect();
        if !installed.is_empty() {
            self.title("Downloaded");
            let auto = if m.languages.iter().any(|l| l.selected) { Right::Pill("Select") } else { Right::Chosen };
            let mut rows = vec![row("Auto-Detect", "Picks among your downloaded languages, sentence by sentence", auto, Item::Auto)];
            rows.extend(installed);
            self.group(rows);
        }
        let mine: Vec<Row> = m.languages.iter().filter(|l| l.suggested && !matches!(l.state, State::Installed)).map(row_of).collect();
        if !mine.is_empty() {
            self.title("For your keyboards");
            self.group(mine);
        }
        let mut others: Vec<&Lang> = m.languages.iter().filter(|l| !l.suggested && !matches!(l.state, State::Installed)).collect();
        others.sort_by_key(|l| l.name);
        if !others.is_empty() {
            self.title("All languages");
            self.group(others.into_iter().map(row_of).collect());
        }
    }

    fn storage(&mut self, m: &Model) {
        let list = |installed: bool| {
            m.packs.iter().filter(|p| matches!(p.state, State::Installed) == installed && !m.languages.iter().any(|l| l.pack == p.pack)).map(|p| {
                let size = mb(p.bytes as u64);
                let note = match &p.state {
                    State::Installed => format!("{}  \u{b7}  {size} download", p.file),
                    State::Missing => format!("{}  \u{b7}  {size}", p.file),
                    State::Partial(done) => format!("Paused, {} of {size} kept", mb(*done)),
                    State::Failed(e) => e.clone(),
                    state => progress_note(state),
                };
                let (right, item, extra) = actions(&p.state, p.pack);
                Row { label: p.title.clone(), note, right, item: item.or(Some(Item::Row(p.pack))), extra, badge: None }
            }).collect::<Vec<Row>>()
        };
        for (title, rows) in [("Extra models on this PC", list(true)), ("Extra models", list(false))] {
            if !rows.is_empty() {
                self.title(title);
                self.group(rows);
            }
        }
        self.title("Where models live");
        self.group(vec![
            row("Models folder", &m.folder, Right::Value("Open".into()), Item::ModelsOpen),
            row("Move to another folder", &m.space, Right::Value("Choose\u{2026}".into()), Item::ModelsMove),
            row("Import a file", "A .gz or .tzf you fetched with a browser or download manager", Right::Value("Browse\u{2026}".into()), Item::Import),
        ]);
    }

    fn history(&mut self, m: &Model) {
        let mut top = vec![row("Keep history", "The last 300 dictations, stored only on this PC", Right::Switch(m.keep_history), Item::KeepHistory)];
        if !m.history.is_empty() {
            top.push(row("Clear history", "", Right::Nothing, Item::ClearHistory));
        }
        self.group(top);
        if m.history.is_empty() {
            self.title("Nothing dictated yet");
            return;
        }
        self.title("Click a line to copy it");
        let rows = m.history.iter().enumerate().map(|(i, (when, text))| {
            let short: String = text.replace('\n', " ").chars().take(160).collect();
            row(&short, when, Right::Nothing, Item::Entry(i))
        }).collect();
        self.group(rows);
    }

    fn button(&mut self, x: f32, y: f32, label: &str, c: Rgba, item: Item) {
        let s = self.s;
        let a = [x, y, 118.0 * s, 34.0 * s];
        let solid = if c == GREY { [44, 44, 46, 255] } else if c == LINK { BLUE } else { c };
        fill(&mut self.pix, a, 17.0 * s, solid);
        if self.hover == Some(item) { fill(&mut self.pix, a, 17.0 * s, [255, 255, 255, 28]); }
        self.text(label, x, y + 7.0 * s, a[2], 14.0, if solid[1] > 180 { CARD } else { WHITE }, true, Some(Align::Center));
        self.hits.push((a, item));
    }

    fn sidebar(&mut self, tab: Tab, h: f32, pill: f32) {
        let s = self.s;
        fill(&mut self.pix, [0.0, 0.0, 220.0 * s, h], 0.0, [15, 16, 22, 255]);
        line(&mut self.pix, (220.0 * s, 0.0), (220.0 * s, h), EDGE, s);
        static LOGO: std::sync::OnceLock<Pixmap> = std::sync::OnceLock::new();
        let logo = LOGO.get_or_init(|| Pixmap::decode_png(include_bytes!(concat!(env!("OUT_DIR"), "/icon.png"))).expect("logo"));
        let k = 42.0 * s / logo.width() as f32;
        let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bicubic, ..Default::default() };
        self.pix.draw_pixmap(0, 0, logo.as_ref(), &paint, tiny_skia::Transform::from_row(k, 0.0, 0.0, k, 12.0 * s, 15.0 * s), None);
        self.text("Dictagram", 60.0 * s, 19.0 * s, 150.0 * s, 16.5, WHITE, true, None);
        self.text("Local dictation", 60.0 * s, 41.0 * s, 150.0 * s, 11.0, GREY, false, None);
        let p = [10.0 * s, (82.0 + 42.0 * pill) * s, 200.0 * s, 38.0 * s];
        fill(&mut self.pix, p, 10.0 * s, [52, 140, 255, 48]);
        sheen(&mut self.pix, p, 10.0 * s, [120, 200, 255, 120], [170, 120, 255, 30], 0.8, s);
        fill(&mut self.pix, [p[0], p[1] + 10.0 * s, 3.0 * s, 18.0 * s], 1.5 * s, LINK);
        let entries = [(Tab::Dictation, "Dictation", Icon::Mic), (Tab::Files, "Files", Icon::Page), (Tab::Languages, "Languages", Icon::Globe), (Tab::History, "History", Icon::Clock)];
        for (i, (t, name, icon)) in entries.into_iter().enumerate() {
            let a = [10.0 * s, (82.0 + 42.0 * i as f32) * s, 200.0 * s, 38.0 * s];
            let on = t == tab || (t == Tab::Languages && tab == Tab::Models);
            if !on && self.hover == Some(Item::Tab(t)) {
                fill(&mut self.pix, a, 10.0 * s, [255, 255, 255, (16.0 * self.glow) as u8]);
            }
            self.icon(icon, a[0] + 10.0 * s, a[1] + 5.0 * s, if on { LINK } else { GREY });
            self.text(name, a[0] + 46.0 * s, a[1] + 9.0 * s, 140.0 * s, 13.5, if on { WHITE } else { [190, 193, 204, 255] }, on, None);
            self.hits.push((a, Item::Tab(t)));
        }
        disc(&mut self.pix, 24.0 * s, h - 55.0 * s, 4.0 * s, GREEN);
        self.text("Ready, fully offline", 36.0 * s, h - 65.0 * s, 170.0 * s, 12.0, WHITE, false, None);
        self.text("tinyasr by Telegram, GPL-3.0.\nNot affiliated with Telegram.", 20.0 * s, h - 42.0 * s, 190.0 * s, 10.0, GREY, false, None);
    }

    fn files(&mut self, job: &Option<Job>) {
        let (s, x, w) = (self.s, self.x, self.w);
        let y = self.y;
        self.card([x, y, w, 96.0 * s], 18.0);
        let over = self.hover == Some(Item::File);
        if over {
            fill(&mut self.pix, [x + 8.0 * s, y + 8.0 * s, w - 16.0 * s, 80.0 * s], 13.0 * s, [94, 176, 246, 22]);
        }
        outline(&mut self.pix, [x + 8.0 * s, y + 8.0 * s, w - 16.0 * s, 80.0 * s], 13.0 * s, [94, 176, 246, if over { 200 } else { 80 }], 1.3 * s);
        self.text("Drop an audio file here, or click to choose", x, y + 25.0 * s, w, 15.0, WHITE, true, Some(Align::Center));
        self.text("Saves .txt, .srt and timed lyrics (.lrc) next to it", x, y + 52.0 * s, w, 12.0, GREY, false, Some(Align::Center));
        self.hits.push(([x, y, w, 96.0 * s], Item::File));
        self.y += 108.0 * s;
        let Some(j) = job else { return };
        let active = matches!(j.state, JobState::Running | JobState::Waiting);
        let (status, c) = match j.state {
            JobState::Running => (format!("Transcribing  {}%", (j.progress * 100.0) as u32), LINK),
            JobState::Waiting => ("Paused while you dictate".into(), PURPLE),
            JobState::Done => ("Done. Files saved next to the audio".into(), GREEN),
            JobState::Stopped => ("Stopped. Nothing was saved".into(), GREY),
            JobState::Failed => (j.error.clone(), RED),
        };
        let y = self.y;
        self.card([x, y, w, 118.0 * s], 16.0);
        let name = j.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.text(&name, x + 16.0 * s, y + 12.0 * s, w - 32.0 * s, 14.5, WHITE, true, None);
        self.text(&status, x + 16.0 * s, y + 36.0 * s, w - 32.0 * s, 12.5, c, false, None);
        fill(&mut self.pix, [x + 16.0 * s, y + 60.0 * s, w - 32.0 * s, 4.0 * s], 2.0 * s, EDGE);
        fill(&mut self.pix, [x + 16.0 * s, y + 60.0 * s, ((w - 32.0 * s) * j.progress).max(4.0 * s), 4.0 * s], 2.0 * s, c);
        if active {
            self.button(x + 16.0 * s, y + 74.0 * s, "Stop", RED, Item::Stop);
        } else {
            self.button(x + 16.0 * s, y + 74.0 * s, "Close", GREY, Item::Close);
            if j.state == JobState::Done {
                self.button(x + 142.0 * s, y + 74.0 * s, "Copy text", LINK, Item::Copy);
                self.button(x + 268.0 * s, y + 74.0 * s, "Open folder", LINK, Item::Folder);
            }
        }
        self.y += 128.0 * s;
        if j.text.is_empty() {
            return;
        }
        // while running only the newest part is laid out, so long files stay smooth
        let skip = if active { j.text.chars().count().saturating_sub(700) } else { 0 };
        let shown: String = j.text.chars().skip(skip).collect();
        let mut block = self.p.rich(&[(shown, WHITE)], 14.0 * s, w - 32.0 * s, false, None);
        let (y, h) = (self.y, block.height + 24.0 * s);
        self.card([x, y, w, h], 16.0);
        let bottom = self.pix.height() as f32;
        self.p.put(&mut self.pix, &mut block, x + 16.0 * s, y + 12.0 * s, 0.0, bottom);
        self.y += h + 8.0 * s;
    }
}

struct Motion { last: std::time::Instant, tab: Tab, pill: f32, scroll: f32, hover: Option<Item>, glow: f32, moving: bool }
static MOTION: std::sync::Mutex<Option<Motion>> = std::sync::Mutex::new(None);

/// Whether something on the page is still easing into place.
pub fn moving() -> bool {
    MOTION.lock().unwrap().as_ref().is_some_and(|m| m.moving)
}

/// One frame of the sliding selection, the smooth scroll and the hover fade.
fn step(m: &Model, scroll: f32) -> (f32, f32, f32) {
    let index = match m.tab { Tab::Dictation => 0.0, Tab::Files => 1.0, Tab::Languages | Tab::Models => 2.0, Tab::History => 3.0 };
    let now = std::time::Instant::now();
    let mut lock = MOTION.lock().unwrap();
    let o = lock.get_or_insert(Motion { last: now, tab: m.tab, pill: index, scroll, hover: m.hover, glow: 1.0, moving: false });
    let k = 1.0 - (-18.0 * (now - o.last).as_secs_f32().min(0.03)).exp();
    o.last = now;
    if o.tab != m.tab {
        (o.tab, o.scroll) = (m.tab, scroll);
        if m.entered >= 1.0 { o.pill = index; }
    }
    if o.hover != m.hover { (o.hover, o.glow) = (m.hover, 0.0); }
    o.pill += (index - o.pill) * k;
    o.scroll += (scroll - o.scroll) * k;
    o.glow += (1.0 - o.glow) * k;
    o.moving = (index - o.pill).abs() > 0.005 || (scroll - o.scroll).abs() > 0.5 || o.glow < 0.98;
    if !o.moving { (o.pill, o.scroll, o.glow) = (index, scroll, 1.0); }
    (o.pill, o.scroll, o.glow)
}

/// Draws the window; returns it with the clickable places and the full height of the page.
pub fn draw(p: &mut Painter, m: &Model, w: u32, h: u32, s: f32, scroll: f32, glass: bool) -> (Pixmap, Vec<(Area, Item)>, f32) {
    let mut pix = Pixmap::new(w.max(1), h.max(1)).expect("page size");
    // on acrylic the page is a tint, so the desktop shows through, blurred
    let _ = glass;
    pix.fill(Color::from_rgba8(7, 7, 9, 255));
    let (pill, scroll, glow) = step(m, scroll);
    let column = (w as f32 - 260.0 * s).min(700.0 * s);
    let slide = (1.0 - ease(m.entered)) * 14.0 * s;
    let mut g = Page { p, pix, hits: Vec::new(), s, x: 220.0 * s + (w as f32 - 220.0 * s - column) / 2.0, y: slide - scroll, w: column, glow, hover: m.hover, flip: m.flip };

    let (x, y, cw) = (g.x, g.y, g.w);
    let heading = match m.tab { Tab::Dictation => "Dictation", Tab::Files => "Files", Tab::Languages => "Languages", Tab::Models => "Languages", Tab::History => "History" };
    g.text(heading, x + 4.0 * s, y + 18.0 * s, cw, 26.0, WHITE, true, None);
    let about = match m.tab { Tab::Dictation => "How you speak and where the text goes", Tab::Files => "Turn recordings into text and subtitles", Tab::History => "What you said, kept on this PC", _ => "Download once, then dictate offline" };
    g.text(about, x + 4.0 * s, y + 54.0 * s, cw, 12.5, GREY, false, None);
    g.y += 88.0 * s;
    if !m.status.is_empty() {
        g.group(vec![Row { label: m.status.clone(), note: String::new(), right: Right::Nothing, item: None, extra: None, badge: None }]);
    }
    match m.tab {
        Tab::Dictation => {
            g.hero(&m.shortcut.split(" / ").next().unwrap_or_default());
            g.title("Speaking");
            g.group(vec![
                row("Shortcut", "Hold to talk, double-tap for hands-free", Right::Value(m.shortcut.clone()), Item::Shortcut),
                row("Spoken language", "Automatic picks it sentence by sentence", Right::Value(m.language.clone()), Item::Language),
                row("Mixed speech", "Fill gaps with your other language", Right::Switch(m.mixed), Item::Mixed),
                row("Divide into paragraphs", "Long text is easier to read", Right::Switch(m.paragraphs), Item::Paragraphs),
                row("My words", "Names to favour, and \u{201c}heard = written\u{201d} fixes", Right::Nothing, Item::Words),
                row("Microphone", "", Right::Value(m.mic.clone()), Item::Mic),
                row("Stop after silence", "Ends hands-free dictation by itself", Right::Value(m.silence.clone()), Item::Silence),
            ]);
            g.title("After you speak");
            g.group(vec![
                row("Paste into the active app", "Otherwise it is only copied", Right::Switch(m.paste), Item::Paste),
                row("Press Enter after pasting", "Sends chat messages by itself", Right::Switch(m.enter), Item::Enter),
                row("Start with Windows", "", Right::Switch(m.autostart), Item::Autostart),
            ]);
        }
        Tab::Files => g.files(&m.job),
        Tab::Languages | Tab::Models => {
            g.languages(m);
            if m.query.is_empty() {
                g.storage(m);
            }
        }
        Tab::History => g.history(m),
    }
    let full = g.y + scroll - slide + 16.0 * s;
    let height = h as f32;
    if full > height {
        let bar = (height * height / full).max(30.0 * s);
        let top = (height - bar - 8.0 * s) * (scroll / (full - height)).clamp(0.0, 1.0) + 4.0 * s;
        fill(&mut g.pix, [w as f32 - 7.0 * s, top, 4.0 * s, bar], 2.0 * s, [255, 255, 255, 60]);
    }
    g.sidebar(m.tab, height, pill);
    (g.pix, g.hits, full)
}
