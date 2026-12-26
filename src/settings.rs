//! The settings window: a floating sidebar and grouped cards, in the manner of Telegram on iPad and Mac.
use cosmic_text::Align;
use tiny_skia::{Color, Pixmap};

use crate::canvas::*;
use crate::jobs::{Job, JobState};

#[derive(Clone, Copy, PartialEq)]
pub enum Tab { Dictation, Files, Languages }

#[derive(Clone, Copy, PartialEq)]
pub enum Item {
    Tab(Tab), Shortcut, Language, Mixed, Paste, Enter, Autostart, Words,
    File, Stop, Copy, Folder, Close, Download(usize), Remove(usize),
}

pub enum State { Missing, Loading(u32), Installed }

pub struct PackRow { pub pack: usize, pub names: String, pub mb: u32, pub state: State }

pub struct Model {
    pub tab: Tab,
    pub job: Option<Job>,
    pub shortcut: String,
    pub language: String,
    pub mixed: bool,
    pub paste: bool,
    pub enter: bool,
    pub autostart: bool,
    pub packs: Vec<PackRow>,
    pub status: String,
}

const WHITE: Rgba = [242, 243, 247, 255];
const GREY: Rgba = [140, 146, 160, 255];
const BLUE: Rgba = [52, 156, 245, 255];
const GREEN: Rgba = [52, 199, 89, 255];
const RED: Rgba = [255, 105, 97, 255];
const PURPLE: Rgba = [155, 110, 240, 255];
const CARD: Rgba = [30, 33, 41, 255];
const EDGE: Rgba = [255, 255, 255, 18];

enum Right { Switch(bool), Value(String, Rgba), Nothing }

struct Row { label: String, note: String, right: Right, item: Option<Item> }

fn row(label: &str, note: &str, right: Right, item: Item) -> Row {
    Row { label: label.into(), note: note.into(), right, item: Some(item) }
}

struct Page<'a> {
    p: &'a mut Painter,
    pix: Pixmap,
    hits: Vec<(Area, Item)>,
    s: f32,
    x: f32,
    y: f32,
    w: f32,
}

