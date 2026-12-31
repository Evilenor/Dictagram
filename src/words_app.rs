//! What a click, a key or the edit box does on the "My words" page.
use super::*;
use crate::words::{Draft, Entry, Filter};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetCursorPos};

impl App {
    /// True when the click was this page's own. Before anything else is done, a finished entry is
    /// kept and an unfinished one let go.
    pub(crate) fn words_click(&mut self, item: Item) -> bool {
        // named before the list can change under the index
        let picked = match item {
            Item::WordEdit(i, _) | Item::WordDel(i) => self.words.list.get(i).cloned(),
            _ => None,
        };
        let armed = self.words.armed.take();
        match item {
            Item::WordBox(part) => {
                self.words_take_box();
                if let Some(d) = &mut self.words.draft {
                    d.part = part as usize;
                }
                self.words_type(true);
            }
            Item::WordSave => {
                self.words_take_box();
                self.words_commit();
            }
            Item::WordDrop => {
                self.words_take_box();
                self.words.draft = None;
            }
            _ => {
                self.words_leave();
                match item {
                    Item::Words => self.words_show(true),
                    Item::WordsBack => self.words_show(false),
                    Item::WordsOpenFile => open(&sys::words_file()),
                    Item::WordsFilter(k) => {
                        self.words.filter = [Filter::All, Filter::Words, Filter::Fixes][k.min(2) as usize];
                        self.scroll = 0.0;
                    }
                    Item::WordAdd(fix) => {
                        self.words.query.clear();
                        self.words.draft = Some(Draft { fix, ..Default::default() });
                        self.scroll = 0.0;
                        self.words_type(true);
                    }
                    Item::WordEdit(_, part) => {
                        if let Some(e) = picked {
                            self.words.draft = Some(Draft::of(&e, part as usize));
                            self.words_type(true);
                        }
                    }
                    Item::WordDel(_) => {
                        // the first click arms, the second deletes
                        if let Some(e) = picked {
                            if armed.as_ref() == Some(&e) {
                                self.words_change(Some(&e), None);
                            } else {
                                self.words.armed = Some(e);
                            }
                        }
                    }
                    Item::WordsExamples => {
                        for e in crate::words::examples() {
                            self.words_change(None, Some(e));
                        }
                    }
                    _ => {
                        if let Item::Tab(_) = item {
                            self.words_close();
                        }
                        return false;
                    }
                }
            }
        }
        self.refresh();
        true
    }

    fn words_close(&mut self) {
        if self.words.open {
            self.words = Default::default();
            self.scroll = 0.0;
        }
    }

    fn words_show(&mut self, open: bool) {
        self.words_close();
        self.words.open = open;
        if open {
            self.words_reload();
        }
        self.scroll = 0.0;
        self.entered = Instant::now();
        self.animate();
    }

    pub(crate) fn words_reload(&mut self) {
        match crate::words::read(&sys::words_file()) {
            Ok(list) => (self.words.list, self.words.broken) = (list, None),
            Err(why) => self.words.broken = Some(why),
        }
    }

    fn words_change(&mut self, old: Option<&Entry>, new: Option<Entry>) {
        match crate::words::change(&sys::words_file(), old, new) {
            Ok(list) => self.words.list = list,
            Err(why) => self.status = why,
        }
    }

    /// Saves the entry being typed, or keeps it on screen with the reason it cannot be saved.
    fn words_commit(&mut self) {
        let Some(d) = &self.words.draft else { return };
        let done = crate::words::make(d.fix, &d.text).and_then(|new| crate::words::change(&sys::words_file(), d.old.as_ref(), Some(new)));
        match done {
            Ok(list) => (self.words.list, self.words.draft) = (list, None),
            Err(why) => {
                if let Some(d) = &mut self.words.draft {
                    d.problem = Some(why);
                }
            }
        }
    }

    /// Reads the open box into the entry and closes it.
    fn words_take_box(&mut self) {
        if edit::file() != Some(sys::words_file()) {
            return;
        }
        let Some(f) = edit::take() else { return };
        let text = f.text();
        f.close();
        if let Some(d) = &mut self.words.draft {
            d.text[d.part] = text;
        }
    }

