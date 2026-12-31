//! The installer's share of the app's `fonts` module, which the shared canvas draws with:
//! Roboto only. It offers no choice of font and carries none of the app's other ones.

use std::path::{Path, PathBuf};

use cosmic_text::fontdb::Database;
use cosmic_text::{Attrs, Family, FontSystem};

pub const BUILT_IN: &str = "Roboto";

pub fn system() -> FontSystem {
    let mut fonts = FontSystem::new();
    fonts.db_mut().load_font_data(include_bytes!("../../assets/telegram/Roboto-Regular.ttf").to_vec());
    fonts.db_mut().load_font_data(include_bytes!("../../assets/telegram/rmedium.ttf").to_vec());
    fonts
}

#[derive(Clone, Copy)]
pub struct Look;

impl Look {
    pub fn attrs<'a>(self, family: &'a str) -> Attrs<'a> {
        Attrs::new().family(Family::Name(family))
    }
}

pub struct Face {
    pub folder: String,
    pub family: String,
    pub normal: Look,
    pub bold: Look,
}

impl Face {
    pub fn writes(&self, _: &Database, _: &str) -> bool {
        true
    }
}

pub struct Previews;

pub fn root() -> PathBuf {
    PathBuf::new()
}

pub fn load(_: &Path, _: &mut Database, _: &str) -> Option<Face> {
    None
}

pub fn unload(_: &mut Database, _: Face) {}

pub fn typing_with(_: Option<&Face>) {}
