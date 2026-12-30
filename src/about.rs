//! The About page, and the release notes that float over the window.
use super::*;

/// When the notes opened; drives their entrance.
static OPENED: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// 0 to 1, fast at first and settling softly.
fn out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

fn faded(c: Rgba, k: f32) -> Rgba {
    [c[0], c[1], c[2], (c[3] as f32 * k) as u8]
}

fn glyph_for(label: &str) -> char {
    let l = label.to_lowercase();
    [("history", '\u{E81C}'), ("recording", '\u{E720}'), ("and star", '\u{E735}'), ("mute", '\u{E74F}'), ("cancel", '\u{E711}'),
     ("panel", '\u{E737}'), ("paste", '\u{E77F}'), ("start", '\u{E765}'), ("file", '\u{E8B7}'), ("about", '\u{E946}')]
        .iter().find(|k| l.contains(k.0)).map_or('\u{E73E}', |k| k.1)
}

impl Page<'_> {
    pub(super) fn about(&mut self, m: &Model) {
        self.hero("about", 128.0, Self::paint_about);
        self.update_card(m);
        self.news_card();
        self.support();
        self.title("Built on");
        self.tiles(&[
            ("TinyASR models", "Speech recognition by Telegram", Item::Web("https://huggingface.co/TelegramMessenger/TinyASR")),
            ("tinyasr engine", "Rust, by dkaraush, Apache-2.0", Item::Web("https://github.com/dkaraush/tinyasr")),
            ("Telegram for Android", "Icons and type, GPL-2.0+", Item::Web("https://github.com/DrKLO/Telegram")),
            ("Silero VAD", "Speech detection, MIT", Item::Web("https://github.com/snakers4/silero-vad")),
        ]);
        self.title("The Evilenor");
        self.links(&[
            ("Website", "https://the-evilenor.vercel.app"),
            ("GitHub", "https://github.com/Evilenor"),
            ("X", "https://x.com/evilenor0"),
            ("Telegram", "https://t.me/TheEvilenor"),
        ]);
        self.tiles(&[
            ("Source code", "Open source, GPL-3.0", Item::Web("https://github.com/Evilenor/Dictagram")),
            ("Your data", "Settings and history folder", Item::DataFolder),
        ]);
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        self.text("An independent project, not made by or affiliated with Telegram.", x, y, w, 11.5, GREY, false, Some(Align::Center));
        self.y += 24.0 * s;
    }

    /// The app's mark beside its name and what it promises.
    fn paint_about(&mut self, _: &str, a: Area, moment: f32) {
        let (s, [x, y, w, h]) = (self.s, a);
        crate::overlay::slab(&mut self.pix, a, 26.0 * s, [12, 12, 15], true, s);
        crate::glow::draw(&mut self.pix, a, 26.0 * s, s, 1.7 + moment, 0.45, false);
        let logo = crate::mark::draw((76.0 * s).round() as u32);
        let top = (y + (h - logo.height() as f32) / 2.0).round() as i32;
        self.pix.draw_pixmap((x + 24.0 * s).round() as i32, top, logo.as_ref(), &Default::default(), tiny_skia::Transform::identity(), None);
        let (left, room) = (x + 122.0 * s, w - 138.0 * s);
        // `Page::text` hands back the height; the chip has to follow the width
        let named = self.p.text(&mut self.pix, "Dictagram", left, y + 24.0 * s, room, 24.0 * s, WHITE, true, None).0;
        let chip = [left + named + 10.0 * s, y + 31.0 * s, 52.0 * s, 21.0 * s];
        fill(&mut self.pix, chip, 10.5 * s, [255, 255, 255, 24]);
        self.text(env!("CARGO_PKG_VERSION"), chip[0], chip[1] + 2.5 * s, chip[2], 11.5, LINK, true, Some(Align::Center));
        let line = self.fit("Made for Telegram users who care about privacy", room, 13.5);
        self.text(&line, left, y + 63.0 * s, room, 13.5, WHITE, true, None);
        let line = self.fit("Speak and it types. Your voice never leaves this PC.", room, 12.5);
        self.text(&line, left, y + 88.0 * s, room, 12.5, GREY, false, None);
    }

    /// Where the update stands, and whether it is looked after automatically: one card.
    fn update_card(&mut self, m: &Model) {
        use crate::update::State;
        const GOOD: Rgba = [74, 201, 126, 255];
        const BAD: Rgba = [229, 78, 70, 255];
        let check = Some(("Check now", Item::UpdateCheck));
        let (label, note, mark, tint, action) = match &m.update {
            State::Unknown => ("Not checked yet".to_string(), "New versions come from GitHub".to_string(), '\u{E72C}', LINK, check),
            State::Checking => ("Looking for a new version\u{2026}".into(), "Asking GitHub".into(), '\u{E72C}', LINK, None),
            State::Latest => ("You are up to date".into(), concat!("Version ", env!("CARGO_PKG_VERSION"), " is the latest").into(), '\u{E73E}', GOOD, check),
            State::Unpublished => ("No release is published yet".into(), "Nothing to install".into(), '\u{E946}', LINK, check),
            State::Found(r) => (format!("Version {} is available", r.version), "Your settings and models stay".into(), '\u{E896}', LINK, Some(("Download", Item::UpdateGet))),
            State::Downloading(r) => (format!("Downloading version {}\u{2026}", r.version), String::new(), '\u{E896}', LINK, None),
            State::Ready(r) => (format!("Version {} is ready", r.version), "Restarts by itself; nothing is lost".into(), '\u{E896}', LINK, Some(("Update now", Item::UpdateInstall))),
            State::Failed(e) => ("The update did not work".into(), e.clone(), '\u{E7BA}', BAD, Some(("Try again", Item::UpdateCheck))),
        };
        if matches!(m.update, State::Downloading(_)) {
            self.fetching(&label);
            return;
        }
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        self.card([x, y, w, 124.0 * s], 24.0);
        disc(&mut self.pix, x + 38.0 * s, y + 37.0 * s, 20.0 * s, [tint[0], tint[1], tint[2], 40]);
        self.p.glyph(&mut self.pix, mark, x + 38.0 * s, y + 37.0 * s, 17.0 * s, tint);
        let room = w - if action.is_some() { 216.0 * s } else { 86.0 * s };
        let label = self.fit(&label, room, 15.0);
        self.text(&label, x + 70.0 * s, y + 17.0 * s, room, 15.0, WHITE, true, None);
        let note = self.fit(&note, room, 12.0);
        self.text(&note, x + 70.0 * s, y + 41.0 * s, room, 12.0, GREY, false, None);
        if let Some((t, item)) = action {
            self.button(x + w - 134.0 * s, y + 20.0 * s, t, LINK, item);
        }
        fill(&mut self.pix, [x + 20.0 * s, y + 75.0 * s, w - 40.0 * s, s.max(1.0)], 0.0, [255, 255, 255, 18]);
        self.text("Download updates automatically", x + 22.0 * s, y + 90.0 * s, w - 100.0 * s, 13.0, WHITE, false, None);
        let item = Item::AutoUpdate(!m.auto_update);
        self.switch(x + w - 62.0 * s, y + 88.0 * s, m.auto_update, Some(item));
        self.hits.push(([x, y + 76.0 * s, w, 48.0 * s], item));
        self.y += 138.0 * s;
    }

    /// The door to the release notes.
    fn news_card(&mut self) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let a = [x, y, w, 72.0 * s];
        self.card(a, 24.0);
        if self.hover == Some(Item::News) { fill(&mut self.pix, a, 30.0 * s, [255, 255, 255, 14]); }
        crate::canvas::face(&mut self.pix, [x + 18.0 * s, y + 16.0 * s, 40.0 * s, 40.0 * s], 20.0 * s, s, 1.0);
        self.p.glyph(&mut self.pix, '\u{E735}', x + 38.0 * s, y + 36.0 * s, 18.0 * s, WHITE);
        let room = w - 130.0 * s;
        self.text(concat!("What\u{2019}s new in ", env!("CARGO_PKG_VERSION")), x + 70.0 * s, y + 15.0 * s, room, 15.0, WHITE, true, None);
        let count = format!("{} changes in this version", NOTES.lines().skip(1).count());
        self.text(&count, x + 70.0 * s, y + 39.0 * s, room, 12.0, GREY, false, None);
        self.p.glyph(&mut self.pix, '\u{E76C}', x + w - 32.0 * s, y + 36.0 * s, 13.0 * s, GREY);
        self.hits.push((a, Item::News));
        self.y += 86.0 * s;
    }

    fn support(&mut self) {
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        self.card([x, y, w, 72.0 * s], 24.0);
        disc(&mut self.pix, x + 38.0 * s, y + 36.0 * s, 20.0 * s, [232, 115, 122, 46]);
        self.p.glyph(&mut self.pix, '\u{EB52}', x + 38.0 * s, y + 36.0 * s, 18.0 * s, RED);
        let room = w - 216.0 * s;
        self.text("Support Dictagram", x + 70.0 * s, y + 15.0 * s, room, 15.0, WHITE, true, None);
        let note = self.fit("Free and open source. Donations help it grow.", room, 12.0);
        self.text(&note, x + 70.0 * s, y + 39.0 * s, room, 12.0, GREY, false, None);
        self.button(x + w - 134.0 * s, y + 19.0 * s, "Donate", LINK, Item::Web("https://the-evilenor.vercel.app/support"));
        self.y += 86.0 * s;
    }

    /// Small cards, two to a row.
    fn tiles(&mut self, list: &[(&str, &str, Item)]) {
        self.heading();
        let (s, x, w) = (self.s, self.x, self.w);
        let each = (w - 10.0 * s) / 2.0;
        for pair in list.chunks(2) {
            let y = self.y;
            for (i, &(name, note, item)) in pair.iter().enumerate() {
                let a = [x + i as f32 * (each + 10.0 * s), y, each, 62.0 * s];
                self.card(a, 16.0);
                if self.hover == Some(item) { fill(&mut self.pix, a, 22.0 * s, [255, 255, 255, 16]); }
                let room = each - 54.0 * s;
                let name = self.fit(name, room, 13.5);
                self.text(&name, a[0] + 18.0 * s, y + 11.0 * s, room, 13.5, WHITE, true, None);
                let note = self.fit(note, room, 11.5);
                self.text(&note, a[0] + 18.0 * s, y + 34.0 * s, room, 11.5, GREY, false, None);
                self.p.glyph(&mut self.pix, '\u{E8A7}', a[0] + each - 24.0 * s, y + 31.0 * s, 12.0 * s, if self.hover == Some(item) { LINK } else { GREY });
                self.hits.push((a, item));
            }
            self.y += 70.0 * s;
        }
        self.y += 6.0 * s;
    }

    /// A row of round-ended buttons that open in the browser.
    fn links(&mut self, links: &[(&str, &'static str)]) {
        self.heading();
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        self.card([x, y, w, 58.0 * s], 23.0);
        let n = links.len() as f32;
        let each = (w - 22.0 * s - (n - 1.0) * 8.0 * s) / n;
        for (i, &(name, address)) in links.iter().enumerate() {
            let a = [x + 11.0 * s + i as f32 * (each + 8.0 * s), y + 11.0 * s, each, 36.0 * s];
            let item = Item::Web(address);
            fill(&mut self.pix, a, 18.0 * s, [255, 255, 255, if self.hover == Some(item) { 52 } else { 22 }]);
            self.text(name, a[0], a[1] + 8.0 * s, each, 13.0, WHITE, true, Some(Align::Center));
            self.hits.push((a, item));
        }
        self.y += 68.0 * s;
    }

    /// The release notes, floating over whichever page is open.
    pub(super) fn notes_sheet(&mut self) {
        let mut opened = OPENED.lock().unwrap();
        if !NEWS.load(std::sync::atomic::Ordering::SeqCst) {
            *opened = None;
            return;
        }
        let age = opened.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f32();
        drop(opened);
        if age < 1.0 {
            if let Some(o) = MOTION.lock().unwrap().as_mut() { o.moving = true; }
        }
        let s = self.s;
        let (wide, high) = (self.pix.width() as f32, self.pix.height() as f32);
        let k = out(age / 0.28);
        // the page dims and stops answering; the window buttons stay
        fill(&mut self.pix, [0.0, 0.0, wide, high], 28.0 * s, [4, 4, 8, (190.0 * k) as u8]);
        self.hits.retain(|h| matches!(h.1, Item::Win(_)));
        self.hits.push(([0.0, 56.0 * s, wide, high - 56.0 * s], Item::News));

        let notes: Vec<(&str, &str)> = NOTES.lines().skip(1).filter_map(|l| l.split_once('|')).collect();
        let rows = notes.len().div_ceil(2).max(1) as f32;
        let (head, foot) = (92.0 * s, 66.0 * s);
        let row = ((high - 70.0 * s - head - foot) / rows).clamp(30.0 * s, 54.0 * s);
        let w = (wide - 40.0 * s).min(600.0 * s);
        let h = head + rows * row + foot;
        let x = (wide - w) / 2.0;
        let y = ((high - h) / 2.0).max(54.0 * s) + (1.0 - k) * 28.0 * s;
        let a = [x, y, w, h];
        crate::overlay::slab(&mut self.pix, a, 30.0 * s, [14, 14, 18], true, s);
        crate::glow::draw(&mut self.pix, a, 30.0 * s, s, 1.7 + age.min(2.4), 0.4, false);
        self.hits.push((a, Item::Sheet));

        crate::canvas::face(&mut self.pix, [x + 24.0 * s, y + 22.0 * s, 46.0 * s, 46.0 * s], 23.0 * s, s, k);
        self.p.glyph(&mut self.pix, '\u{E735}', x + 47.0 * s, y + 45.0 * s, 20.0 * s, faded(WHITE, k));
        self.text("What\u{2019}s new", x + 84.0 * s, y + 21.0 * s, w - 110.0 * s, 21.0, faded(WHITE, k), true, None);
        self.text(concat!("Dictagram ", env!("CARGO_PKG_VERSION")), x + 84.0 * s, y + 50.0 * s, w - 110.0 * s, 12.5, faded(LINK, k), true, None);

        let column = (w - 40.0 * s) / 2.0;
        for (i, &(label, note)) in notes.iter().enumerate() {
            // one after another, each rising a little as it appears
            let t = out((age - 0.08 - i as f32 * 0.045) / 0.3);
            let left = x + 20.0 * s + (i % 2) as f32 * column;
            let top = y + head + (i / 2) as f32 * row + (1.0 - t) * 14.0 * s;
            let middle = top + row / 2.0;
            disc(&mut self.pix, left + 18.0 * s, middle, 15.0 * s, faded([51, 144, 236, 48], t));
            self.p.glyph(&mut self.pix, glyph_for(label), left + 18.0 * s, middle, 14.0 * s, faded(LINK, t));
            let room = column - 48.0 * s;
            let both = row >= 40.0 * s;
            let label = self.fit(label, room, 13.0);
            self.text(&label, left + 42.0 * s, middle - if both { 18.0 } else { 9.0 } * s, room, 13.0, faded(WHITE, t), true, None);
            if both {
                let note = self.fit(note, room, 11.0);
                self.text(&note, left + 42.0 * s, middle + 2.0 * s, room, 11.0, faded(GREY, t), false, None);
            }
        }

        let by = y + h - 50.0 * s;
        self.button(x + w / 2.0 - 124.0 * s, by, "On GitHub", GREY, Item::Web("https://github.com/Evilenor/Dictagram/releases"));
        self.button(x + w / 2.0 + 6.0 * s, by, "Got it", LINK, Item::News);
    }
}
