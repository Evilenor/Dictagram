//! The "My words" page, inside Dictation.
use super::*;
use crate::words::{Draft, Entry, Filter, Sheet, rtl};

/// What the edit box is painted with, so it melts into the box drawn under it.
const PAPER: Rgba = [28, 30, 38, 255];

fn side(t: &str) -> Option<Align> {
    Some(if rtl(t) { Align::Right } else { Align::Left })
}

impl Page<'_> {
    pub(super) fn words_page(&mut self, w: &Sheet) {
        self.words_head(w);
        if let Some(why) = &w.broken {
            let (s, x, wide, y) = (self.s, self.x, self.w, self.y);
            self.card([x, y, wide, 76.0 * s], 18.0);
            let why = self.fit(why, wide - 36.0 * s, 13.0);
            self.text(&why, x + 18.0 * s, y + 28.0 * s, wide - 36.0 * s, 13.0, RED, false, None);
            self.y += 90.0 * s;
            return;
        }
        self.words_bar(w);
        self.search(&w.query, "Type to search your words");
        if let Some(d) = w.draft.as_ref().filter(|d| d.old.is_none()) {
            self.words_new(d);
        }
        let shown: Vec<(usize, &Entry)> = w.list.iter().enumerate().filter(|(_, e)| e.matches(w.filter, &w.query)).collect();
        if shown.is_empty() {
            if w.draft.is_none() {
                self.words_empty(w);
            }
            return;
        }
        self.words_list(w, &shown);
        let (s, x, wide, y) = (self.s, self.x, self.w, self.y);
        self.text("Click an entry to change it. Changes apply to the next dictation.", x, y, wide, 11.5, GREY, false, Some(Align::Center));
        self.y += 30.0 * s;
    }

    fn words_head(&mut self, w: &Sheet) {
        let (s, x, wide, y) = (self.s, self.x, self.w, self.y);
        self.card([x, y, wide, 66.0 * s], 22.0);
        let back = [x + 12.0 * s, y + 17.0 * s, 32.0 * s, 32.0 * s];
        fill(&mut self.pix, back, 16.0 * s, [255, 255, 255, if self.hover == Some(Item::WordsBack) { 52 } else { 22 }]);
        self.p.glyph(&mut self.pix, '\u{E72B}', back[0] + 16.0 * s, back[1] + 16.0 * s, 12.0 * s, WHITE);
        self.hits.push((back, Item::WordsBack));
        let room = wide - 170.0 * s;
        self.text("My words", x + 56.0 * s, y + 11.0 * s, room, 16.0, WHITE, true, None);
        let fixes = w.list.iter().filter(|e| e.is_fix()).count();
        let words = w.list.len() - fixes;
        let count = format!("{words} {}, {fixes} {}", if words == 1 { "word" } else { "words" }, if fixes == 1 { "fix" } else { "fixes" });
        self.text(&count, x + 56.0 * s, y + 37.0 * s, room, 12.0, GREY, false, None);
        let file = [x + wide - 102.0 * s, y + 18.0 * s, 90.0 * s, 30.0 * s];
        fill(&mut self.pix, file, 15.0 * s, [255, 255, 255, if self.hover == Some(Item::WordsOpenFile) { 46 } else { 18 }]);
        self.text("Open file", file[0], file[1] + 6.0 * s, file[2], 12.0, GREY, true, Some(Align::Center));
        self.hits.push((file, Item::WordsOpenFile));
        self.y += 76.0 * s;
    }

    /// Which entries are listed, and the two ways to add one.
    fn words_bar(&mut self, w: &Sheet) {
        let (s, x, wide, y) = (self.s, self.x, self.w, self.y);
        fill(&mut self.pix, [x, y, 176.0 * s, 36.0 * s], 18.0 * s, CARD);
        for (i, (name, filter)) in [("All", Filter::All), ("Words", Filter::Words), ("Fixes", Filter::Fixes)].into_iter().enumerate() {
            let a = [x + (4.0 + i as f32 * 56.0) * s, y + 4.0 * s, 56.0 * s, 28.0 * s];
            let item = Item::WordsFilter(i as u8);
            if w.filter == filter {
                crate::canvas::face(&mut self.pix, a, 14.0 * s, s, 1.0);
            } else if self.hover == Some(item) {
                fill(&mut self.pix, a, 14.0 * s, [255, 255, 255, 24]);
            }
            self.text(name, a[0], a[1] + 5.0 * s, a[2], 12.5, WHITE, w.filter == filter, Some(Align::Center));
            self.hits.push((a, item));
        }
        let word = [x + wide - 172.0 * s, y + 2.0 * s, 88.0 * s, 32.0 * s];
        let fix = [x + wide - 76.0 * s, y + 2.0 * s, 76.0 * s, 32.0 * s];
        for (a, name, fixes) in [(word, "+ Word", false), (fix, "+ Fix", true)] {
            let item = Item::WordAdd(fixes);
            if fixes {
                fill(&mut self.pix, a, 16.0 * s, [255, 255, 255, 22]);
            } else {
                crate::canvas::face(&mut self.pix, a, 16.0 * s, s, 1.0);
            }
            if self.hover == Some(item) {
                fill(&mut self.pix, a, 16.0 * s, [255, 255, 255, 32]);
            }
            self.text(name, a[0], a[1] + 7.0 * s, a[2], 12.5, WHITE, true, Some(Align::Center));
            self.hits.push((a, item));
        }
        self.y += 46.0 * s;
    }

    /// The boxes of the entry being typed, with its save and cancel buttons: 34 tall.
    fn words_boxes(&mut self, d: &Draft, x: f32, y: f32, wide: f32) {
        let s = self.s;
        let (parts, arrow) = if d.fix { (2, 26.0 * s) } else { (1, 0.0) };
        let each = (wide - 76.0 * s - arrow) / parts as f32;
        for i in 0..parts {
            let a = [x + i as f32 * (each + arrow), y, each, 34.0 * s];
            fill(&mut self.pix, a, 11.0 * s, PAPER);
            outline(&mut self.pix, a, 11.0 * s, if d.part == i { BLUE } else { EDGE }, 1.3 * s);
            let typed = &d.text[i];
            let hint = match (d.fix, i) {
                (false, _) => "Name or term",
                (true, 0) => "What comes out",
                _ => "What to write",
            };
            let shown = self.fit(if typed.is_empty() { hint } else { typed }, each - 20.0 * s, 13.0);
            self.text(&shown, a[0] + 10.0 * s, y + 8.0 * s, each - 20.0 * s, 13.0, if typed.is_empty() { GREY } else { WHITE }, false, side(typed));
            self.hits.push((a, Item::WordBox(i as u8)));
        }
        if d.fix {
            self.p.glyph(&mut self.pix, '\u{E72A}', x + each + arrow / 2.0, y + 17.0 * s, 11.0 * s, GREY);
        }
        for (i, (glyph, item)) in [('\u{E73E}', Item::WordSave), ('\u{E711}', Item::WordDrop)].into_iter().enumerate() {
            let a = [x + wide - (68.0 - i as f32 * 36.0) * s, y + s, 32.0 * s, 32.0 * s];
            let hot = self.hover == Some(item);
            if i == 0 {
                crate::canvas::face(&mut self.pix, a, 16.0 * s, s, 1.0);
            }
            fill(&mut self.pix, a, 16.0 * s, [255, 255, 255, if hot { 40 } else if i == 0 { 0 } else { 18 }]);
            self.p.glyph(&mut self.pix, glyph, a[0] + 16.0 * s, a[1] + 16.0 * s, 12.0 * s, WHITE);
            self.hits.push((a, item));
        }
    }

    fn words_new(&mut self, d: &Draft) {
        let (s, x, wide, y) = (self.s, self.x, self.w, self.y);
        self.card([x, y, wide, 96.0 * s], 20.0);
        let title = if d.fix { "New fix" } else { "New word" };
        self.text(title, x + 16.0 * s, y + 10.0 * s, wide - 32.0 * s, 13.0, WHITE, true, None);
        self.words_boxes(d, x + 14.0 * s, y + 34.0 * s, wide - 28.0 * s);
        let (note, colour) = match &d.problem {
            Some(p) => (p.as_str(), RED),
            None if d.fix => ("Tab moves between the boxes, Enter saves, Esc cancels", GREY),
            None => ("Enter saves, Esc cancels", GREY),
        };
        let note = self.fit(note, wide - 32.0 * s, 11.0);
        self.text(&note, x + 16.0 * s, y + 74.0 * s, wide - 32.0 * s, 11.0, colour, false, None);
        self.y += 108.0 * s;
    }

    fn words_empty(&mut self, w: &Sheet) {
        let (s, x, wide, y) = (self.s, self.x, self.w, self.y);
        if !w.list.is_empty() {
            self.card([x, y, wide, 76.0 * s], 18.0);
            let note = if w.query.is_empty() { "Nothing of this kind yet".to_string() } else { format!("No matches for \u{201c}{}\u{201d}", w.query) };
            self.text(&note, x, y + 28.0 * s, wide, 13.0, GREY, false, Some(Align::Center));
            self.y += 90.0 * s;
            return;
        }
        self.card([x, y, wide, 164.0 * s], 24.0);
        self.text("Teach it your words", x, y + 22.0 * s, wide, 16.0, WHITE, true, Some(Align::Center));
        for (i, line) in ["Add a name it should favour,", "or fix what it keeps getting wrong."].into_iter().enumerate() {
            self.text(line, x, y + (52.0 + i as f32 * 19.0) * s, wide, 12.5, GREY, false, Some(Align::Center));
        }
        let a = [x + (wide - 136.0 * s) / 2.0, y + 110.0 * s, 136.0 * s, 34.0 * s];
        fill(&mut self.pix, a, 17.0 * s, [255, 255, 255, if self.hover == Some(Item::WordsExamples) { 52 } else { 24 }]);
        self.text("Add examples", a[0], a[1] + 8.0 * s, a[2], 12.5, WHITE, true, Some(Align::Center));
        self.hits.push((a, Item::WordsExamples));
        self.y += 176.0 * s;
    }

    fn words_list(&mut self, w: &Sheet, shown: &[(usize, &Entry)]) {
        let (s, x, wide, top) = (self.s, self.x, self.w, self.y);
        let editing = |e: &Entry| w.draft.as_ref().filter(|d| d.old.as_ref() == Some(e));
        let tall = |e: &Entry| if editing(e).is_some_and(|d| d.problem.is_some()) { 68.0 * s } else { 48.0 * s };
        let all: f32 = shown.iter().map(|x| tall(x.1)).sum();
        self.card([x, top, wide, all + 12.0 * s], 20.0);
        let mut y = top + 6.0 * s;
        let bottom = self.pix.height() as f32;
        for (pos, &(i, entry)) in shown.iter().enumerate() {
            let (rh, at) = (tall(entry), y);
            y += rh;
            // a long list only draws what can be seen
            if at + rh < 0.0 || at > bottom {
                continue;
            }
            if let Some(d) = editing(entry) {
                self.words_boxes(d, x + 14.0 * s, at + 7.0 * s, wide - 28.0 * s);
                if let Some(p) = &d.problem {
                    self.text(p, x + 18.0 * s, at + 46.0 * s, wide - 36.0 * s, 11.0, RED, false, None);
                }
                continue;
            }
            let del = Item::WordDel(i);
            let armed = w.armed.as_ref() == Some(entry);
            let del_w = if armed { 70.0 } else { 32.0 } * s;
            let bin = [x + wide - 12.0 * s - del_w, at + 9.0 * s, del_w, 30.0 * s];
            let hot = matches!(self.hover, Some(Item::WordEdit(n, _) | Item::WordDel(n)) if n == i);
            if hot {
                fill(&mut self.pix, [x + 6.0 * s, at, wide - 12.0 * s, rh], 14.0 * s, [255, 255, 255, 16]);
            } else if pos > 0 {
                fill(&mut self.pix, [x + 36.0 * s, at, wide - 52.0 * s, s.max(1.0)], 0.0, EDGE);
            }
            disc(&mut self.pix, x + 21.0 * s, at + rh / 2.0, 3.5 * s, if entry.is_fix() { PURPLE } else { BLUE });
            let left = x + 36.0 * s;
            let room = bin[0] - left - 10.0 * s;
            let columns: Vec<(&str, f32, f32)> = match entry {
                Entry::Word(word) => vec![(word, left, room)],
                Entry::Fix { heard, written } => {
                    let half = (room - 26.0 * s) / 2.0;
                    self.p.glyph(&mut self.pix, '\u{E72A}', left + half + 13.0 * s, at + rh / 2.0, 11.0 * s, GREY);
                    vec![(heard, left, half), (written, left + half + 26.0 * s, half)]
                }
            };
            for (part, (text, cx, cw)) in columns.into_iter().enumerate() {
                self.p.words = true;
                let line = self.fit(text, cw, 13.5);
                self.text(&line, cx, at + 14.0 * s, cw, 13.5, WHITE, false, Some(Align::Left));
                self.p.words = false;
                self.hits.push(([cx, at + 4.0 * s, cw, rh - 8.0 * s], Item::WordEdit(i, part as u8)));
            }
            let over = self.hover == Some(del);
            fill(&mut self.pix, bin, 15.0 * s, if armed { [229, 78, 70, 255] } else if over { [229, 78, 70, 90] } else { [255, 255, 255, 14] });
            if armed {
                self.text("Delete?", bin[0], bin[1] + 6.0 * s, bin[2], 12.0, WHITE, true, Some(Align::Center));
            } else {
                self.p.glyph(&mut self.pix, '\u{E74D}', bin[0] + del_w / 2.0, bin[1] + 15.0 * s, 12.5 * s, if over { WHITE } else { GREY });
            }
            self.hits.push((bin, del));
        }
        self.y = top + all + 22.0 * s;
    }
}
