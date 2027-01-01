//! The first run: welcome, choose languages, fetch them, learn the key. Then the window turns
//! into Settings.
use std::cell::RefCell;
use std::time::Instant;

use cosmic_text::Align;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use super::*;
use crate::canvas;

/// What the core files add to the first download.
const CORE_BYTES: u64 = 6_530_000;

#[derive(Clone)]
pub struct Onboard {
    /// 0 welcome, 1 choose, 2 download, 3 learn.
    pub step: u8,
    /// Model files that fit this PC's keyboards, the recommended ones first.
    pub offered: Vec<usize>,
    pub best: Vec<usize>,
    pub picked: Vec<usize>,
    pub more: bool,
    pub since: Instant,
}

impl Onboard {
    pub fn new(keyboards: &[&str], files: &[&'static str]) -> Self {
        let mut codes: Vec<&str> = keyboards.iter().copied().filter(|c| *c != "en").collect();
        codes.push("en");
        let at = |f: &str| files.iter().position(|x| *x == f);
        let best: Vec<usize> = starter(&codes, files).into_iter().filter_map(at).collect();
        let mut offered = best.clone();
        for (i, f) in files.iter().enumerate() {
            let fits = f.trim_end_matches(".tzf").split('-').any(|c| codes.contains(&c));
            if fits && !offered.contains(&i) {
                offered.push(i);
            }
        }
        Onboard { step: 0, offered, picked: best.clone(), best, more: false, since: Instant::now() }
    }

    pub fn go(&mut self, step: u8) {
        (self.step, self.since) = (step, Instant::now());
    }
}

thread_local! {
    /// The last first-run picture, which melts away over Settings.
    static LAST: RefCell<Option<(Pixmap, Option<Instant>)>> = const { RefCell::new(None) };
}

pub(super) fn leave(pix: &mut Pixmap) {
    LAST.with_borrow_mut(|last| {
        let Some((old, since)) = last else { return };
        let t = since.get_or_insert_with(Instant::now).elapsed().as_secs_f32() / 0.6;
        if t >= 1.0 || old.width() != pix.width() || old.height() != pix.height() {
            *last = None;
            return;
        }
        let k = 1.0 + 0.08 * ease(t);
        let (cx, cy) = (pix.width() as f32 / 2.0, pix.height() as f32 / 2.0);
        let paint = PixmapPaint { opacity: 1.0 - ease(t), quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        pix.draw_pixmap(0, 0, old.as_ref(), &paint, Transform::from_row(k, 0.0, 0.0, k, cx * (1.0 - k), cy * (1.0 - k)), None);
    });
}

const DIM: Rgba = [150, 154, 168, 255];
const BAR: Rgba = [50, 52, 64, 255];

/// How far a piece that starts `delay` seconds in has arrived, and how far it still has to rise.
fn arrive(t: f32, delay: f32) -> (f32, f32) {
    let k = ease(((t - delay) / 0.45).clamp(0.0, 1.0));
    (k, (1.0 - k) * 26.0)
}

fn fade(c: Rgba, k: f32) -> Rgba {
    [c[0], c[1], c[2], (c[3] as f32 * k) as u8]
}

impl Page<'_> {
    fn line_of(&mut self, t: &str, y: f32, size: f32, c: Rgba, bold: bool) {
        let (s, w) = (self.s, self.pix.width() as f32);
        self.text(t, 24.0 * s, y * s, w - 48.0 * s, size, c, bold, Some(Align::Center));
    }

    fn pill(&mut self, a: Area, label: &str, item: Option<Item>, k: f32) {
        let s = self.s;
        let [x, y, w, h] = a;
        if item.is_some() {
            canvas::face(&mut self.pix, a, h / 2.0, s, k);
            if self.hover == item {
                fill(&mut self.pix, a, h / 2.0, [255, 255, 255, 30]);
            }
        } else {
            fill(&mut self.pix, a, h / 2.0, fade([52, 54, 64, 255], k));
        }
        self.text(label, x, y + h / 2.0 - 10.0 * s, w, 15.0, fade(WHITE, k), true, Some(Align::Center));
        if let Some(i) = item {
            self.hits.push((a, i));
        }
    }

    /// The main button along the bottom, and the quiet line under it.
    fn footer(&mut self, high: f32, label: &str, item: Option<Item>, quiet: Option<(&str, Item)>, k: f32) {
        let (s, w) = (self.s, self.pix.width() as f32);
        self.pill([w / 2.0 - 150.0 * s, (high - 92.0) * s, 300.0 * s, 46.0 * s], label, item, k);
        if let Some((text, i)) = quiet {
            let c = if self.hover == Some(i) { WHITE } else { DIM };
            self.line_of(text, high - 34.0, 12.5, fade(c, k), false);
            self.hits.push(([w / 2.0 - 110.0 * s, (high - 40.0) * s, 220.0 * s, 28.0 * s], i));
        }
    }

    fn mark(&mut self, cx: f32, y: f32, size: f32, k: f32) {
        let icon = crate::mark::draw((size * self.s) as u32);
        let paint = PixmapPaint { opacity: k, ..Default::default() };
        self.pix.draw_pixmap((cx - icon.width() as f32 / 2.0) as i32, (y * self.s) as i32, icon.as_ref(), &paint, Transform::identity(), None);
    }

    fn welcome_step(&mut self, t: f32, high: f32) {
        let s = self.s;
        let w = self.pix.width() as f32;
        let (k, up) = arrive(t, 0.0);
        let breath = 1.0 + (t * 2.0).sin() * 0.025;
        crate::glow::draw(&mut self.pix, [w / 2.0 - 58.0 * s, (66.0 + up) * s, 116.0 * s, 116.0 * s], 58.0 * s, s, t, 0.5 * k, false);
        self.mark(w / 2.0, 76.0 + up - 48.0 * (breath - 1.0), 96.0 * breath, k);
        let (k, up) = arrive(t, 0.15);
        self.line_of("Welcome to Dictagram", 206.0 + up, 28.0, fade(WHITE, k), true);
        let (k, up) = arrive(t, 0.3);
        self.line_of("Speak, and your words are typed for you.", 248.0 + up, 14.5, fade(DIM, k), false);
        let points = [
            (Icon::Mic, "Tap or hold one key and talk, in any app"),
            (Icon::Power, "Everything stays on this PC, even offline"),
            (Icon::Globe, "Your languages, matched to your keyboard"),
        ];
        for (n, (icon, text)) in points.into_iter().enumerate() {
            let (k, up) = arrive(t, 0.5 + n as f32 * 0.18);
            if k <= 0.0 {
                continue;
            }
            let y = (296.0 + 60.0 * n as f32 + up) * s;
            let a = [w / 2.0 - 190.0 * s, y, 380.0 * s, 50.0 * s];
            fill(&mut self.pix, a, 25.0 * s, fade([12, 12, 15, 255], k));
            outline(&mut self.pix, a, 25.0 * s, fade([255, 255, 255, 30], k), s);
            self.tile(icon, a[0] + 14.0 * s, y + 10.0 * s);
            self.text(text, a[0] + 58.0 * s, y + 15.0 * s, 310.0 * s, 14.0, fade(WHITE, k), false, None);
        }
        let (k, _) = arrive(t, 1.0);
        self.footer(high, "Get started", Some(Item::Onboard(0)), None, k);
    }

    /// The models of the first run, as a list that scrolls between the heading and the button.
    fn choose_step(&mut self, m: &Model, o: &Onboard, high: f32, scroll: f32) -> f32 {
        let s = self.s;
        let t = o.since.elapsed().as_secs_f32();
        let w = self.pix.width() as f32;
        let fetching = o.step == 2;
        let (title, note) = if fetching {
            ("Getting your languages", "A slow or broken connection is fine: it carries on where it stopped.")
        } else {
            ("Choose your languages", "Picked from your keyboards. Change anything you like.")
        };
        let (k, up) = arrive(t, 0.0);
        self.line_of(title, 54.0 + up, 24.0, fade(WHITE, k), true);
        self.line_of(note, 90.0 + up, 13.0, fade(DIM, k), false);
        let mut list = if fetching { o.picked.clone() } else { o.offered.clone() };
        if o.more && !fetching {
            list.extend(m.packs.iter().map(|p| p.pack).filter(|p| !o.offered.contains(p)));
        }
        let (top, bottom) = (122.0 * s, (high - 160.0) * s);
        let x = w / 2.0 - 230.0 * s;
        let mut y = top + 4.0 * s - scroll;
        for (n, pack) in list.iter().enumerate() {
            let Some(p) = m.packs.iter().find(|p| p.pack == *pack) else { continue };
            let row_y = y;
            y += 70.0 * s;
            if row_y < top || row_y + 62.0 * s > bottom {
                continue;
            }
            let (k, up) = arrive(t, 0.08 * n.min(8) as f32);
            let a = [x, row_y + up * s, 460.0 * s, 62.0 * s];
            let on = o.picked.contains(pack);
            let done = matches!(p.state, State::Installed);
            fill(&mut self.pix, a, 20.0 * s, fade([12, 12, 15, 255], k));
            let edge = if on { [65, 156, 255, 190] } else { [255, 255, 255, 28] };
            outline(&mut self.pix, a, 20.0 * s, fade(edge, k), 1.4 * s);
            let pick = (!fetching && !done).then_some(Item::Pick(*pack));
            if pick.is_some() && self.hover == pick {
                fill(&mut self.pix, a, 20.0 * s, [255, 255, 255, 12]);
            }
            let (cx, cy) = (a[0] + 30.0 * s, a[1] + 31.0 * s);
            disc(&mut self.pix, cx, cy, 12.0 * s, fade(if done || on { BLUE } else { [52, 54, 64, 255] }, k));
            if done || on {
                line(&mut self.pix, (cx - 5.0 * s, cy), (cx - 1.5 * s, cy + 4.0 * s), fade(WHITE, k), 2.0 * s);
                line(&mut self.pix, (cx - 1.5 * s, cy + 4.0 * s), (cx + 6.0 * s, cy - 4.0 * s), fade(WHITE, k), 2.0 * s);
            }
            self.text(&p.title, a[0] + 56.0 * s, a[1] + 10.0 * s, 270.0 * s, 15.0, fade(WHITE, k), true, None);
            let detail = match &p.state {
                State::Installed => format!("Downloaded  \u{b7}  {}", mb(p.bytes as u64)),
                State::Failed(e) => e.clone(),
                State::Loading { .. } => progress_note(&p.state),
                State::Partial(have) => format!("{} of {} kept", mb(*have), mb(p.bytes as u64)),
                State::Missing if o.best.contains(pack) => format!("{}  \u{b7}  recommended for you", mb(p.bytes as u64)),
                State::Missing => mb(p.bytes as u64),
            };
            let detail = self.fit(&detail, 320.0 * s, 12.0);
            self.text(&detail, a[0] + 56.0 * s, a[1] + 33.0 * s, 330.0 * s, 12.0, fade(DIM, k), false, None);
            if let Some(i) = pick {
                self.hits.push((a, i));
            }
            if let State::Loading { done, total, .. } = p.state {
                let part = done as f32 / total.max(1) as f32;
                let bar = [a[0] + 56.0 * s, a[1] + 53.0 * s, 388.0 * s, 4.0 * s];
                fill(&mut self.pix, bar, 2.0 * s, BAR);
                fill(&mut self.pix, [bar[0], bar[1], (bar[2] * part).max(4.0 * s), bar[3]], 2.0 * s, BLUE);
            }
            if fetching && !done {
                let (right, item, _) = actions(&p.state, *pack);
                let label = match right { Right::Progress(_) => "Pause", Right::Pill(l) => l, _ => "" };
                if let Some(i) = item.filter(|_| !label.is_empty()) {
                    self.pill([a[0] + 366.0 * s, a[1] + 14.0 * s, 80.0 * s, 30.0 * s], label, Some(i), k);
                }
            }
        }
        let height = list.len() as f32 * 70.0 * s;
        let missing: u64 = m.packs.iter().filter(|p| o.picked.contains(&p.pack) && !matches!(p.state, State::Installed)).map(|p| p.bytes as u64).sum();
        let ready = m.packs.iter().any(|p| matches!(p.state, State::Installed));
        if fetching {
            let note = if ready { "The rest keeps downloading in the background." } else { "You can leave this to run. It will tell you when it is ready." };
            self.line_of(note, high - 130.0, 12.5, DIM, false);
            self.footer(high, "Continue", ready.then_some(Item::Onboard(6)), Some(("Set up later", Item::Onboard(3))), 1.0);
        } else {
            if o.offered.len() < m.packs.len() {
                let more = if o.more { "Show only mine" } else { "Show all languages" };
                let c = if self.hover == Some(Item::Onboard(4)) { WHITE } else { LINK };
                self.line_of(more, high - 148.0, 13.0, c, true);
                self.hits.push(([w / 2.0 - 90.0 * s, (high - 153.0) * s, 180.0 * s, 26.0 * s], Item::Onboard(4)));
            }
            let total = format!("Total download {}, including 6.5 MB of core files", mb(missing + CORE_BYTES));
            if missing > 0 {
                self.line_of(&total, high - 118.0, 12.0, DIM, false);
            }
            let label = if missing > 0 { "Download" } else { "Continue" };
            let go = (missing > 0 || ready).then_some(Item::Onboard(2));
            self.footer(high, label, go, Some(("Set up later", Item::Onboard(3))), 1.0);
        }
        // room for the wheel: how much of the list does not fit
        (height - (bottom - top) + 8.0 * s).max(0.0)
    }

    /// The key goes down, a voice is heard, words appear, the key comes up. Then again.
    fn learn_step(&mut self, m: &Model, t: f32, high: f32) {
        const SAID: &str = "Meet me at six, I will bring the photos.";
        let s = self.s;
        let w = self.pix.width() as f32;
        let key = crate::keys::talk_label(&m.talk);
        let name = key.clone().unwrap_or_default();
        let tapping = m.talk_mode == "tap";
        let (k, up) = arrive(t, 0.0);
        self.line_of("You are ready", 54.0 + up, 26.0, fade(WHITE, k), true);
        let waiting = m.capturing_talk;
        let hint = match m.talk.as_str() {
            _ if waiting => "Press the key or combination you want. Esc cancels",
            "rctrl" => "No Right Ctrl on your keyboard? Pick another key below",
            _ => "This is all there is to it",
        };
        self.line_of(hint, 92.0 + up, 13.5, fade(DIM, k), false);
        let c = (t - 0.6).max(0.0) % 6.0;
        let held = (0.6..4.2).contains(&c);
        let said = (((c - 1.0) / 2.8).clamp(0.0, 1.0) * SAID.len() as f32) as usize;
        // the text box the words land in
        let field = [w / 2.0 - 220.0 * s, 132.0 * s, 440.0 * s, 62.0 * s];
        fill(&mut self.pix, field, 18.0 * s, [12, 12, 15, 255]);
        let landed = c >= 4.2;
        outline(&mut self.pix, field, 18.0 * s, if landed { [76, 190, 110, 220] } else { [255, 255, 255, 34] }, 1.4 * s);
        let typed = if said == 0 { "Any text box".to_string() } else { format!("{}{}", &SAID[..said], if landed { "" } else { "|" }) };
        self.text(&typed, field[0] + 18.0 * s, field[1] + 20.0 * s, 410.0 * s, 15.0, if said == 0 { DIM } else { WHITE }, false, None);
        // the voice
        for i in 0..41 {
            let n = i as f32 / 40.0;
            let loud = if held { (i as f32 * 0.7 + t * 9.0).sin().abs() * (n * std::f32::consts::PI).sin() } else { 0.0 };
            let tall = (3.0 + 30.0 * loud) * s;
            let x = w / 2.0 + (i as f32 - 20.0) * 7.0 * s;
            let mix = |a: f32, b: f32| (a + (b - a) * n) as u8;
            fill(&mut self.pix, [x - 1.5 * s, 228.0 * s - tall / 2.0, 3.0 * s, tall], 1.5 * s, [mix(84.0, 162.0), mix(214.0, 124.0), mix(236.0, 255.0), if held { 240 } else { 90 }]);
        }
        // the key
        let sink = if held { 4.0 } else { 0.0 };
        let base = [w / 2.0 - 85.0 * s, 266.0 * s, 170.0 * s, 58.0 * s];
        fill(&mut self.pix, base, 16.0 * s, [8, 8, 10, 255]);
        let cap = [base[0], base[1] + (sink - 5.0) * s, base[2], base[3]];
        if held {
            canvas::face(&mut self.pix, cap, 16.0 * s, s, 1.0);
        } else {
            fill(&mut self.pix, cap, 16.0 * s, [52, 54, 64, 255]);
        }
        let shown = if waiting { "Press a key\u{2026}" } else { name.as_str() };
        self.text(shown, cap[0], cap[1] + 18.0 * s, cap[2], 16.0, WHITE, true, Some(Align::Center));
        // the picture of the key is a button too: people click it
        self.hits.push((base, Item::TalkCapture));
        let say = match (held, landed) {
            (true, _) if tapping => "Listening: speak",
            (true, _) => "Holding: speak",
            (_, true) if tapping => "Tap again: the words are typed",
            (_, true) => "Let go: the words are typed",
            _ if tapping => "Tap the key",
            _ => "Hold the key",
        };
        self.line_of(say, 336.0, 13.0, if landed { GREEN } else { LINK }, true);
        // another key, right here: not every keyboard has Right Ctrl
        let custom = !matches!(m.talk.as_str(), "rctrl" | "ralt" | "caps");
        let other = if custom && !waiting { name.as_str() } else { "Other\u{2026}" };
        let keys = [("Right Ctrl", m.talk == "rctrl", Item::TalkKey("rctrl")), ("Right Alt", m.talk == "ralt", Item::TalkKey("ralt")),
            ("Caps Lock", m.talk == "caps", Item::TalkKey("caps")), (other, custom || waiting, Item::TalkCapture)];
        for (n, (label, on, item)) in keys.into_iter().enumerate() {
            let a = [w / 2.0 + (n as f32 * 112.0 - 220.0) * s, 362.0 * s, 104.0 * s, 32.0 * s];
            if on {
                canvas::face(&mut self.pix, a, 16.0 * s, s, 1.0);
            } else {
                fill(&mut self.pix, a, 16.0 * s, [44, 46, 56, 255]);
            }
            if self.hover == Some(item) {
                fill(&mut self.pix, a, 16.0 * s, [255, 255, 255, 26]);
            }
            let label = self.fit(label, 96.0 * s, 13.0);
            self.text(&label, a[0], a[1] + 7.0 * s, a[2], 13.0, WHITE, true, Some(Align::Center));
            self.hits.push((a, item));
        }
        let tips = [
            (Icon::Swap, match (key, m.talk_mode.as_str()) {
                (None, _) => "Press it once to start, and again to finish".to_string(),
                (_, "double") => format!("Tap {name} twice to talk hands-free"),
                (_, "tap") => format!("Tap {name} again to finish"),
                (_, "hold") => format!("{name} listens only while you hold it"),
                _ => format!("Or tap {name} once to talk hands-free"),
            }),
            (Icon::Box, "Drop audio or video on Transcribe for subtitles".to_string()),
            (Icon::Reset, "Models and settings are one click away, any time".to_string()),
        ];
        // a short window has no room for tips
        for (n, (icon, text)) in tips.into_iter().enumerate() {
            let y = 408.0 + 44.0 * n as f32;
            let (k, up) = arrive(t, 0.4 + 0.2 * n as f32);
            if y + 40.0 > high - 96.0 || k <= 0.0 {
                continue;
            }
            self.tile(icon, w / 2.0 - 190.0 * s, (y + up) * s);
            self.text(&text, w / 2.0 - 146.0 * s, (y + up + 5.0) * s, 360.0 * s, 13.5, fade(WHITE, k), false, None);
        }
        self.footer(high, "Start using Dictagram", Some(Item::Onboard(5)), None, 1.0);
    }
}

/// The first-run window in place of Settings.
pub(super) fn draw(mut g: Page, m: &Model, o: &Onboard, scroll: f32) -> (Pixmap, Vec<(Area, Item)>, f32) {
    let s = g.s;
    let (w, h) = (g.pix.width() as f32, g.pix.height() as f32);
    let high = h / s;
    let t = o.since.elapsed().as_secs_f32();
    let mut overflow = 0.0;
    match o.step {
        0 => g.welcome_step(t, high),
        1 | 2 => overflow = g.choose_step(m, o, high, scroll),
        _ => g.learn_step(m, t, high),
    }
    // where you are: four dots, the current one stretched
    let now = o.step.min(3);
    let mut x = 24.0 * s;
    for n in 0..4u8 {
        let wide = if n == now { 22.0 } else { 8.0 } * s;
        fill(&mut g.pix, [x, 27.0 * s, wide, 8.0 * s], 4.0 * s, if n <= now { BLUE } else { [58, 60, 72, 255] });
        x += wide + 6.0 * s;
    }
    for (n, win) in [(0u8, '\u{E921}'), (2, '\u{E8BB}')] {
        let a = [w - (if n == 0 { 84.0 } else { 46.0 }) * s, 16.0 * s, 30.0 * s, 30.0 * s];
        let (cx, cy) = (a[0] + 15.0 * s, a[1] + 15.0 * s);
        disc(&mut g.pix, cx, cy, 14.0 * s, if g.hover == Some(Item::Win(n)) { if n == 2 { [229, 78, 70, 255] } else { [255, 255, 255, 40] } } else { [255, 255, 255, 14] });
        g.p.glyph(&mut g.pix, win, cx, cy, 10.0 * s, WHITE);
        g.hits.push((a, Item::Win(n)));
    }
    underlay(&mut g.pix, s);
    LAST.with_borrow_mut(|last| *last = Some((g.pix.clone(), None)));
    (g.pix, g.hits, h + overflow)
}
