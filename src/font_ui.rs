//! The "Font" page, inside Dictation's Text settings.
use std::sync::Arc;
use std::sync::atomic::Ordering::{Relaxed, SeqCst};

use tiny_skia::{PixmapPaint, Transform};

use super::*;
use crate::fonts::{self, Sheet};

const ROW: f32 = 46.0;

impl Page<'_> {
    pub(super) fn font_page(&mut self, f: &Sheet) {
        self.font_head(f);
        self.font_preview();
        if !f.current.is_empty() {
            let uses = [("Dictated words", !f.all, Item::FontAll(false)), ("The whole window", f.all, Item::FontAll(true))];
            let note = if f.all { "Every label is written with it too" } else { "The panel, your history and your words" };
            self.chips("Use it for", note, &uses);
        }
        self.search(&f.query, "Type to search your fonts");
        self.font_mine(f);
        self.font_installed(f);
    }

    fn font_head(&mut self, f: &Sheet) {
        let (s, x, wide, y) = (self.s, self.x, self.w, self.y);
        self.card([x, y, wide, 66.0 * s], 22.0);
        let back = [x + 12.0 * s, y + 17.0 * s, 32.0 * s, 32.0 * s];
        fill(&mut self.pix, back, 16.0 * s, [255, 255, 255, if self.hover == Some(Item::FontsBack) { 52 } else { 22 }]);
        self.p.glyph(&mut self.pix, '\u{E72B}', back[0] + 16.0 * s, back[1] + 16.0 * s, 12.0 * s, WHITE);
        self.hits.push((back, Item::FontsBack));
        let room = wide - 184.0 * s;
        self.text("Font", x + 56.0 * s, y + 11.0 * s, room, 16.0, WHITE, true, None);
        let now = f.added.iter().find(|a| a.0 == f.current).map_or("Built in, the same on every PC", |a| a.1.as_str());
        let now = self.fit(now, room, 12.0);
        self.text(&now, x + 56.0 * s, y + 37.0 * s, room, 12.0, GREY, false, None);
        let add = [x + wide - 114.0 * s, y + 17.0 * s, 102.0 * s, 32.0 * s];
        crate::canvas::face(&mut self.pix, add, 16.0 * s, s, 1.0);
        if self.hover == Some(Item::FontFile) {
            fill(&mut self.pix, add, 16.0 * s, [255, 255, 255, 32]);
        }
        self.text("Add file\u{2026}", add[0], add[1] + 7.0 * s, add[2], 12.5, WHITE, true, Some(Align::Center));
        self.hits.push((add, Item::FontFile));
        self.y += 76.0 * s;
    }

    /// The font in use, on the kind of words it will carry.
    fn font_preview(&mut self) {
        let (s, x, wide, y) = (self.s, self.x, self.w, self.y);
        self.card([x, y, wide, 108.0 * s], 20.0);
        let (left, room) = (x + 20.0 * s, wide - 40.0 * s);
        let persian = "\u{06A9}\u{0644}\u{06CC}\u{062F} \u{0631}\u{0627} \u{0646}\u{06AF}\u{0647} \u{062F}\u{0627}\u{0631}\u{060C} \u{062D}\u{0631}\u{0641} \u{0628}\u{0632}\u{0646} \u{0648} \u{0631}\u{0647}\u{0627} \u{06A9}\u{0646}.";
        self.p.own(&mut self.pix, "Hold the key, speak, and let go.", left, y + 14.0 * s, room, 17.0 * s, WHITE, Some(Align::Left));
        self.p.own(&mut self.pix, persian, left, y + 43.0 * s, room, 17.0 * s, WHITE, Some(Align::Right));
        self.p.own(&mut self.pix, "\u{041F}\u{0440}\u{0438}\u{0432}\u{0435}\u{0442}  \u{0393}\u{03B5}\u{03B9}\u{03AC}  Azərbaycan  0123456789", left, y + 76.0 * s, room, 13.5 * s, GREY, Some(Align::Left));
        self.y += 118.0 * s;
        if !self.p.font_writes("\u{0628}\u{067E}\u{062A}\u{06A9}\u{06AF}") {
            let y = self.y - 4.0 * s;
            self.text("This font has no Persian or Arabic letters; Vazirmatn writes those.", x, y, wide, 11.5, GREY, false, Some(Align::Center));
            self.y += 20.0 * s;
        }
    }

    fn font_tick(&mut self, cx: f32, cy: f32) {
        let s = self.s;
        crate::canvas::face(&mut self.pix, [cx - 11.0 * s, cy - 11.0 * s, 22.0 * s, 22.0 * s], 11.0 * s, s, 1.0);
        line(&mut self.pix, (cx - 5.0 * s, cy + 0.2 * s), (cx - 1.5 * s, cy + 3.6 * s), WHITE, 2.0 * s);
        line(&mut self.pix, (cx - 1.5 * s, cy + 3.6 * s), (cx + 5.0 * s, cy - 3.2 * s), WHITE, 2.0 * s);
    }

    /// The background of a row, and the line above it.
    fn font_row(&mut self, at: f32, first: bool, hot: bool) {
        let (s, x, wide) = (self.s, self.x, self.w);
        if hot {
            fill(&mut self.pix, [x + 6.0 * s, at, wide - 12.0 * s, ROW * s], 14.0 * s, [255, 255, 255, 16]);
        } else if !first {
            fill(&mut self.pix, [x + 18.0 * s, at, wide - 36.0 * s, s.max(1.0)], 0.0, EDGE);
        }
    }

    /// The built-in font and the ones the user added.
    fn font_mine(&mut self, f: &Sheet) {
        let q = f.query.to_lowercase();
        let built = (q.is_empty() || "built in roboto vazirmatn".contains(&q)).then_some(None);
        let added = f.added.iter().enumerate().filter(|(_, a)| a.1.to_lowercase().contains(&q)).map(Some);
        let rows: Vec<Option<(usize, &(String, String))>> = built.into_iter().chain(added).collect();
        if rows.is_empty() {
            return;
        }
        let (s, x, wide, top) = (self.s, self.x, self.w, self.y);
        let all = rows.len() as f32 * ROW * s + 12.0 * s;
        self.card([x, top, wide, all], 20.0);
        for (pos, row) in rows.into_iter().enumerate() {
            let at = top + 6.0 * s + pos as f32 * ROW * s;
            let cy = at + ROW * s / 2.0;
            let item = row.map_or(Item::FontBuiltIn, |(i, _)| Item::FontAdded(i));
            let forget = row.map(|(i, _)| Item::FontForget(i));
            let hot = self.hover == Some(item) || (forget.is_some() && self.hover == forget);
            self.font_row(at, pos == 0, hot);
            self.hits.push(([x + 6.0 * s, at, wide - 12.0 * s, ROW * s], item));
            let chosen = row.map_or(f.current.is_empty(), |(_, a)| a.0 == f.current);
            let room = wide - 160.0 * s;
            let name = row.map_or("Built in", |(_, a)| a.1.as_str());
            let name = self.fit(name, room, 14.0);
            self.text(&name, x + 18.0 * s, at + 13.0 * s, room, 14.0, WHITE, chosen, Some(Align::Left));
            if let Some((i, _)) = row {
                let armed = ARMED.load(Relaxed) == ARM_FONT - i;
                if armed && !hot {
                    // the pointer left: the second click is no longer expected
                    let _ = ARMED.compare_exchange(ARM_FONT - i, usize::MAX, Relaxed, Relaxed);
                }
                let w = if armed { 74.0 } else { 30.0 } * s;
                let a = [x + wide - 54.0 * s - w, cy - 15.0 * s, w, 30.0 * s];
                let over = self.hover == forget;
                if armed || over {
                    fill(&mut self.pix, a, 15.0 * s, [232, 115, 122, if armed { 70 } else { 40 }]);
                }
                if armed {
                    self.text("Remove?", a[0], a[1] + 6.0 * s, a[2], 12.0, WHITE, true, Some(Align::Center));
                } else if hot {
                    self.p.glyph(&mut self.pix, '\u{E74D}', a[0] + 15.0 * s, cy, 12.0 * s, if over { RED } else { GREY });
                }
                self.hits.push((a, Item::FontForget(i)));
            } else {
                self.text("Roboto and Vazirmatn", x + wide - 232.0 * s, at + 15.0 * s, 178.0 * s, 11.5, GREY, false, Some(Align::Right));
            }
            if chosen {
                self.font_tick(x + wide - 30.0 * s, cy);
            }
        }
        self.y += all + 10.0 * s;
    }

    /// Every font on this PC, each name in its own letters. Only what can be seen is drawn.
    fn font_installed(&mut self, f: &Sheet) {
        fonts::PENDING.store(false, SeqCst);
        let (s, x, wide) = (self.s, self.x, self.w);
        let Some(list) = &f.list else {
            let y = self.y + 12.0 * s;
            self.text("Reading the fonts on this PC\u{2026}", x, y, wide, 12.5, GREY, false, Some(Align::Center));
            self.y += 48.0 * s;
            return;
        };
        let q = f.query.to_lowercase();
        let shown: Vec<usize> = list.fonts.iter().enumerate().filter(|(_, x)| x.name.to_lowercase().contains(&q)).map(|(i, _)| i).collect();
        if shown.is_empty() {
            let y = self.y + 12.0 * s;
            self.text("No installed font by that name", x, y, wide, 12.5, GREY, false, Some(Align::Center));
            self.y += 48.0 * s;
            return;
        }
        self.title("On this PC");
        self.heading();
        let top = self.y;
        let all = shown.len() as f32 * ROW * s + 12.0 * s;
        let bottom = self.pix.height() as f32;
        // a few hundred rows: the card is only as large as what can be seen of it
        let (from, to) = (top.max(-60.0 * s), (top + all).min(bottom + 60.0 * s));
        if to - from > 1.0 {
            self.card([x, from, wide, to - from], 20.0);
        }
        if self.p.previews.as_ref().is_none_or(|p| p.of != Arc::as_ptr(list) as usize) {
            self.p.previews = Some(fonts::Previews::new(list));
        }
        let using = f.added.iter().find(|a| a.0 == f.current).map(|a| a.1.as_str());
        let mut budget = 5;
        for (pos, &i) in shown.iter().enumerate() {
            let at = top + 6.0 * s + pos as f32 * ROW * s;
            if at + ROW * s < 0.0 || at > bottom {
                continue;
            }
            let item = Item::FontInstalled(i);
            self.font_row(at, pos == 0, self.hover == Some(item));
            self.hits.push(([x + 6.0 * s, at, wide - 12.0 * s, ROW * s], item));
            let cy = at + ROW * s / 2.0;
            let room = (wide - 80.0 * s) as u32;
            let name = list.fonts[i].name.as_str();
            match self.p.previews.as_mut().and_then(|p| p.row(list, i, room, 15.0 * s, &mut budget)) {
                Some(drawn) => {
                    let y = (cy - drawn.height() as f32 / 2.0) as i32;
                    self.pix.draw_pixmap((x + 18.0 * s) as i32, y, drawn.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                }
                None => {
                    self.text(name, x + 18.0 * s, at + 13.0 * s, wide - 80.0 * s, 14.0, GREY, false, Some(Align::Left));
                }
            }
            if using == Some(name) {
                self.font_tick(x + wide - 30.0 * s, cy);
            }
        }
        self.y += all + 10.0 * s;
    }
}