impl Page<'_> {
    fn text(&mut self, t: &str, x: f32, y: f32, w: f32, size: f32, c: Rgba, bold: bool, align: Option<Align>) -> f32 {
        let s = self.s;
        self.p.text(&mut self.pix, t, x, y, w, size * s, c, bold, align).1
    }

    /// A glass surface: soft body, hairline edge.
    fn card(&mut self, a: Area, r: f32) {
        fill(&mut self.pix, a, r * self.s, CARD);
        outline(&mut self.pix, a, r * self.s, EDGE, self.s);
    }

    fn title(&mut self, t: &str) {
        let (s, x, y, w) = (self.s, self.x, self.y, self.w);
        self.text(t, x + 16.0 * s, y + 8.0 * s, w, 12.5, GREY, true, None);
        self.y += 32.0 * s;
    }

    fn group(&mut self, rows: Vec<Row>) {
        let (s, x, w) = (self.s, self.x, self.w);
        let height = |r: &Row| if r.note.is_empty() { 48.0 * s } else { 60.0 * s };
        let total: f32 = rows.iter().map(height).sum();
        self.card([x, self.y, w, total], 16.0);
        for (i, r) in rows.iter().enumerate() {
            let (y, h) = (self.y, height(r));
            if i > 0 {
                line(&mut self.pix, (x + 16.0 * s, y), (x + w - 16.0 * s, y), EDGE, s);
            }
            self.text(&r.label, x + 16.0 * s, y + if r.note.is_empty() { 13.0 * s } else { 9.0 * s }, w - 160.0 * s, 14.5, WHITE, false, None);
            if !r.note.is_empty() {
                self.text(&r.note, x + 16.0 * s, y + 32.0 * s, w - 90.0 * s, 12.0, GREY, false, None);
            }
            match &r.right {
                Right::Switch(on) => {
                    let (sx, sy) = (x + w - 58.0 * s, y + h / 2.0 - 12.0 * s);
                    fill(&mut self.pix, [sx, sy, 42.0 * s, 24.0 * s], 12.0 * s, if *on { GREEN } else { [78, 82, 94, 255] });
                    disc(&mut self.pix, sx + if *on { 30.0 * s } else { 12.0 * s }, sy + 12.0 * s, 10.0 * s, [255, 255, 255, 255]);
                }
                Right::Value(t, c) => {
                    self.text(t, x + w - 256.0 * s, y + h / 2.0 - 10.0 * s, 240.0 * s, 13.5, *c, true, Some(Align::Right));
                }
                Right::Nothing => {}
            }
            if let Some(i) = r.item {
                self.hits.push(([x, y, w, h], i));
            }
            self.y += h;
        }
        self.y += 8.0 * s;
    }

    fn button(&mut self, x: f32, y: f32, label: &str, c: Rgba, item: Item) {
        let s = self.s;
        let a = [x, y, 118.0 * s, 34.0 * s];
        fill(&mut self.pix, a, 17.0 * s, [c[0], c[1], c[2], 45]);
        outline(&mut self.pix, a, 17.0 * s, [c[0], c[1], c[2], 110], s);
        self.text(label, x, y + 7.0 * s, a[2], 13.5, c, true, Some(Align::Center));
        self.hits.push((a, item));
    }

    fn sidebar(&mut self, tab: Tab, h: f32) {
        let s = self.s;
        self.card([10.0 * s, 10.0 * s, 190.0 * s, h - 20.0 * s], 22.0);
        self.text("Dictagram", 28.0 * s, 28.0 * s, 160.0 * s, 19.0, WHITE, true, None);
        for (i, (t, name, c)) in [(Tab::Dictation, "Dictation", BLUE), (Tab::Files, "Files", GREEN), (Tab::Languages, "Languages", PURPLE)].into_iter().enumerate() {
            let a = [18.0 * s, (76.0 + 46.0 * i as f32) * s, 174.0 * s, 42.0 * s];
            if t == tab {
                fill(&mut self.pix, a, 13.0 * s, [255, 255, 255, 30]);
                outline(&mut self.pix, a, 13.0 * s, [255, 255, 255, 55], s);
            }
            let (ix, iy, white) = (a[0] + 10.0 * s, a[1] + 8.0 * s, [255, 255, 255, 255]);
            fill(&mut self.pix, [ix, iy, 26.0 * s, 26.0 * s], 7.0 * s, c);
            let (cx, cy) = (ix + 13.0 * s, iy + 13.0 * s);
            match t {
                Tab::Dictation => {
                    fill(&mut self.pix, [cx - 3.0 * s, cy - 8.0 * s, 6.0 * s, 11.0 * s], 3.0 * s, white);
                    line(&mut self.pix, (cx - 6.0 * s, cy + 3.0 * s), (cx, cy + 6.0 * s), white, 1.5 * s);
                    line(&mut self.pix, (cx, cy + 6.0 * s), (cx + 6.0 * s, cy + 3.0 * s), white, 1.5 * s);
                    line(&mut self.pix, (cx, cy + 6.0 * s), (cx, cy + 9.0 * s), white, 1.5 * s);
                }
                Tab::Files => {
                    outline(&mut self.pix, [cx - 6.0 * s, cy - 8.0 * s, 12.0 * s, 16.0 * s], 2.5 * s, white, 1.5 * s);
                    line(&mut self.pix, (cx - 3.0 * s, cy - 1.0 * s), (cx + 3.0 * s, cy - 1.0 * s), white, 1.3 * s);
                    line(&mut self.pix, (cx - 3.0 * s, cy + 3.0 * s), (cx + 3.0 * s, cy + 3.0 * s), white, 1.3 * s);
                }
                Tab::Languages => {
                    ring(&mut self.pix, cx, cy, 8.0 * s, white, 1.5 * s);
                    outline(&mut self.pix, [cx - 3.5 * s, cy - 8.0 * s, 7.0 * s, 16.0 * s], 3.5 * s, white, 1.2 * s);
                    line(&mut self.pix, (cx - 8.0 * s, cy), (cx + 8.0 * s, cy), white, 1.2 * s);
                }
            }
            self.text(name, a[0] + 46.0 * s, a[1] + 11.0 * s, 120.0 * s, 14.0, WHITE, t == tab, None);
            self.hits.push((a, Item::Tab(t)));
        }
        self.text("Offline. Your voice never leaves this PC.\ntinyasr by Telegram, GPL-3.0. Not affiliated.", 26.0 * s, h - 100.0 * s, 165.0 * s, 10.5, GREY, false, None);
    }

    fn files(&mut self, job: &Option<Job>) {
        let (s, x, w) = (self.s, self.x, self.w);
        let y = self.y;
        self.card([x, y, w, 96.0 * s], 18.0);
        outline(&mut self.pix, [x + 8.0 * s, y + 8.0 * s, w - 16.0 * s, 80.0 * s], 13.0 * s, [52, 156, 245, 90], 1.3 * s);
        self.text("Drop an audio file here, or click to choose", x, y + 25.0 * s, w, 15.0, WHITE, true, Some(Align::Center));
        self.text("Saves .txt, .srt and timed lyrics (.lrc) next to it", x, y + 52.0 * s, w, 12.0, GREY, false, Some(Align::Center));
        self.hits.push(([x, y, w, 96.0 * s], Item::File));
        self.y += 108.0 * s;
        let Some(j) = job else { return };
        let active = matches!(j.state, JobState::Running | JobState::Waiting);
        let (status, c) = match j.state {
            JobState::Running => (format!("Transcribing  {}%", (j.progress * 100.0) as u32), BLUE),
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
                self.button(x + 142.0 * s, y + 74.0 * s, "Copy text", BLUE, Item::Copy);
                self.button(x + 268.0 * s, y + 74.0 * s, "Open folder", BLUE, Item::Folder);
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

/// Draws the window; returns it with the clickable places and the full height of the page.
pub fn draw(p: &mut Painter, m: &Model, w: u32, h: u32, s: f32, scroll: f32) -> (Pixmap, Vec<(Area, Item)>, f32) {
    let mut pix = Pixmap::new(w.max(1), h.max(1)).expect("page size");
    pix.fill(Color::from_rgba8(15, 17, 23, 255));
    let mut g = Page { p, pix, hits: Vec::new(), s, x: 214.0 * s, y: -scroll, w: w as f32 - 228.0 * s };

    let (x, y, cw) = (g.x, g.y, g.w);
    let heading = match m.tab { Tab::Dictation => "Dictation", Tab::Files => "Files", Tab::Languages => "Languages" };
    g.text(heading, x + 4.0 * s, y + 18.0 * s, cw, 26.0, WHITE, true, None);
    g.y += 68.0 * s;
    if !m.status.is_empty() {
        g.group(vec![Row { label: m.status.clone(), note: String::new(), right: Right::Nothing, item: None }]);
    }
    match m.tab {
        Tab::Dictation => {
            g.title("Speaking");
            g.group(vec![
                row("Shortcut", "Hold to talk, double-tap for hands-free", Right::Value(m.shortcut.clone(), BLUE), Item::Shortcut),
                row("Spoken language", "Automatic picks it sentence by sentence", Right::Value(m.language.clone(), BLUE), Item::Language),
                row("Mixed speech", "Catch English words inside other languages", Right::Switch(m.mixed), Item::Mixed),
                row("My words and names", "One per line; recognition leans toward them", Right::Nothing, Item::Words),
            ]);
            g.title("After you speak");
            g.group(vec![
                row("Paste into the active app", "Where your cursor is", Right::Switch(m.paste), Item::Paste),
                row("Press Enter after pasting", "Sends chat messages by itself", Right::Switch(m.enter), Item::Enter),
                row("Start with Windows", "", Right::Switch(m.autostart), Item::Autostart),
            ]);
        }
        Tab::Files => g.files(&m.job),
        Tab::Languages => {
            let rows = m.packs.iter().map(|pack| {
                let (right, item) = match pack.state {
                    State::Missing => (Right::Value("Download".into(), BLUE), Some(Item::Download(pack.pack))),
                    State::Loading(pc) => (Right::Value(format!("{pc}%"), WHITE), None),
                    State::Installed => (Right::Value("Remove".into(), GREY), Some(Item::Remove(pack.pack))),
                };
                Row { label: pack.names.clone(), note: format!("{} MB", pack.mb), right, item }
            }).collect();
            g.group(rows);
        }
    }
    let full = g.y + scroll + 16.0 * s;
    g.sidebar(m.tab, h as f32);
    (g.pix, g.hits, full)
}
