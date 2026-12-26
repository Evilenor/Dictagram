//! The dictation panel, measured from Telegram's (dp), in liquid glass.
use std::f32::consts::TAU;

use cosmic_text::Align;
use tiny_skia::Pixmap;

use dictagram::asr::Kind;

use crate::canvas::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Hit { Gear, Language, Send, Copy, Pause, Cancel }

pub struct View {
    pub language: String,
    /// The language shown before this one, and how far the change has animated (0..1).
    pub was: String,
    pub swap: f32,
    /// Seconds the panel has been open.
    pub age: f32,
    pub copied: bool,
    pub words: Vec<(String, Kind, bool)>,
    pub ms: u128,
    pub level: f32,
    pub paused: bool,
    pub finishing: bool,
    pub polishing: bool,
    /// Seconds since the last state change; drives the animations.
    pub clock: f32,
    pub message: String,
}

/// What the window will cover: the backdrop, the screen x of its centre and y of its bottom edge.
pub type Behind<'a> = Option<(&'a Backdrop, i32, i32)>;

/// Width of the panel and its height at the tallest, in dp.
pub const WIDTH: f32 = 396.0;
pub const TALLEST: f32 = 338.0;

const WHITE: Rgba = [255, 255, 255, 255];
const BLUE: Rgba = [51, 157, 240, 255];
const LINK: Rgba = [105, 190, 255, 255];
const PILL: Glass = Glass { tint: [18, 20, 27], body: 0.66, shadow: 0.34 };
const BAR: Glass = Glass { tint: [18, 20, 27], body: 0.73, shadow: 0.34 };
const FIELD: Glass = Glass { tint: [13, 18, 40], body: 0.76, shadow: 0.0 };
const PAUSE: Glass = Glass { tint: [52, 57, 90], body: 0.72, shadow: 0.34 };
const SEND: Glass = Glass { tint: [44, 148, 240], body: 0.90, shadow: 0.40 };
const NOTE: Glass = Glass { tint: [20, 22, 28], body: 0.74, shadow: 0.40 };

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> Rgba {
    let m = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0.0, 1.0)) as u8;
    [m(0), m(1), m(2), 255]
}

/// The screen position of a `w` by `h` window standing on the anchor of `behind`.
fn placed<'a>(behind: Behind<'a>, w: u32, h: u32) -> Option<(&'a Backdrop, f32, f32)> {
    behind.map(|(b, centre, bottom)| (b, (centre - w as i32 / 2) as f32, (bottom - h as i32) as f32))
}

/// A circle whose edge ripples with the voice.
fn blob(pix: &mut Pixmap, x: f32, y: f32, r: f32, amp: f32, phase: f32, c: Rgba) {
    let points: Vec<(f32, f32)> = (0..96).map(|i| {
        let a = i as f32 / 96.0 * TAU;
        let d = r + amp * 0.5 * ((3.0 * a + phase).sin() + (5.0 * a - phase * 1.4).sin());
        (x + d * a.cos(), y + d * a.sin())
    }).collect();
    polygon(pix, &points, c);
}

fn cog(pix: &mut Pixmap, x: f32, y: f32, r: f32, tooth: f32, width: f32) {
    let points: Vec<(f32, f32)> = (0..32).map(|i| {
        let a = (i as f32 - 0.5) / 32.0 * TAU;
        let d = if i % 4 < 2 { r } else { r - tooth };
        (x + d * a.cos(), y + d * a.sin())
    }).collect();
    stroke_polygon(pix, &points, WHITE, width);
}

