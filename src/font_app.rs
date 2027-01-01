//! What a click or a dropped file does on the "Font" page.
use std::path::PathBuf;

use super::*;
use crate::fonts;

impl App {
    pub(crate) fn fonts_show(&mut self, open: bool) {
        self.fonts_open = open;
        if !open {
            // the list and its previews give their memory back
            fonts::unlist();
            self.painter.previews = None;
        }
        self.query.clear();
        (self.scroll, self.entered) = (0.0, Instant::now());
        self.animate();
    }

    /// Takes the font into use at once, wherever it is used.
    pub(crate) fn use_font(&mut self, folder: String) {
        self.cfg.font = folder;
        if !self.painter.use_font(&self.cfg.font, self.cfg.font_all) {
            self.status = "That font can no longer be read, so the built-in one is used.".into();
        }
    }

    /// Font files dropped anywhere on the window are added; anything else waits to be transcribed.
    pub(crate) fn drop_files(&mut self, files: Vec<PathBuf>) {
        if self.are_texts(&files) && self.onboard.is_none() {
            return self.translate_files(files);
        }
        if files.is_empty() || !files.iter().all(|p| fonts::is_font(p)) || self.onboard.is_some() {
            return self.stage(files);
        }
        if !self.fonts_open {
            (self.tab, self.say_open, self.say_picking) = (Tab::Dictation, false, false);
            self.words_leave();
            self.words = Default::default();
            settings::SECTION.store(2, Ordering::SeqCst);
            self.fonts_show(true);
        }
        self.add_fonts(&files);
    }

    /// Font files from the file dialog, or dropped on the window.
    pub(crate) fn add_fonts(&mut self, files: &[PathBuf]) {
        match fonts::add_files(&fonts::root(), files) {
            Ok(folder) => {
                self.status.clear();
                self.use_font(folder);
                self.query.clear();
                self.scroll = 0.0;
            }
            Err(why) => self.status = why,
        }
        self.cfg.save();
        self.refresh();
    }

    pub(crate) fn font_click(&mut self, item: Item) {
        let root = fonts::root();
        self.status.clear();
        match item {
            Item::FontBuiltIn => self.use_font(String::new()),
            Item::FontAdded(i) => {
                if let Some((folder, _)) = fonts::added(&root).into_iter().nth(i) {
                    self.use_font(folder);
                }
            }
            Item::FontInstalled(i) => {
                let copied = fonts::listed().and_then(|list| list.fonts.get(i).map(|f| fonts::add_installed(&root, f)));
                match copied {
                    Some(Ok(folder)) => self.use_font(folder),
                    Some(Err(why)) => self.status = why,
                    None => {}
                }
            }
            // the first click arms, the second removes the copy
            Item::FontForget(i) if confirmed(settings::ARM_FONT - i) => {
                if let Some((folder, _)) = fonts::added(&root).into_iter().nth(i) {
                    if folder == self.cfg.font {
                        self.use_font(String::new());
                    }
                    if let Err(e) = fonts::forget(&root, &folder) {
                        self.status = format!("Could not remove the font: {e}");
                    }
                }
            }
            Item::FontAll(all) => {
                self.cfg.font_all = all;
                self.use_font(self.cfg.font.clone());
            }
            _ => {}
        }
    }
}
