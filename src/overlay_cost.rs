//! What one frame of the phone's popup costs, part by part, at a small phone's size (720 px, 1.75x).
//! `cargo test --release --bin Dictagram popup_cost -- --ignored --nocapture`

use std::time::Instant;

use tiny_skia::Pixmap;

use super::*;

fn time(name: &str, mut f: impl FnMut(u32)) {
    f(0); // what is cached is paid once, not counted
    let from = Instant::now();
    for i in 1..=60 {
        f(i);
    }
    println!("{name:<28} {:>7.2} ms", from.elapsed().as_secs_f64() * 1000.0 / 60.0);
}

#[test]
#[ignore = "a measurement"]
fn popup_cost() {
    let s = 1.75f32;
    let mut p = Painter::new();
    let words: Vec<(String, Kind, bool)> = "من دارم با کیبورد حرف می‌زنم و this is a long sentence with English words که ببینیم چقدر طول می‌کشه "
        .split_whitespace().cycle().take(60).map(|w| (w.to_string(), Kind::Final, false)).collect();
    let mut view = View {
        made: Vec::new(),
        commands: Vec::new(),
        language: "Persian".into(), was: String::new(), swap: 1.0, age: 2.0, copied: false, words,
        ms: 12_000, level: 0.5, paused: false, finishing: false, polishing: false, clock: 2.0,
        message: String::new(), update: false,
    };
    let phone = Phone { width: 720.0 / s, lines: 3.0, into: String::new(), code: String::new(), translated: String::new() };
    time("whole frame, 60 words", |i| {
        view.level = 0.2 + (i % 7) as f32 * 0.1;
        draw_phone(&mut p, &view, s, &phone);
    });
    // as a phone sees it: frames 33 ms apart under a changing voice, only the drawing counted
    let mut spent = 0.0;
    for i in 0..45 {
        std::thread::sleep(std::time::Duration::from_millis(33));
        view.level = [0.1, 0.5, 0.9, 0.4, 0.2][i / 3 % 5];
        view.ms += 33;
        let from = Instant::now();
        draw_phone(&mut p, &view, s, &phone);
        spent += from.elapsed().as_secs_f64();
    }
    println!("{:<28} {:>7.2} ms", "whole frame, paced", spent * 1000.0 / 45.0);
    let words = std::mem::take(&mut view.words);
    time("whole frame, no words", |i| {
        view.level = 0.2 + (i % 7) as f32 * 0.1;
        draw_phone(&mut p, &view, s, &phone);
    });
    let spans: Vec<(String, Rgba)> = words.iter().map(|w| (format!(" {}", w.0), WHITE)).collect();
    time("shaping 60 words", |_| {
        p.lines(&spans, 18.0 * s, LINE * s, 307.0 * s);
    });
    time("shaping 5 short labels", |_| {
        for name in ["Persian", "Detecting", "Translate", "FA", "English"] {
            p.rich(&[(name.to_string(), WHITE)], 15.0 * s, 220.0 * s, true, None);
        }
    });
    let mut pix = Pixmap::new(720, 529).unwrap();
    let field = [10.0, 91.0, 598.0, 154.0];
    time("glow", |i| glow::draw(&mut pix, field, 22.0 * s, s, i as f32 * 0.05, 0.5, false));
    time("send button (mark)", |i| crate::mark::button(&mut pix, 620.0, 300.0, 33.0 * s, 0.5, i as f32 * 0.05));
    time("3 icons (png)", |_| {
        stamp(&mut pix, include_bytes!("../assets/telegram/settings.png"), 40.0, 40.0, 38.0, WHITE);
        stamp(&mut pix, include_bytes!("../assets/telegram/globe.png"), 90.0, 40.0, 33.0, WHITE);
        stamp(&mut pix, include_bytes!("../assets/telegram/copy.png"), 140.0, 40.0, 33.0, WHITE);
    });
    time("468 dots", |_| {
        for i in 0..468 {
            disc(&mut pix, 20.0 + (i % 52) as f32 * 6.0, 300.0 + (i / 52) as f32 * 5.6, 2.0, [88, 168, 243, 200]);
        }
    });
    time("new picture + copy", |_| {
        let a = Pixmap::new(720, 529).unwrap();
        pix.data_mut().copy_from_slice(a.data());
    });
}