/// Draws the panel at scale `s` and returns it with the places that can be clicked.
pub fn draw(p: &mut Painter, v: &View, s: f32, behind: Behind) -> (Pixmap, Vec<(Area, Hit)>) {
    let k = |x: f32| x * s;
    // while the accurate pass runs, a band of light sweeps over the words
    let busy = v.polishing || v.finishing;
    let sweep = (v.clock * 1.1).fract() * (v.words.len() as f32 + 8.0) - 4.0;
    let mut spans: Vec<(String, Rgba)> = v.words.iter().enumerate().map(|(i, (word, kind, join))| {
        let colour = if busy {
            mix([140, 154, 186], [210, 242, 255], 1.0 - (i as f32 - sweep).abs() / 4.0)
        } else if matches!(kind, Kind::Tail) { [120, 192, 255, 255] } else { WHITE };
        let space = if i > 0 && !join { " " } else { "" };
        (format!("{space}{word}"), colour)
    }).collect();
    if !v.message.is_empty() {
        spans = vec![(v.message.clone(), [255, 170, 150, 255])];
    } else if spans.is_empty() {
        let hint = if v.paused { "Paused" } else if v.finishing { "Writing\u{2026}" } else { "Listening\u{2026}" };
        spans = vec![(hint.to_string(), [170, 180, 204, 255])];
    } else if !v.finishing {
        let on = (v.ms / 500) % 2 == 0;
        spans.push(("|".to_string(), if on { [120, 192, 255, 255] } else { BLANK }));
    }
    let mut text = p.rich(&spans, k(16.0), k(270.0), false, None);
    let box_h = (text.height + k(18.0)).clamp(k(38.0), k(200.0));
    let box_y = k(50.0);
    let mid = box_y + box_h + k(30.0);
    let height = mid + k(58.0);
    let mut pix = Pixmap::new(k(WIDTH) as u32, height.ceil() as u32).expect("panel size");
    let seen = placed(behind, pix.width(), pix.height());
    let mut hits = Vec::new();
    let cy = k(23.0);

    // gear
    let gx = k(25.0);
    glass(&mut pix, seen, [gx - k(17.0), cy - k(17.0), k(34.0), k(34.0)], k(17.0), &PILL, s);
    cog(&mut pix, gx, cy, k(9.6), k(2.4), k(1.5));
    ring(&mut pix, gx, cy, k(3.0), WHITE, k(1.5));
    hits.push(([gx - k(17.0), cy - k(17.0), k(34.0), k(34.0)], Hit::Gear));

    // language pill: globe, name, chevron; a new language rolls in from below
    let t = 1.0 - v.swap.clamp(0.0, 1.0);
    let ease = 1.0 - t * t * t;
    let from = [70, 76, 92];
    let mut new = p.rich(&[(v.language.clone(), mix(from, [255, 255, 255], ease))], k(14.5), k(220.0), true, None);
    let mut old = p.rich(&[(v.was.clone(), mix(from, [255, 255, 255], 1.0 - ease))], k(14.5), k(220.0), true, None);
    let label_w = if v.was.is_empty() { new.width } else { old.width + (new.width - old.width) * ease };
    let pill = [k(49.0), k(6.0), label_w + k(62.0), k(34.0)];
    glass(&mut pix, seen, pill, k(17.0), &PILL, s);
    let ix = pill[0] + k(19.0);
    ring(&mut pix, ix, cy, k(8.0), WHITE, k(1.5));
    line(&mut pix, (ix - k(8.0), cy), (ix + k(8.0), cy), WHITE, k(1.3));
    outline(&mut pix, [ix - k(3.6), cy - k(8.0), k(7.2), k(16.0)], k(3.6), WHITE, k(1.3));
    let (clip_top, clip_bottom) = (pill[1] + k(3.0), pill[1] + pill[3] - k(3.0));
    let label_y = cy - new.height / 2.0;
    p.put(&mut pix, &mut new, pill[0] + k(33.0), label_y + k(20.0) * (1.0 - ease), clip_top, clip_bottom);
    if v.swap < 1.0 && !v.was.is_empty() {
        p.put(&mut pix, &mut old, pill[0] + k(33.0), label_y - k(20.0) * ease, clip_top, clip_bottom);
        outline(&mut pix, pill, k(17.0), [90, 190, 255, (230.0 * t) as u8], k(1.6));
    }
    let ax = pill[0] + pill[2] - k(18.0);
    line(&mut pix, (ax - k(4.0), cy + k(2.0)), (ax, cy - k(2.0)), WHITE, k(1.6));
    line(&mut pix, (ax, cy - k(2.0)), (ax + k(4.0), cy + k(2.0)), WHITE, k(1.6));
    hits.push((pill, Hit::Language));

    // send-as-text pill and copy button
    if !v.words.is_empty() && !v.finishing {
        // a long language name squeezes this pill down to its icon
        let room = k(WIDTH) - (pill[0] + pill[2]) - k(56.0);
        let full = room >= k(84.0);
        let send = [pill[0] + pill[2] + k(7.0), k(6.0), if full { k(84.0) } else { k(34.0) }, k(34.0)];
        glass(&mut pix, seen, send, k(17.0), &PILL, s);
        let bx = send[0] + if full { k(21.0) } else { k(17.0) };
        ring(&mut pix, bx, cy, k(8.0), WHITE, k(1.5));
        line(&mut pix, (bx - k(6.0), cy + k(5.0)), (bx - k(8.0), cy + k(9.0)), WHITE, k(1.5));
        line(&mut pix, (bx - k(3.5), cy - k(2.0)), (bx + k(3.5), cy - k(2.0)), WHITE, k(1.3));
        line(&mut pix, (bx - k(3.5), cy + k(2.0)), (bx + k(1.0), cy + k(2.0)), WHITE, k(1.3));
        if full {
            p.text(&mut pix, "Send", send[0] + k(37.0), cy - k(10.0), k(46.0), k(14.5), WHITE, true, None);
        }
        hits.push((send, Hit::Send));

        let c = send[0] + send[2] + k(24.0);
        let area = [c - k(17.0), cy - k(17.0), k(34.0), k(34.0)];
        glass(&mut pix, seen, area, k(17.0), &PILL, s);
        if v.copied {
            let green = [70, 215, 120, 255];
            line(&mut pix, (c - k(6.0), cy), (c - k(2.0), cy + k(4.0)), green, k(2.0));
            line(&mut pix, (c - k(2.0), cy + k(4.0)), (c + k(6.0), cy - k(4.0)), green, k(2.0));
        } else {
            // the front sheet, and the two edges of the one behind that show
            outline(&mut pix, [c - k(7.0), cy - k(3.0), k(10.0), k(11.0)], k(2.5), WHITE, k(1.4));
            line(&mut pix, (c - k(3.0), cy - k(5.0)), (c - k(1.0), cy - k(7.0)), WHITE, k(1.4));
            line(&mut pix, (c - k(1.0), cy - k(7.0)), (c + k(5.0), cy - k(7.0)), WHITE, k(1.4));
            line(&mut pix, (c + k(5.0), cy - k(7.0)), (c + k(7.0), cy - k(5.0)), WHITE, k(1.4));
            line(&mut pix, (c + k(7.0), cy - k(5.0)), (c + k(7.0), cy + k(2.0)), WHITE, k(1.4));
            line(&mut pix, (c + k(7.0), cy + k(2.0)), (c + k(5.0), cy + k(4.0)), WHITE, k(1.4));
        }
        hits.push((area, Hit::Copy));
    }

    // live text in its glowing frame
    let frame = [k(8.0), box_y, k(304.0), box_h];
    // blue while listening, breathing to violet while the text is being checked
    let pulse = if busy { (v.clock * 4.0).sin() * 0.5 + 0.5 } else { 0.0 };
    let glow = mix([40, 140, 235], [155, 90, 235], pulse);
    let voice = if v.paused { 0.0 } else { v.level.clamp(0.0, 1.0) };
    for i in (1..=10).rev() {
        let g = k(i as f32);
        let near = 1.0 - i as f32 / 11.0;
        let a = (46.0 * near * near * (0.75 + 0.9 * voice)).min(255.0) as u8;
        outline(&mut pix, [frame[0] - g, box_y - g, frame[2] + 2.0 * g, box_h + 2.0 * g], k(19.0) + g, [glow[0], glow[1], glow[2], a], k(1.7));
    }
    glass(&mut pix, seen, frame, k(19.0), &FIELD, s);
    for i in 1..=5 {
        let g = k(i as f32);
        outline(&mut pix, [frame[0] + g, box_y + g, frame[2] - 2.0 * g, box_h - 2.0 * g], (k(19.0) - g).max(k(8.0)), [glow[0], glow[1], glow[2], (30 / i) as u8], k(1.2));
    }
    // a light travels round the rim
    sheen(&mut pix, frame, k(19.0), [120, 222, 255, 255], [glow[0], glow[1], glow[2], 110], v.age * 1.7, k(1.5));
    let view_h = box_h - k(18.0);
    let y = if text.height > view_h { box_y + k(9.0) - (text.height - view_h) } else { box_y + (box_h - text.height) / 2.0 };
    p.put(&mut pix, &mut text, k(25.0), y, box_y + k(4.0), box_y + box_h - k(4.0));

    // pause sits a fixed step above the frame's bottom, as in Telegram
    let (px, py) = (k(334.0), box_y + box_h - k(42.0).min(box_h - k(17.0)));
    glass(&mut pix, seen, [px - k(16.0), py - k(16.0), k(32.0), k(32.0)], k(16.0), &PAUSE, s);
    if v.paused {
        polygon(&mut pix, &[(px - k(4.0), py - k(7.0)), (px + k(7.0), py), (px - k(4.0), py + k(7.0))], WHITE);
    } else {
        fill(&mut pix, [px - k(5.0), py - k(6.0), k(3.5), k(12.0)], k(1.5), WHITE);
        fill(&mut pix, [px + k(1.5), py - k(6.0), k(3.5), k(12.0)], k(1.5), WHITE);
    }
    hits.push(([px - k(18.0), py - k(18.0), k(36.0), k(36.0)], Hit::Pause));

    // bottom bar
    glass(&mut pix, seen, [k(8.0), mid - k(20.0), k(310.0), k(40.0)], k(20.0), &BAR, s);
    let blink = if v.paused || (v.ms / 600) % 2 == 0 { 255 } else { 90 };
    disc(&mut pix, k(31.0), mid, k(5.5), [240, 90, 82, blink]);
    let timer = format!("{}:{:02},{}", v.ms / 60_000, v.ms / 1000 % 60, v.ms / 100 % 10);
    p.text(&mut pix, &timer, k(48.0), mid - k(10.0), k(80.0), k(14.5), WHITE, true, None);
    p.text(&mut pix, "Cancel", k(130.0), mid - k(10.0), k(100.0), k(15.0), LINK, true, Some(Align::Center));
    hits.push(([k(140.0), mid - k(20.0), k(80.0), k(40.0)], Hit::Cancel));

    // send button and its two waves
    let (bx, t) = (k(338.0), v.ms as f32 / 1000.0);
    if !v.paused && !v.finishing {
        blob(&mut pix, bx, mid, k(43.0 + 8.0 * voice), k(2.0 + 4.0 * voice), t * 3.0, [51, 157, 240, 60]);
        blob(&mut pix, bx, mid, k(39.0 + 6.0 * voice), k(1.5 + 3.0 * voice), 2.0 - t * 4.0, [51, 157, 240, 110]);
    }
    disc(&mut pix, bx, mid, k(35.0), BLUE);
    glass(&mut pix, None, [bx - k(35.0), mid - k(35.0), k(70.0), k(70.0)], k(35.0), &SEND, s);
    let (x, y) = (bx + k(1.0), mid);
    polygon(&mut pix, &[(x - k(10.0), y - k(11.0)), (x + k(14.0), y), (x - k(10.0), y + k(11.0)), (x - k(7.0), y + k(2.0)), (x + k(3.0), y), (x - k(7.0), y - k(2.0))], WHITE);
    hits.push(([bx - k(35.0), mid - k(35.0), k(70.0), k(70.0)], Hit::Send));

    (pix, hits)
}

