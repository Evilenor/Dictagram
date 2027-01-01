//! "What you can say", inside Dictation: the spoken commands of any of the recognizer's languages.
use super::*;
use crate::words::rtl;
use dictagram::asr::{language_name, native_name};

const GROUPS: [(&str, usize, usize); 4] = [("Punctuation", 0, 6), ("Brackets and quotes", 6, 10), ("Lines", 10, 12), ("Undo", 12, 15)];

impl Page<'_> {
    pub(super) fn say_page(&mut self, m: &Model) {
        self.say_head(m.say_picking);
        if m.say_picking {
            return self.say_picker(m);
        }
        self.say_button(m.say_in, m.say_auto);
        if let Some(l) = m.languages.iter().find(|l| l.code == m.say_in) {
            self.say_status(l);
        }
        self.say_table(m.say_in);
    }

    fn say_head(&mut self, picking: bool) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        self.card([x, y, w, 66.0 * s], 22.0);
        let back = [x + 12.0 * s, y + 17.0 * s, 32.0 * s, 32.0 * s];
        fill(&mut self.pix, back, 16.0 * s, [255, 255, 255, if self.hover == Some(Item::SayBack) { 52 } else { 22 }]);
        self.p.glyph(&mut self.pix, '\u{E72B}', back[0] + 16.0 * s, back[1] + 16.0 * s, 12.0 * s, WHITE);
        self.hits.push((back, Item::SayBack));
        let (title, note) = if picking {
            ("Choose a language", "Automatic follows your languages and keyboard")
        } else {
            ("What you can say", "Speak these to write marks or fix a mistake")
        };
        self.text(title, x + 56.0 * s, y + 11.0 * s, w - 72.0 * s, 16.0, WHITE, true, None);
        let note = self.fit(note, w - 72.0 * s, 12.0);
        self.text(&note, x + 56.0 * s, y + 37.0 * s, w - 72.0 * s, 12.0, GREY, false, None);
        self.y += 78.0 * s;
    }

    /// The language being listed; the whole card opens the list.
    fn say_button(&mut self, code: &'static str, auto: bool) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let a = [x, y, w, 64.0 * s];
        self.card(a, 18.0);
        if self.hover == Some(Item::SayPick) {
            fill(&mut self.pix, a, 18.0 * s, [255, 255, 255, 18]);
        }
        disc(&mut self.pix, x + 32.0 * s, y + 32.0 * s, 18.0 * s, [255, 255, 255, 22]);
        self.text(&code.to_uppercase(), x + 14.0 * s, y + 23.0 * s, 36.0 * s, 12.0, WHITE, true, Some(Align::Center));
        let room = w - 190.0 * s;
        self.text(native_name(code), x + 62.0 * s, y + 9.0 * s, room, 15.5, WHITE, true, Some(Align::Left));
        let how = format!("{}, {}", language_name(code), if auto { "picked automatically" } else { "picked by you" });
        let how = self.fit(&how, room, 12.0);
        self.text(&how, x + 62.0 * s, y + 36.0 * s, room, 12.0, GREY, false, Some(Align::Left));
        let pill = [x + w - 108.0 * s, y + 17.0 * s, 92.0 * s, 30.0 * s];
        crate::canvas::face(&mut self.pix, pill, 15.0 * s, s, 1.0);
        self.text("Change", pill[0], pill[1] + 5.0 * s, pill[2], 13.0, WHITE, true, Some(Align::Center));
        self.hits.push((a, Item::SayPick));
        self.y += 74.0 * s;
    }

    /// Only when the listed language is not being heard yet: why, and the button that fixes it.
    fn say_status(&mut self, l: &Lang) {
        let (note, action) = match &l.state {
            State::Installed if l.archived => ("Archived, so it is not picked by itself.".to_string(), Some(("Turn on", Item::Archive(l.code)))),
            State::Installed => return,
            State::Loading { done, total, .. } => (format!("Downloading, {} of {} MB", mb(*done), mb(*total)), None),
            _ => (format!("Download {} MB to dictate in this language.", l.mb), Some(("Get", Item::Download(l.pack)))),
        };
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        self.card([x, y, w, 52.0 * s], 16.0);
        let note = self.fit(&note, w - 140.0 * s, 13.0);
        self.text(&note, x + 18.0 * s, y + 16.0 * s, w - 140.0 * s, 13.0, WHITE, false, Some(Align::Left));
        if let Some((label, item)) = action {
            let pill = [x + w - 108.0 * s, y + 11.0 * s, 92.0 * s, 30.0 * s];
            crate::canvas::face(&mut self.pix, pill, 15.0 * s, s, 1.0);
            if self.hover == Some(item) {
                fill(&mut self.pix, pill, 15.0 * s, [255, 255, 255, 28]);
            }
            self.text(label, pill[0], pill[1] + 5.0 * s, pill[2], 13.0, WHITE, true, Some(Align::Center));
            self.hits.push((pill, item));
        }
        self.y += 62.0 * s;
    }

    /// One card per kind of command; a right-to-left language gets a right-to-left table.
    fn say_table(&mut self, code: &str) {
        let list = dictagram::lexicon::listed(code);
        let own = code != "en";
        let mirror = own && list.iter().any(|r| !r.2.is_empty() && rtl(r.2));
        for (title, from, to) in GROUPS {
            self.title(title);
            self.heading();
            let (s, x, w, y) = (self.s, self.x, self.w, self.y);
            let rows = &list[from..to];
            let height = |field: &str| if field.contains('/') { 50.0 * s } else { 40.0 * s };
            let field = |r: &(&'static str, &'static str, &'static str)| if own { r.2 } else { r.1 };
            let tall = rows.iter().map(|r| height(field(r))).sum::<f32>() + 16.0 * s;
            self.card([x, y, w, tall], 14.0);
            let (main, side) = (w * 0.50, w * 0.30);
            let mut at = y + 8.0 * s;
            for r in rows {
                let h = height(field(r));
                let tile = [if mirror { x + w - 50.0 * s } else { x + 14.0 * s }, at + 5.0 * s, 36.0 * s, 30.0 * s];
                fill(&mut self.pix, tile, 9.0 * s, [255, 255, 255, 20]);
                self.text(r.0, tile[0], tile[1] + 3.0 * s, tile[2], 15.0, WHITE, true, Some(Align::Center));
                let (left, align) = if mirror { (x + w - 62.0 * s - main, Align::Right) } else { (x + 62.0 * s, Align::Left) };
                let mut ways = field(r).split('/');
                let first = ways.next().unwrap_or("");
                let also = ways.collect::<Vec<_>>().join("   /   ");
                let (first, colour) = if first.is_empty() { ("Not in this language yet", GREY) } else { (first, WHITE) };
                let first = self.fit(first, main, 14.0);
                self.text(&first, left, at + 9.0 * s, main, 14.0, colour, false, Some(align));
                if !also.is_empty() {
                    let also = self.fit(&also, main, 11.5);
                    self.text(&also, left, at + 29.0 * s, main, 11.5, GREY, false, Some(if mirror { Align::Right } else { Align::Left }));
                }
                if own {
                    let english = r.1.split('/').next().unwrap_or("");
                    let (left, align) = if mirror { (x + 18.0 * s, Align::Left) } else { (x + w - 18.0 * s - side, Align::Right) };
                    let english = self.fit(english, side, 12.5);
                    self.text(&english, left, at + 11.0 * s, side, 12.5, GREY, false, Some(align));
                }
                at += h;
            }
            self.y += tall + 10.0 * s;
        }
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        self.text("Delete commands reach only the current dictation.", x, y, w, 11.5, GREY, false, Some(Align::Center));
        self.y += 30.0 * s;
    }

    fn say_picker(&mut self, m: &Model) {
        self.search(&m.query, "Type to search languages");
        let q = m.query.to_lowercase();
        if q.is_empty() {
            let (s, x, w, y) = (self.s, self.x, self.w, self.y);
            let a = [x, y, w, 56.0 * s];
            self.card(a, 16.0);
            if self.hover == Some(Item::SayIn("")) {
                fill(&mut self.pix, a, 16.0 * s, [255, 255, 255, 18]);
            }
            self.text("Automatic", x + 20.0 * s, y + 8.0 * s, w - 80.0 * s, 14.5, WHITE, true, Some(Align::Left));
            self.text("Follows the language you dictate in and your keyboard", x + 20.0 * s, y + 32.0 * s, w - 80.0 * s, 11.5, GREY, false, Some(Align::Left));
            if m.say_auto {
                self.p.glyph(&mut self.pix, '\u{E73E}', x + w - 28.0 * s, y + 28.0 * s, 13.0 * s, LINK);
            }
            self.hits.push((a, Item::SayIn("")));
            self.y += 68.0 * s;
        }
        let matches = |l: &&Lang| l.name.to_lowercase().contains(&q) || l.native.to_lowercase().contains(&q) || l.code == q;
        let (here, mut rest): (Vec<&Lang>, Vec<&Lang>) = m.languages.iter().filter(matches).partition(|l| l.suggested || matches!(l.state, State::Installed));
        rest.sort_by_key(|l| l.name);
        if here.is_empty() && rest.is_empty() {
            let (s, x, w, y) = (self.s, self.x, self.w, self.y);
            self.text("No language matches that.", x, y + 8.0 * s, w, 13.0, GREY, false, Some(Align::Center));
            self.y += 44.0 * s;
        }
        self.say_rows("Your languages", &here, m);
        self.say_rows("All languages", &rest, m);
    }

    fn say_rows(&mut self, title: &str, langs: &[&Lang], m: &Model) {
        if langs.is_empty() {
            return;
        }
        self.title(title);
        self.heading();
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let row = 40.0 * s;
        let tall = row * langs.len() as f32 + 12.0 * s;
        self.card([x, y, w, tall], 14.0);
        let bottom = self.pix.height() as f32;
        for (i, l) in langs.iter().enumerate() {
            let a = [x + 6.0 * s, y + 6.0 * s + row * i as f32, w - 12.0 * s, row];
            let item = Item::SayIn(l.code);
            self.hits.push((a, item));
            // shaping text for rows nobody can see is what would make this list stutter
            if a[1] > bottom || a[1] + row < 0.0 {
                continue;
            }
            if self.hover == Some(item) {
                fill(&mut self.pix, a, 10.0 * s, [255, 255, 255, 20]);
            }
            self.text(l.native, x + 20.0 * s, a[1] + 9.0 * s, w * 0.36, 14.0, WHITE, true, Some(Align::Left));
            self.text(l.name, x + w * 0.44, a[1] + 10.0 * s, w * 0.30, 12.5, GREY, false, Some(Align::Left));
            if !m.say_auto && m.say_in == l.code {
                self.p.glyph(&mut self.pix, '\u{E73E}', x + w - 28.0 * s, a[1] + row / 2.0, 13.0 * s, LINK);
            } else {
                let tag = match &l.state {
                    State::Installed if l.archived => "Archived".to_string(),
                    State::Installed => "Downloaded".to_string(),
                    _ => format!("{} MB", l.mb),
                };
                self.text(&tag, x + w - 20.0 * s - w * 0.22, a[1] + 11.0 * s, w * 0.22, 11.5, GREY, false, Some(Align::Right));
            }
        }
        self.y += tall + 10.0 * s;
    }
}
