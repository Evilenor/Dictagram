//! Speech models: what is listening now, one card for every language on this PC with its models
//! inside it, and everything else as a grid, one click from downloading.
use std::sync::atomic::Ordering::Relaxed;

use super::*;

const SOFT: Rgba = [255, 255, 255, 20];
const HOT: Rgba = [255, 255, 255, 46];

/// A language that is not on this PC yet.
pub(super) struct Tile {
    pub code: &'static str,
    pub name: String,
    pub note: String,
    pub mark: Mark,
    pub item: Item,
    /// Throws a running or half download away.
    pub cancel: Option<Item>,
}

#[derive(Clone, Copy)]
pub(super) enum Mark { Get, Resume, Busy(u32), Pick(bool) }

fn stem(p: &Pack) -> &'static str {
    p.file.trim_end_matches(".tzf")
}

fn packs_of<'a>(m: &'a Model, code: &str) -> Vec<&'a Pack> {
    m.packs.iter().filter(|p| stem(p).split('-').any(|c| c == code)).collect()
}

/// The model a language uses: the saved choice, else the best of those that are here.
fn in_use(folder: &str, code: &str, packs: &[&Pack]) -> Option<&'static str> {
    let order: &[&str] = match code { "en" => &["en-ru-uk", "en-es-it-pt", "en-fa"], "fa" => &["fa", "en-fa"], _ => &[] };
    let have: Vec<&'static str> = packs.iter().filter(|p| matches!(p.state, State::Installed)).map(|p| stem(p)).collect();
    let saved = std::fs::read_to_string(std::path::Path::new(folder).join(format!("{code}.use"))).unwrap_or_default();
    have.iter().find(|h| **h == saved.trim()).or_else(|| order.iter().find_map(|o| have.iter().find(|h| *h == o))).or(have.first()).copied()
}

fn percent(done: u64, total: u64) -> u32 {
    (done * 100 / total.max(1)).min(99) as u32
}

fn tile_of(m: &Model, l: &Lang, open: &str) -> Tile {
    let packs = packs_of(m, l.code);
    // a download of any of its models shows on the tile
    let moving = packs.iter().find(|p| matches!(p.state, State::Loading { .. } | State::Partial(_) | State::Failed(_)));
    let (state, pack) = moving.map_or((&l.state, l.pack), |p| (&p.state, p.pack));
    let size = format!("{} MB", l.mb);
    let native = if l.native == l.name { String::new() } else { format!("{}\u{200e}  \u{b7}  ", l.native) };
    let with = if l.with.is_empty() { String::new() } else { format!("  \u{b7}  with {}", l.with) };
    let (mark, item, cancel, note) = match state {
        State::Loading { done, total, queued: true, .. } => (Mark::Busy(percent(*done, *total)), Item::Pause(pack), Some(Item::Discard(pack)), "Waiting for its turn".into()),
        State::Loading { done, total, .. } => (Mark::Busy(percent(*done, *total)), Item::Pause(pack), Some(Item::Discard(pack)), format!("{}%  \u{b7}  {} of {}", percent(*done, *total), mb(*done), mb(*total))),
        State::Partial(done) => (Mark::Resume, Item::Download(pack), Some(Item::Discard(pack)), format!("Paused, {} kept", mb(*done))),
        State::Failed(e) => (Mark::Resume, Item::Download(pack), Some(Item::Discard(pack)), e.clone()),
        _ if packs.len() > 1 => (Mark::Pick(open == l.code), Item::Expand(l.code), None, format!("{native}{} models", packs.len())),
        _ => (Mark::Get, Item::Download(pack), None, format!("{native}{size}{with}")),
    };
    Tile { code: l.code, name: l.name.to_string(), note, mark, item, cancel }
}

