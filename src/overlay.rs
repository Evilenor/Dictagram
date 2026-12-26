//! The dictation panel, measured from Telegram's (dp): pills, glowing text, bar, waving send button.
use std::f32::consts::TAU;

use cosmic_text::Align;
use tiny_skia::Pixmap;

use dictagram::asr::Kind;

use crate::canvas::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Hit { Gear, Language, Send, Pause, Cancel }

pub struct View {
    pub language: String,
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

fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> Rgba {
    let m = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0.0, 1.0)) as u8;
    [m(0), m(1), m(2), 255]
}

const WHITE: Rgba = [255, 255, 255, 255];
const BLUE: Rgba = [51, 157, 240, 255];
const PILL: Rgba = [24, 24, 27, 245];

/// A circle whose edge ripples with the voice.
fn blob(pix: &mut Pixmap, x: f32, y: f32, r: f32, amp: f32, phase: f32, c: Rgba) {
    let points: Vec<(f32, f32)> = (0..96).map(|i| {
        let a = i as f32 / 96.0 * TAU;
        let d = r + amp * 0.5 * ((3.0 * a + phase).sin() + (5.0 * a - phase * 1.4).sin());
        (x + d * a.cos(), y + d * a.sin())
    }).collect();
    polygon(pix, &points, c);
}

fn cog(pix: &mut Pixmap, x: f32, y: f32, r: f32, tooth: f32, c: Rgba) {
    let points: Vec<(f32, f32)> = (0..32).map(|i| {
        let a = (i as f32 - 0.5) / 32.0 * TAU;
        let d = if i % 4 < 2 { r } else { r - tooth };
        (x + d * a.cos(), y + d * a.sin())
    }).collect();
    polygon(pix, &points, c);
}