/// The small note that says where the text went.
pub fn toast(p: &mut Painter, message: &str, s: f32, behind: Behind) -> Pixmap {
    let k = |x: f32| x * s;
    let mut text = p.rich(&[(message.to_string(), WHITE)], k(13.5), k(420.0), true, None);
    let body = [k(14.0), k(12.0), text.width + k(58.0), k(40.0)];
    let mut pix = Pixmap::new((body[2] + k(28.0)).ceil() as u32, k(68.0) as u32).expect("toast size");
    let seen = placed(behind, pix.width(), pix.height());
    glass(&mut pix, seen, body, k(20.0), &NOTE, s);
    let (cx, cy) = (body[0] + k(21.0), body[1] + k(20.0));
    disc(&mut pix, cx, cy, k(10.0), [52, 199, 89, 255]);
    line(&mut pix, (cx - k(4.5), cy), (cx - k(1.2), cy + k(3.2)), WHITE, k(1.8));
    line(&mut pix, (cx - k(1.2), cy + k(3.2)), (cx + k(4.8), cy - k(3.2)), WHITE, k(1.8));
    let (x, y, bottom) = (body[0] + k(40.0), cy - text.height / 2.0, pix.height() as f32);
    p.put(&mut pix, &mut text, x, y, 0.0, bottom);
    pix
}
