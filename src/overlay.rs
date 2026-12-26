//! The dictation panel, laid out like Telegram's: pills, glowing live text, timer / Cancel / send.
use cosmic_text::Align;
use tiny_skia::Pixmap;

use dictagram::asr::Kind;

use crate::canvas::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Hit {
    Gear,
    Language,
    Send,
    Pause,
    Cancel,
}

pub struct View {
    pub language: String,
    pub words: Vec<(String, Kind, bool)>,
    pub ms: u128,
    pub level: f32,
    pub paused: bool,
    pub finishing: bool,
    pub message: String,
}

const W: f32 = 440.0;
const WHITE: Rgba = [255, 255, 255, 255];
const GREY: Rgba = [140, 148, 160, 255];
const BLUE: Rgba = [42, 156, 240, 255];
const CHIP: Rgba = [38, 39, 43, 255];

/// Draws the panel at scale `s` and returns it with the places that can be clicked.
pub fn draw(p: &mut Painter, v: &View, s: f32) -> (Pixmap, Vec<(Area, Hit)>) {
    let k = |x: f32| x * s;
    let mut spans: Vec<(String, Rgba)> = Vec::new();
    for (i, (word, kind, join)) in v.words.iter().enumerate() {
        let colour = match kind {
            Kind::Final => WHITE,
            Kind::Open => [214, 222, 236, 255],
            Kind::Tail => [146, 160, 184, 255],
        };
        let space = if i > 0 && !join { " " } else { "" };
        spans.push((format!("{space}{word}"), colour));
    }
    if !v.message.is_empty() {
        spans = vec![(v.message.clone(), [255, 170, 150, 255])];
    } else if spans.is_empty() {
        let hint = if v.paused { "Paused" } else if v.finishing { "Writing…" } else { "Listening…" };
        spans = vec![(hint.to_string(), [143, 180, 255, 255])];
    }
    let mut text = p.rich(&spans, k(17.0), k(320.0), false, None);
    let box_h = (text.height + k(30.0)).clamp(k(62.0), k(232.0));
    let box_y = k(62.0);
    let bar_y = box_y + box_h + k(14.0);
    let height = bar_y + k(84.0);
    let mut pix = Pixmap::new(k(W) as u32, height.ceil() as u32).expect("panel size");
    let mut hits = Vec::new();

    // gear
    let (gx, gy) = (k(36.0), k(32.0));
    island(&mut pix, [gx - k(20.0), gy - k(20.0), k(40.0), k(40.0)], k(20.0), s);
    ring(&mut pix, gx, gy, k(7.0), WHITE, k(1.8));
    ring(&mut pix, gx, gy, k(2.4), WHITE, k(1.6));
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        line(&mut pix, (gx + a.cos() * k(7.5), gy + a.sin() * k(7.5)), (gx + a.cos() * k(10.0), gy + a.sin() * k(10.0)), WHITE, k(2.6));
    }
    hits.push(([gx - k(20.0), gy - k(20.0), k(40.0), k(40.0)], Hit::Gear));

    // language pill
    let mut label = p.rich(&[(format!("{}  ▾", v.language), WHITE)], k(15.0), k(220.0), true, None);
    let pill = [k(66.0), k(12.0), label.width + k(52.0), k(40.0)];
    island(&mut pix, pill, k(20.0), s);
    let (cx, cy) = (pill[0] + k(22.0), k(32.0));
    ring(&mut pix, cx, cy, k(8.0), WHITE, k(1.5));
    line(&mut pix, (cx - k(8.0), cy), (cx + k(8.0), cy), WHITE, k(1.3));
    outline(&mut pix, [cx - k(3.8), cy - k(8.0), k(7.6), k(16.0)], k(3.8), WHITE, k(1.3));
    let bottom = height;
    let label_y = k(32.0) - label.height / 2.0;
    p.put(&mut pix, &mut label, pill[0] + k(38.0), label_y, 0.0, bottom);
    hits.push((pill, Hit::Language));

    // send pill
    if !v.words.is_empty() && !v.finishing {
        let send = [pill[0] + pill[2] + k(10.0), k(12.0), k(96.0), k(40.0)];
        island(&mut pix, send, k(20.0), s);
        outline(&mut pix, [send[0] + k(16.0), k(24.0), k(17.0), k(14.0)], k(5.0), WHITE, k(1.6));
        line(&mut pix, (send[0] + k(20.0), k(38.0)), (send[0] + k(18.0), k(42.0)), WHITE, k(1.6));
        p.text(&mut pix, "Send", send[0] + k(42.0), k(21.0), k(60.0), k(15.0), WHITE, true, None);
        hits.push((send, Hit::Send));
    }

    // live text with its blue glow
    let frame = [k(16.0), box_y, k(W - 88.0), box_h];
    for i in (1..=6).rev() {
        let g = k(i as f32 * 1.3);
        outline(&mut pix, [frame[0] - g, frame[1] - g, frame[2] + 2.0 * g, frame[3] + 2.0 * g], k(20.0) + g, if i > 3 { [142, 91, 255, (60 / i) as u8] } else { [47, 123, 255, (60 / i) as u8] }, k(2.0));
    }
    fill(&mut pix, frame, k(20.0), [25, 29, 44, 255]);
    outline(&mut pix, frame, k(20.0), [47, 184, 255, 210], k(1.4));
    let (top, view_h) = (box_y + k(12.0), box_h - k(24.0));
    let scroll = (text.height - view_h).max(0.0); // the newest lines stay in sight
    let y = if scroll > 0.0 { top - scroll } else { box_y + (box_h - text.height) / 2.0 };
    let (clip_top, clip_bottom) = (box_y + k(6.0), box_y + box_h - k(6.0));
    p.put(&mut pix, &mut text, frame[0] + k(16.0), y, clip_top, clip_bottom);

    // pause
    let (px, py) = (k(W - 38.0), box_y + box_h / 2.0);
    island(&mut pix, [px - k(20.0), py - k(20.0), k(40.0), k(40.0)], k(20.0), s);
    if v.paused {
        polygon(&mut pix, &[(px - k(5.0), py - k(8.0)), (px + k(8.0), py), (px - k(5.0), py + k(8.0))], WHITE);
    } else {
        fill(&mut pix, [px - k(6.0), py - k(8.0), k(4.0), k(16.0)], k(1.5), WHITE);
        fill(&mut pix, [px + k(2.0), py - k(8.0), k(4.0), k(16.0)], k(1.5), WHITE);
    }
    hits.push(([px - k(20.0), py - k(20.0), k(40.0), k(40.0)], Hit::Pause));

    // bottom bar
    let mid = bar_y + k(34.0);
    island(&mut pix, [k(16.0), mid - k(25.0), k(W - 70.0), k(50.0)], k(25.0), s);
    let blink = if v.paused || (v.ms / 600) % 2 == 0 { 255 } else { 110 };
    disc(&mut pix, k(40.0), mid, k(5.0), [229, 83, 75, blink]);
    let timer = format!("{}:{:02},{}", v.ms / 60_000, v.ms / 1000 % 60, v.ms / 100 % 10);
    p.text(&mut pix, &timer, k(54.0), mid - k(12.0), k(100.0), k(15.0), WHITE, true, None);
    p.text(&mut pix, "Cancel", k(140.0), mid - k(12.0), k(W - 280.0), k(15.5), BLUE, true, Some(Align::Center));
    hits.push(([k(170.0), mid - k(22.0), k(100.0), k(44.0)], Hit::Cancel));

    // send button with its wave
    let (bx, by) = (k(W - 56.0), mid);
    disc(&mut pix, bx, by, k(36.0) + k(12.0) * v.level, [42, 156, 240, 60]);
    disc(&mut pix, bx, by, k(34.0) + k(6.0) * v.level, [42, 156, 240, 90]);
    disc(&mut pix, bx, by, k(32.0), BLUE);
    polygon(&mut pix, &[(bx - k(11.0), by - k(12.0)), (bx + k(15.0), by), (bx - k(11.0), by + k(12.0)), (bx - k(7.0), by + k(2.0)), (bx + k(3.0), by), (bx - k(7.0), by - k(2.0))], WHITE);
    hits.push(([bx - k(34.0), by - k(34.0), k(68.0), k(68.0)], Hit::Send));

    (pix, hits)
}


/// Telegram's floating glass: translucent fill and a hairline rim.
fn island(pix: &mut Pixmap, a: Area, r: f32, s: f32) {
    fill(pix, a, r, [36, 41, 50, 238]);
    outline(pix, a, r, [255, 255, 255, 38], s);
}