/// Draws the panel at scale `s` and returns it with the places that can be clicked.
pub fn draw(p: &mut Painter, v: &View, s: f32) -> (Pixmap, Vec<(Area, Hit)>) {
    let k = |x: f32| x * s;
    // while the accurate pass runs, a band of light sweeps over the words
    let busy = v.polishing || v.finishing;
    let sweep = (v.clock * 1.1).fract() * (v.words.len() as f32 + 8.0) - 4.0;
    let mut spans: Vec<(String, Rgba)> = v.words.iter().enumerate().map(|(i, (word, kind, join))| {
        let colour = if busy {
            mix([132, 146, 178], [205, 240, 255], 1.0 - (i as f32 - sweep).abs() / 4.0)
        } else if matches!(kind, Kind::Tail) { [96, 175, 246, 255] } else { WHITE };
        let space = if i > 0 && !join { " " } else { "" };
        (format!("{space}{word}"), colour)
    }).collect();
    if !v.message.is_empty() {
        spans = vec![(v.message.clone(), [255, 170, 150, 255])];
    } else if spans.is_empty() {
        let hint = if v.paused { "Paused" } else if v.finishing { "Writing…" } else { "Listening…" };
        spans = vec![(hint.to_string(), [150, 160, 182, 255])];
    } else if !v.finishing {
        let alpha = if (v.ms / 500) % 2 == 0 { 255 } else { 0 };
        spans.push(("|".to_string(), [96, 175, 246, alpha]));
    }
    let mut text = p.rich(&spans, k(16.0), k(270.0), false, None);
    let box_h = (text.height + k(18.0)).clamp(k(38.0), k(200.0));
    let box_y = k(48.0);
    let mid = box_y + box_h + k(28.0);
    let height = mid + k(58.0);
    let mut pix = Pixmap::new(k(396.0) as u32, height.ceil() as u32).expect("panel size");
    let mut hits = Vec::new();
    let cy = k(23.0);

    // gear
    let gx = k(25.0);
    disc(&mut pix, gx, cy, k(17.0), PILL);
    cog(&mut pix, gx, cy, k(10.0), k(2.4), WHITE);
    cog(&mut pix, gx, cy, k(8.2), k(2.2), PILL);
    ring(&mut pix, gx, cy, k(3.0), WHITE, k(1.6));
    hits.push(([gx - k(17.0), cy - k(17.0), k(34.0), k(34.0)], Hit::Gear));

    // language pill: globe, name, chevron
    let mut label = p.rich(&[(v.language.clone(), WHITE)], k(14.5), k(200.0), true, None);
    let pill = [k(49.0), k(6.0), label.width + k(62.0), k(34.0)];
    fill(&mut pix, pill, k(17.0), PILL);
    let ix = pill[0] + k(19.0);
    ring(&mut pix, ix, cy, k(8.0), WHITE, k(1.5));
    line(&mut pix, (ix - k(8.0), cy), (ix + k(8.0), cy), WHITE, k(1.3));
    outline(&mut pix, [ix - k(3.6), cy - k(8.0), k(7.2), k(16.0)], k(3.6), WHITE, k(1.3));
    let label_y = cy - label.height / 2.0;
    p.put(&mut pix, &mut label, pill[0] + k(33.0), label_y, 0.0, height);
    let ax = pill[0] + pill[2] - k(18.0);
    line(&mut pix, (ax - k(4.0), cy + k(2.0)), (ax, cy - k(2.0)), WHITE, k(1.6));
    line(&mut pix, (ax, cy - k(2.0)), (ax + k(4.0), cy + k(2.0)), WHITE, k(1.6));
    hits.push((pill, Hit::Language));

    // send-as-text pill
    if !v.words.is_empty() && !v.finishing {
        let send = [pill[0] + pill[2] + k(7.0), k(6.0), k(84.0), k(34.0)];
        fill(&mut pix, send, k(17.0), PILL);
        let bx = send[0] + k(21.0);
        ring(&mut pix, bx, cy, k(8.0), WHITE, k(1.5));
        line(&mut pix, (bx - k(6.0), cy + k(5.0)), (bx - k(8.0), cy + k(9.0)), WHITE, k(1.5));
        line(&mut pix, (bx - k(3.5), cy - k(2.0)), (bx + k(3.5), cy - k(2.0)), WHITE, k(1.3));
        line(&mut pix, (bx - k(3.5), cy + k(2.0)), (bx + k(1.0), cy + k(2.0)), WHITE, k(1.3));
        p.text(&mut pix, "Send", send[0] + k(37.0), cy - k(10.0), k(46.0), k(14.5), WHITE, true, None);
        hits.push((send, Hit::Send));
    }

    // live text in its glowing frame
    let frame = [k(8.0), box_y, k(304.0), box_h];
    // the frame breathes blue to violet while the text is being checked
    let pulse = if busy { (v.clock * 4.0).sin() * 0.5 + 0.5 } else { 0.0 };
    let glow = mix([40, 130, 215], [155, 90, 235], pulse);
    for i in (1..=8).rev() {
        let g = k(i as f32);
        outline(&mut pix, [frame[0] - g, box_y - g, frame[2] + 2.0 * g, box_h + 2.0 * g], k(19.0) + g, [glow[0], glow[1], glow[2], (40 / i) as u8], k(1.6));
    }
    fill(&mut pix, frame, k(19.0), [18, 23, 42, 244]);
    outline(&mut pix, frame, k(19.0), mix([48, 128, 182], [160, 115, 230], pulse), k(1.3));
    let view_h = box_h - k(18.0);
    let y = if text.height > view_h { box_y + k(9.0) - (text.height - view_h) } else { box_y + (box_h - text.height) / 2.0 };
    p.put(&mut pix, &mut text, k(25.0), y, box_y + k(4.0), box_y + box_h - k(4.0));

    // pause sits a fixed step above the frame's bottom, as in Telegram
    let (px, py) = (k(334.0), box_y + box_h - k(42.0));
    disc(&mut pix, px, py, k(16.0), [52, 57, 88, 225]);
    if v.paused {
        polygon(&mut pix, &[(px - k(4.0), py - k(7.0)), (px + k(7.0), py), (px - k(4.0), py + k(7.0))], WHITE);
    } else {
        fill(&mut pix, [px - k(5.0), py - k(6.0), k(3.5), k(12.0)], k(1.5), WHITE);
        fill(&mut pix, [px + k(1.5), py - k(6.0), k(3.5), k(12.0)], k(1.5), WHITE);
    }
    hits.push(([px - k(18.0), py - k(18.0), k(36.0), k(36.0)], Hit::Pause));

    // bottom bar
    fill(&mut pix, [k(8.0), mid - k(20.0), k(310.0), k(40.0)], k(20.0), PILL);
    let blink = if v.paused || (v.ms / 600) % 2 == 0 { 255 } else { 90 };
    disc(&mut pix, k(31.0), mid, k(5.5), [229, 83, 75, blink]);
    let timer = format!("{}:{:02},{}", v.ms / 60_000, v.ms / 1000 % 60, v.ms / 100 % 10);
    p.text(&mut pix, &timer, k(48.0), mid - k(10.0), k(80.0), k(14.5), WHITE, true, None);
    p.text(&mut pix, "Cancel", k(130.0), mid - k(10.0), k(100.0), k(15.0), BLUE, true, Some(Align::Center));
    hits.push(([k(140.0), mid - k(20.0), k(80.0), k(40.0)], Hit::Cancel));

    // send button and its two waves
    let (bx, level, t) = (k(338.0), v.level.clamp(0.0, 1.0), v.ms as f32 / 1000.0);
    if !v.paused && !v.finishing {
        blob(&mut pix, bx, mid, k(43.0 + 8.0 * level), k(2.0 + 4.0 * level), t * 3.0, [51, 157, 240, 70]);
        blob(&mut pix, bx, mid, k(39.0 + 6.0 * level), k(1.5 + 3.0 * level), 2.0 - t * 4.0, [51, 157, 240, 125]);
    }
    disc(&mut pix, bx, mid, k(35.0), BLUE);
    let (x, y) = (bx + k(1.0), mid);
    polygon(&mut pix, &[(x - k(10.0), y - k(11.0)), (x + k(14.0), y), (x - k(10.0), y + k(11.0)), (x - k(7.0), y + k(2.0)), (x + k(3.0), y), (x - k(7.0), y - k(2.0))], WHITE);
    hits.push(([bx - k(35.0), mid - k(35.0), k(70.0), k(70.0)], Hit::Send));

    (pix, hits)
}