impl Page<'_> {
    /// Cards come up one after another; returns what to take back once this one is drawn.
    fn rise(&mut self) -> f32 {
        let rise = (1.0 - ease((self.entered * 1.8 - self.card_no as f32 * 0.2).clamp(0.0, 1.0))) * 24.0 * self.s;
        self.card_no += 1;
        self.y += rise;
        rise
    }

    fn seen(&self, y: f32, h: f32) -> bool {
        y + h >= 0.0 && y <= self.pix.height() as f32
    }

    pub(super) fn speech_models(&mut self, m: &Model) {
        let query = m.query.to_lowercase();
        let open = *OPEN.lock().unwrap();
        let hit = |l: &&Lang| query.is_empty() || l.name.to_lowercase().contains(&query) || l.native.to_lowercase().contains(&query) || l.code == query;
        let here: Vec<&Lang> = m.languages.iter().filter(|l| matches!(l.state, State::Installed) && !l.archived).filter(hit).collect();
        let parked: Vec<&Lang> = m.languages.iter().filter(|l| matches!(l.state, State::Installed) && l.archived).filter(hit).collect();
        let mut others: Vec<&Lang> = m.languages.iter().filter(|l| !matches!(l.state, State::Installed)).filter(hit).collect();
        others.sort_by_key(|l| (!l.suggested, l.name));

        if query.is_empty() {
            if m.languages.iter().any(|l| matches!(l.state, State::Installed)) {
                self.listening(m);
            } else {
                self.welcome(m);
            }
        } else if here.is_empty() && parked.is_empty() && others.is_empty() {
            self.title("No language by that name");
            return;
        }
        if !here.is_empty() {
            self.title("On this PC");
            here.iter().for_each(|l| self.language_card(m, l));
        }
        if !parked.is_empty() {
            self.title("Archived, used only when you select it");
            parked.iter().for_each(|l| self.language_card(m, l));
        }
        let (mine, rest): (Vec<&Lang>, Vec<&Lang>) = others.into_iter().partition(|l| l.suggested);
        for (title, list) in [("For your keyboards", mine), ("Add a language", rest)] {
            if !list.is_empty() {
                self.title(title);
                let tiles = list.into_iter().map(|l| tile_of(m, l, open)).collect();
                self.grid(Some(m), tiles);
            }
        }
    }

    /// What dictation listens for right now, and how much is on this PC.
    fn listening(&mut self, m: &Model) {
        let rise = self.rise();
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let h = 96.0 * s;
        let only = m.languages.iter().find(|l| l.selected);
        let active: Vec<&str> = m.languages.iter().filter(|l| matches!(l.state, State::Installed) && !l.archived).map(|l| l.name).collect();
        let count = m.languages.iter().filter(|l| matches!(l.state, State::Installed)).count();
        let bytes: u64 = m.packs.iter().filter(|p| matches!(p.state, State::Installed)).map(|p| p.bytes as u64).sum();
        self.card([x, y, w, h], 22.0);
        if self.hover == Some(Item::Auto) && only.is_some() {
            fill(&mut self.pix, [x + 5.0 * s, y + 5.0 * s, w - 10.0 * s, h - 10.0 * s], 24.0 * s, [255, 255, 255, (14.0 * self.glow) as u8]);
        }
        crate::canvas::face(&mut self.pix, [x + 20.0 * s, y + h / 2.0 - 24.0 * s, 48.0 * s, 48.0 * s], 24.0 * s, s, 1.0);
        self.icon(Icon::Mic, x + 30.0 * s, y + h / 2.0 - 14.0 * s, WHITE);
        let room = w - 84.0 * s - 150.0 * s;
        let (head, says) = match only {
            Some(l) => (format!("Only {}", l.name), "Nothing else is written until you switch back".to_string()),
            None => ("Auto-Detect".to_string(), match active.as_slice() {
                [] => "Every language here is archived".to_string(),
                [a] => format!("Listening for {a}"),
                [a, b] => format!("Listening for {a} and {b}"),
                [a, b, more @ ..] => format!("Listening for {a}, {b} and {} more", more.len()),
            }),
        };
        let head = self.fit(&head, room, 17.0);
        self.text(&head, x + 84.0 * s, y + 14.0 * s, room, 17.0, WHITE, true, None);
        let says = self.fit(&says, room, 12.5);
        self.text(&says, x + 84.0 * s, y + 42.0 * s, room, 12.5, [200, 200, 206, 255], false, None);
        let stored = format!("{count} language{}  \u{b7}  {} on this PC", if count == 1 { "" } else { "s" }, mb(bytes));
        self.text(&stored, x + 84.0 * s, y + 64.0 * s, room, 11.5, GREY, false, None);
        let b = [x + w - 138.0 * s, y + h / 2.0 - 16.0 * s, 120.0 * s, 32.0 * s];
        if only.is_some() {
            crate::canvas::face(&mut self.pix, b, 16.0 * s, s, 1.0);
            self.text("Auto-Detect", b[0], b[1] + 6.0 * s, b[2], 13.0, WHITE, true, Some(Align::Center));
        } else {
            fill(&mut self.pix, b, 16.0 * s, [76, 190, 110, 38]);
            disc(&mut self.pix, b[0] + 22.0 * s, b[1] + 16.0 * s, 4.0 * s, GREEN);
            self.text("Automatic", b[0] + 14.0 * s, b[1] + 6.0 * s, b[2] - 14.0 * s, 13.0, WHITE, true, Some(Align::Center));
        }
        self.hits.push(([x, y, w, h], Item::Auto));
        self.y += h + 12.0 * s - rise;
    }

    /// One language on this PC: what to do with it on top, its models underneath.
    fn language_card(&mut self, m: &Model, l: &Lang) {
        let rise = self.rise();
        self.heading();
        let (s, x, w, y) = (self.s, self.x, self.w, self.y);
        let packs = packs_of(m, l.code);
        let used = in_use(&m.folder, l.code, &packs);
        let h = (64.0 + 46.0 * packs.len() as f32 + 8.0) * s;
        if self.seen(y, h) {
            crate::overlay::slab(&mut self.pix, [x, y, w, h], 26.0 * s, [12, 12, 15], true, s);
            let cy = y + 32.0 * s;
            if l.archived {
                disc(&mut self.pix, x + 36.0 * s, cy, 18.0 * s, [44, 44, 48, 255]);
            } else {
                crate::canvas::face(&mut self.pix, [x + 18.0 * s, cy - 18.0 * s, 36.0 * s, 36.0 * s], 18.0 * s, s, 1.0);
            }
            self.text(&l.code.to_uppercase(), x + 16.0 * s, cy - 9.0 * s, 40.0 * s, 11.5, WHITE, true, Some(Align::Center));

            // archive at the far end, "only this" beside it
            let item = Item::Archive(l.code);
            let hot = self.hover == Some(item);
            let wide = if hot { 84.0 } else { 32.0 } * s;
            let archive = [x + w - 16.0 * s - wide, cy - 16.0 * s, wide, 32.0 * s];
            fill(&mut self.pix, archive, 16.0 * s, if hot { HOT } else { SOFT });
            if hot {
                self.text(if l.archived { "Restore" } else { "Archive" }, archive[0], archive[1] + 6.0 * s, wide, 13.0, WHITE, true, Some(Align::Center));
            } else {
                self.p.glyph(&mut self.pix, if l.archived { '\u{E7A7}' } else { '\u{E7B8}' }, archive[0] + 16.0 * s, cy, 13.0 * s, GREY);
            }
            let only = if l.selected { Item::Auto } else { Item::Select(l.code) };
            let (label, bw) = if l.selected { ("Only this one", 118.0) } else if l.archived { ("Select", 88.0) } else { ("Use only this", 118.0) };
            let b = [archive[0] - (bw + 8.0) * s, cy - 15.0 * s, bw * s, 30.0 * s];
            if l.selected {
                crate::canvas::face(&mut self.pix, b, 15.0 * s, s, 1.0);
            } else {
                fill(&mut self.pix, b, 15.0 * s, if self.hover == Some(only) { HOT } else { SOFT });
            }
            self.text(label, b[0], b[1] + 5.0 * s, b[2], 12.5, WHITE, true, Some(Align::Center));

            let room = b[0] - x - 74.0 * s;
            let name = self.fit(l.name, room, 16.0);
            self.text(&name, x + 66.0 * s, y + 12.0 * s, room, 16.0, if l.archived { GREY } else { WHITE }, true, None);
            let mut note = if l.native == l.name { String::new() } else { format!("{}\u{200e}  \u{b7}  ", l.native) };
            note += if l.archived { "Archived" } else if l.selected { "The only language written" } else { "Picked up by Auto-Detect" };
            let note = self.fit(&format!("\u{200e}{note}"), room, 11.5);
            self.text(&note, x + 66.0 * s, y + 36.0 * s, room, 11.5, GREY, false, None);
            self.hits.push((b, only));
            self.hits.push((archive, item));

            fill(&mut self.pix, [x + 20.0 * s, y + 63.0 * s, w - 40.0 * s, s], 0.0, EDGE);
            for (i, p) in packs.iter().enumerate() {
                self.model_row(l.code, p, used, [x, y + (66.0 + 46.0 * i as f32) * s, w, 46.0 * s]);
            }
        }
        self.y += h + 10.0 * s - rise;
    }

    /// One model file of a language: which one writes it, and what can be done with it.
    fn model_row(&mut self, code: &'static str, p: &Pack, used: Option<&str>, a: Area) {
        let s = self.s;
        let [x, y, w, h] = a;
        let cy = y + h / 2.0;
        let installed = matches!(p.state, State::Installed);
        let on = installed && used == Some(stem(p));
        let (item, pill, quiet) = match p.state {
            State::Installed => (Item::Use(code, p.pack), (!on).then_some("Use"), None),
            State::Missing => (Item::Download(p.pack), Some("Download"), Some(("Copy link", Item::CopyLink(p.pack)))),
            State::Partial(_) => (Item::Download(p.pack), Some("Resume"), Some(("Discard", Item::Discard(p.pack)))),
            State::Failed(_) => (Item::Download(p.pack), Some("Retry"), Some(("Discard", Item::Discard(p.pack)))),
            State::Loading { .. } => (Item::Pause(p.pack), None, Some(("Cancel", Item::Discard(p.pack)))),
        };
        let bin = installed.then_some(Item::Remove(p.pack));
        let over = self.hover == Some(item) || quiet.is_some_and(|q| self.hover == Some(q.1)) || bin.is_some() && self.hover == bin;
        if over {
            fill(&mut self.pix, [x + 8.0 * s, y + 2.0 * s, w - 16.0 * s, h - 4.0 * s], 16.0 * s, [255, 255, 255, (13.0 * self.glow) as u8]);
        }
        self.hits.push((a, item));

        if on {
            crate::canvas::face(&mut self.pix, [x + 27.0 * s, cy - 9.0 * s, 18.0 * s, 18.0 * s], 9.0 * s, s, 1.0);
            disc(&mut self.pix, x + 36.0 * s, cy, 3.4 * s, WHITE);
        } else {
            ring(&mut self.pix, x + 36.0 * s, cy, 8.0 * s, [255, 255, 255, if installed { 120 } else { 55 }], 1.5 * s);
        }

        let mut right = x + w - 16.0 * s;
        if let (Some(bin), State::Installed) = (bin, &p.state) {
            let hot = self.hover == Some(bin);
            if !hot {
                let _ = ARMED.compare_exchange(p.pack, usize::MAX, Relaxed, Relaxed);
            }
            let armed = ARMED.load(Relaxed) == p.pack;
            let wide = if armed { 80.0 } else { 30.0 } * s;
            let b = [right - wide, cy - 15.0 * s, wide, 30.0 * s];
            fill(&mut self.pix, b, 15.0 * s, if armed { [229, 78, 70, 255] } else if hot { [229, 78, 70, 90] } else { SOFT });
            if armed {
                self.text("Delete?", b[0], b[1] + 5.0 * s, wide, 12.5, WHITE, true, Some(Align::Center));
            } else {
                self.p.glyph(&mut self.pix, '\u{E74D}', b[0] + wide / 2.0, cy, 12.0 * s, if hot { WHITE } else { GREY });
            }
            self.hits.push((b, bin));
            right = b[0] - 8.0 * s;
        }
        if let State::Loading { done, total, .. } = p.state {
            let pc = percent(done, total);
            let b = [right - 92.0 * s, cy - 14.0 * s, 92.0 * s, 28.0 * s];
            fill(&mut self.pix, b, 14.0 * s, [255, 255, 255, 36]);
            fill(&mut self.pix, [b[0], b[1], (b[2] * pc as f32 / 100.0).max(28.0 * s), b[3]], 14.0 * s, [65, 156, 255, 190]);
            self.text(&format!("{pc}%"), b[0], b[1] + 4.0 * s, b[2], 12.5, WHITE, true, Some(Align::Center));
            right = b[0] - 8.0 * s;
        } else if let Some(label) = pill {
            let wide = if installed { 60.0 } else { 92.0 } * s;
            let b = [right - wide, cy - 14.0 * s, wide, 28.0 * s];
            if installed {
                fill(&mut self.pix, b, 14.0 * s, if over { HOT } else { SOFT });
            } else {
                crate::canvas::face(&mut self.pix, b, 14.0 * s, s, 1.0);
                if self.hover == Some(item) {
                    fill(&mut self.pix, b, 14.0 * s, [255, 255, 255, 36]);
                }
            }
            self.text(label, b[0], b[1] + 4.0 * s, wide, 12.5, WHITE, true, Some(Align::Center));
            right = b[0] - 8.0 * s;
        }
        if let Some((label, q)) = quiet.filter(|_| over) {
            let b = [right - 76.0 * s, cy - 14.0 * s, 76.0 * s, 28.0 * s];
            let hot = if label == "Copy link" { WHITE } else { RED };
            self.text(label, b[0], b[1] + 4.0 * s, b[2], 12.5, if self.hover == Some(q) { hot } else { GREY }, true, Some(Align::Center));
            self.hits.push((b, q));
            right = b[0] - 8.0 * s;
        }

        let room = right - x - 62.0 * s;
        let label = if stem(p).contains('-') { p.title.clone() } else { format!("{} only", p.title) };
        let label = self.fit(&label, room, 13.5);
        self.text(&label, x + 58.0 * s, y + 5.0 * s, room, 13.5, if installed { WHITE } else { [196, 196, 202, 255] }, on, None);
        let size = mb(p.bytes as u64);
        let (note, colour) = match &p.state {
            State::Installed if on => (format!("In use  \u{b7}  {size}  \u{b7}  {}", p.file), LINK),
            State::Installed => (format!("Ready  \u{b7}  {size}  \u{b7}  {}", p.file), GREY),
            State::Missing => (format!("{size}  \u{b7}  {}", if stem(p).contains('-') { "one model for several languages" } else { "this language alone" }), GREY),
            State::Partial(done) => (format!("Paused, {} of {size} kept", mb(*done)), GREY),
            State::Failed(e) => (e.clone(), RED),
            state => (progress_note(state), LINK),
        };
        let note = self.fit(&note, room, 11.0);
        self.text(&note, x + 58.0 * s, y + 25.0 * s, room, 11.0, colour, false, None);
    }

    /// Languages to add, two to a row. One with several models opens into a card of them.
    pub(super) fn grid(&mut self, m: Option<&Model>, tiles: Vec<Tile>) {
        let rise = self.rise();
        self.heading();
        let (s, x, w) = (self.s, self.x, self.w);
        let (wide, tall, gap) = ((w - 10.0 * s) / 2.0, 60.0 * s, 8.0 * s);
        let mut column = 0;
        for t in tiles {
            if let (Mark::Pick(true), Some(m)) = (t.mark, m) {
                if column == 1 {
                    self.y += tall + gap;
                    column = 0;
                }
                let packs = packs_of(m, t.code);
                let h = tall + (46.0 * packs.len() as f32 + 8.0) * s;
                if self.seen(self.y, h) {
                    let y = self.y;
                    crate::overlay::slab(&mut self.pix, [x, y, w, h], 26.0 * s, [12, 12, 15], true, s);
                    self.tile_face(&t, [x, y, w, tall]);
                    for (i, p) in packs.iter().enumerate() {
                        self.model_row(t.code, p, None, [x, y + tall + 46.0 * i as f32 * s, w, 46.0 * s]);
                    }
                }
                self.y += h + gap;
                continue;
            }
            if self.seen(self.y, tall) {
                let a = [x + column as f32 * (wide + 10.0 * s), self.y, wide, tall];
                crate::overlay::slab(&mut self.pix, a, 22.0 * s, [12, 12, 15], true, s);
                self.tile_face(&t, a);
            }
            column += 1;
            if column == 2 {
                column = 0;
                self.y += tall + gap;
            }
        }
        if column == 1 {
            self.y += tall + gap;
        }
        self.y += 8.0 * s - rise;
    }

    fn tile_face(&mut self, t: &Tile, a: Area) {
        let s = self.s;
        let [x, y, w, h] = a;
        let cy = y + h / 2.0;
        let cancel_hot = t.cancel.is_some_and(|c| self.hover == Some(c));
        let over = self.hover == Some(t.item) || cancel_hot;
        if over {
            fill(&mut self.pix, [x + 4.0 * s, y + 4.0 * s, w - 8.0 * s, h - 8.0 * s], 20.0 * s, [255, 255, 255, (14.0 * self.glow) as u8]);
        }
        self.hits.push((a, t.item));
        disc(&mut self.pix, x + 30.0 * s, cy, 16.0 * s, [46, 48, 58, 255]);
        self.text(&t.code.to_uppercase(), x + 10.0 * s, cy - 8.0 * s, 40.0 * s, 10.5, WHITE, true, Some(Align::Center));

        let cx = x + w - 28.0 * s;
        match t.mark {
            Mark::Get if over => {
                crate::canvas::face(&mut self.pix, [cx - 14.0 * s, cy - 14.0 * s, 28.0 * s, 28.0 * s], 14.0 * s, s, 1.0);
                self.arrow(cx, cy, WHITE);
            }
            Mark::Get => {
                disc(&mut self.pix, cx, cy, 14.0 * s, SOFT);
                self.arrow(cx, cy, LINK);
            }
            Mark::Resume => {
                crate::canvas::face(&mut self.pix, [cx - 14.0 * s, cy - 14.0 * s, 28.0 * s, 28.0 * s], 14.0 * s, s, 1.0);
                self.p.glyph(&mut self.pix, '\u{E768}', cx, cy, 11.0 * s, WHITE);
            }
            Mark::Busy(pc) => {
                disc(&mut self.pix, cx, cy, 14.0 * s, SOFT);
                self.p.glyph(&mut self.pix, '\u{E769}', cx, cy, 11.0 * s, WHITE);
                let track = [x + 24.0 * s, y + h - 6.0 * s, w - 48.0 * s, 2.5 * s];
                fill(&mut self.pix, track, 1.25 * s, EDGE);
                fill(&mut self.pix, [track[0], track[1], (track[2] * pc as f32 / 100.0).max(3.0 * s), track[3]], 1.25 * s, BLUE);
            }
            Mark::Pick(open) => {
                disc(&mut self.pix, cx, cy, 14.0 * s, SOFT);
                self.p.glyph(&mut self.pix, if open { '\u{E70E}' } else { '\u{E70D}' }, cx, cy, 10.0 * s, WHITE);
            }
        }
        let mut taken = 48.0 * s;
        if let Some(c) = t.cancel.filter(|_| over) {
            let bx = cx - 34.0 * s;
            disc(&mut self.pix, bx, cy, 13.0 * s, if cancel_hot { [229, 78, 70, 200] } else { SOFT });
            self.p.glyph(&mut self.pix, '\u{E8BB}', bx, cy, 8.0 * s, WHITE);
            self.hits.push(([bx - 13.0 * s, cy - 13.0 * s, 26.0 * s, 26.0 * s], c));
            taken += 32.0 * s;
        }
        let room = w - 54.0 * s - taken;
        let name = self.fit(&t.name, room, 13.5);
        self.text(&name, x + 54.0 * s, y + 10.0 * s, room, 13.5, WHITE, true, None);
        let note = self.fit(&format!("\u{200e}{}", t.note), room, 11.0);
        self.text(&note, x + 54.0 * s, y + 32.0 * s, room, 11.0, GREY, false, None);
    }

    /// Down into a tray.
    fn arrow(&mut self, cx: f32, cy: f32, c: Rgba) {
        let s = self.s;
        line(&mut self.pix, (cx, cy - 6.0 * s), (cx, cy + 2.5 * s), c, 1.6 * s);
        line(&mut self.pix, (cx - 3.8 * s, cy - 1.2 * s), (cx, cy + 2.6 * s), c, 1.6 * s);
        line(&mut self.pix, (cx + 3.8 * s, cy - 1.2 * s), (cx, cy + 2.6 * s), c, 1.6 * s);
        line(&mut self.pix, (cx - 5.0 * s, cy + 6.2 * s), (cx + 5.0 * s, cy + 6.2 * s), c, 1.6 * s);
    }
}
