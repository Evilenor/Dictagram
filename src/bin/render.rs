//! Draws every surface into PNG files on any system, without a window: `dictagram-render FOLDER`.
//! It compiles the app's own drawing modules, so comparing its output between two systems shows
//! whether they look the same, and CI sees when a change stops drawing from being portable.
#![allow(dead_code, non_snake_case)] // the app uses more of these modules than drawing does

#[path = "../canvas.rs"]
mod canvas;
#[path = "../changelog.rs"]
mod changelog;
#[path = "../config.rs"]
mod config;
#[path = "../downloads.rs"]
mod downloads;
#[path = "../fonts.rs"]
mod fonts;
#[path = "../glow.rs"]
mod glow;
#[path = "../history.rs"]
mod history;
#[path = "../jobs.rs"]
mod jobs;
#[path = "../keys.rs"]
mod keys;
#[path = "../mark.rs"]
mod mark;
#[path = "../overlay.rs"]
mod overlay;
#[path = "../player.rs"]
mod player;
#[path = "../popup.rs"]
mod popup;
#[path = "../render.rs"]
mod render;
#[path = "../settings.rs"]
mod settings;
#[path = "../translator.rs"]
mod translator;
#[path = "../unpack.rs"]
mod unpack;
#[path = "../update.rs"]
mod update;
#[path = "../words.rs"]
mod words;
#[path = "../worker.rs"]
mod worker;

use dictagram::download;

fn main() {
    render::render(std::env::args_os().nth(1).unwrap_or_else(|| ".".into()).as_ref());
}