    /// The page is being left: a finished entry is saved, and a refused one says why.
    pub(crate) fn words_leave(&mut self) {
        self.words_take_box();
        if self.words.draft.as_ref().is_some_and(Draft::complete) {
            self.words_commit();
        }
        if let Some(why) = self.words.draft.take().and_then(|d| d.problem) {
            self.status = why;
        }
    }

    /// Lays a real edit box over the active box of the entry. `reveal` scrolls to it first.
    fn words_type(&mut self, reveal: bool) {
        let Some(d) = &self.words.draft else { return };
        let (part, text) = (d.part, d.text[d.part].clone());
        let want = Item::WordBox(part as u8);
        let at = |a: &App| a.page_hits.iter().rev().find(|h| h.1 == want).map(|h| h.0);
        self.paint_page();
        let mut c: windows_sys::Win32::Foundation::RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(self.page, &mut c) };
        let (top, bottom) = (64.0 * self.s, c.bottom as f32 - 24.0 * self.s);
        let Some(mut r) = at(self) else { return };
        let by = if r[1] + r[3] > bottom { r[1] + r[3] - bottom } else if r[1] < top { r[1] - top } else { 0.0 };
        if by != 0.0 {
            // a box scrolled out of view waits there; it does not pull the page back
            if !reveal {
                return;
            }
            self.scroll = (self.scroll + by).max(0.0);
            self.paint_page();
            let Some(now) = at(self) else { return };
            r = now;
        }
        let s = self.s;
        let area = [r[0] + 8.0 * s, r[1] + 4.0 * s, r[2] - 16.0 * s, r[3] - 8.0 * s];
        let mut field = edit::open(self.page, part, &text, area, s, crate::words::rtl(&text));
        field.of = sys::words_file();
        edit::put(field);
    }

    /// The edit box follows its row when the page scrolls.
    pub(crate) fn words_scrolled(&mut self, typing: bool) {
        if typing {
            self.words_type(false);
        }
    }

    /// Takes the open box before the page scrolls; true when it should come back.
    pub(crate) fn words_scrolling(&mut self) -> bool {
        let typing = edit::file() == Some(sys::words_file());
        if typing {
            self.words_take_box();
        }
        typing
    }

    /// What Enter, Tab, Esc or losing the focus does with the box that was just closed.
    pub(crate) fn words_edit_done(&mut self, what: usize, text: String) {
        let Some(d) = &mut self.words.draft else { return };
        d.text[d.part] = text;
        d.problem = None;
        let other = 1 - d.part;
        let step = d.fix
            && match what {
                edit::NEXT => d.part == 0,
                edit::BACK => d.part == 1,
                edit::CLOSE => d.text[other].trim().is_empty() && !d.text[d.part].trim().is_empty(),
                _ => false,
            };
        if what == edit::DROP {
            self.words.draft = None;
        } else if step {
            d.part = other;
            self.words_type(true);
        } else if what == edit::KEEP {
            // focus may have gone to a box or button of this same entry: that click decides
            if !self.words_pointer_on_draft() {
                if self.words.draft.as_ref().is_some_and(Draft::complete) {
                    self.words_commit();
                } else if self.words.draft.as_ref().is_some_and(|d| d.old.is_none() && d.empty()) {
                    self.words.draft = None;
                }
            }
        } else {
            self.words_commit();
            // Enter on a refused entry leaves the caret where it can be corrected
            self.words_type(true);
        }
        self.refresh();
    }

    fn words_pointer_on_draft(&self) -> bool {
        let mut p: windows_sys::Win32::Foundation::POINT = unsafe { std::mem::zeroed() };
        unsafe {
            GetCursorPos(&mut p);
            ScreenToClient(self.page, &mut p);
        }
        self.page_hits
            .iter()
            .rev()
            .find(|h| inside(h.0, p.x as f32, p.y as f32))
            .is_some_and(|h| matches!(h.1, Item::WordBox(_) | Item::WordSave | Item::WordDrop))
    }

    /// Esc: the entry first, then the search, then the page itself.
    pub(crate) fn words_escape(&mut self) {
        if self.words.draft.take().is_some() {
        } else if !self.words.query.is_empty() {
            self.words.query.clear();
        } else {
            self.words_show(false);
        }
        self.refresh();
    }
}
