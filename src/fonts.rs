//! Which fonts the window and the panel write with.
//!
//! Roboto and Vazirmatn travel inside the program, so Latin, Cyrillic, Greek and Arabic script
//! look the same on every PC; other scripts use Windows' own fonts. A font the user chooses,
//! installed or from a file, is copied into data\fonts\<folder>\ and only that folder's name is
//! written down, so a portable copy carries its font with it.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use cosmic_text::fontdb::{Database, FaceInfo, ID, Source};
use cosmic_text::skrifa::{FontRef, MetadataProvider, Tag};
use cosmic_text::{Attrs, Buffer, Color, Fallback, Family, FontSystem, Metrics, PlatformFallback, Shaping, Stretch, Style, SwashCache, Weight};
use tiny_skia::Pixmap;
use unicode_script::Script;

const ROBOTO: &[u8] = include_bytes!("../assets/telegram/Roboto-Regular.ttf");
const ROBOTO_MEDIUM: &[u8] = include_bytes!("../assets/telegram/rmedium.ttf");
const VAZIRMATN: &[u8] = include_bytes!("../assets/fonts/Vazirmatn.ttf");
/// The app's symbols under Windows' codes, for systems without that font (tools/icons.py).
const ICON_FONT: &[u8] = include_bytes!("../assets/fonts/Icons.ttf");
pub const ICONS: &str = "Dictagram Icons";
/// The arrows and key marks written inside text, for the same systems (tools/icons.py).
const MARK_FONT: &[u8] = include_bytes!("../assets/fonts/Marks.ttf");
const MARKS: &str = "Dictagram Marks";
pub const BUILT_IN: &str = "Roboto";
pub const ARABIC: &str = "Vazirmatn";
const MAX_BYTES: u64 = 64 << 20;
const MAX_FILES: usize = 8;
/// A letter or two of every script a font might be for.
const LETTERS: &str = "aAاаαאअআਅઅஅఅಅഅඅกກཀကაԱሀកあア中한ㄅ";

/// The text library's substitutes, with the carried font first for Arabic script.
struct Carried {
    windows: PlatformFallback,
    common: Vec<&'static str>,
}

impl Fallback for Carried {
    fn common_fallback(&self) -> &[&'static str] {
        &self.common
    }
    fn forbidden_fallback(&self) -> &[&'static str] {
        self.windows.forbidden_fallback()
    }
    fn script_fallback(&self, script: Script, locale: &str) -> &[&'static str] {
        match script {
            Script::Arabic => &[ARABIC, "Segoe UI"],
            _ => self.windows.script_fallback(script, locale),
        }
    }
}

fn family_of(f: &FaceInfo) -> &str {
    f.families.first().map_or("", |n| n.0.as_str())
}

/// Every installed font, with the two carried ones in place of any installed copy of them.
pub fn system() -> FontSystem {
    // where Windows' fonts are, they write the marks too
    with_marks(dictagram::platform::icon_family().is_none())
}

/// `marks`: whether the carried marks come before the system's substitutes.
fn with_marks(marks: bool) -> FontSystem {
    let mut db = Database::new();
    db.load_system_fonts();
    let theirs: Vec<ID> = db.faces().filter(|f| [BUILT_IN, ARABIC].contains(&family_of(f))).map(|f| f.id).collect();
    theirs.into_iter().for_each(|id| db.remove_face(id));
    for data in [ROBOTO, ROBOTO_MEDIUM, VAZIRMATN, ICON_FONT, MARK_FONT] {
        db.load_font_source(Source::Binary(Arc::new(data)));
    }
    let windows = PlatformFallback;
    let common = std::iter::once(ARABIC).chain(marks.then_some(MARKS)).chain(windows.common_fallback().iter().copied()).collect();
    FontSystem::new_with_locale_and_db_and_fallback(dictagram::platform::locale(), db, Carried { windows, common })
}

/// How a family is asked for: by a weight it really has, or the library takes another font.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Look {
    pub weight: u16,
    pub style: Style,
    pub stretch: Stretch,
}

impl Look {
    pub fn attrs<'a>(self, family: &'a str) -> Attrs<'a> {
        Attrs::new().family(Family::Name(family)).weight(Weight(self.weight)).style(self.style).stretch(self.stretch)
    }
}

fn weights(db: &Database, id: ID) -> Option<(u16, u16)> {
    db.with_face_data(id, |data, index| {
        let axis = FontRef::from_index(data, index).ok()?.axes().get_by_tag(Tag::new(b"wght"))?;
        Some((axis.min_value() as u16, axis.max_value() as u16))
    })
    .flatten()
}

/// Of a family's faces, the one for plain text and the one for bold: upright and of normal
/// width if there is such a one, then the nearest weight.
fn choose(db: &Database, ids: &[ID]) -> Option<[(ID, Look); 2]> {
    let faces: Vec<&FaceInfo> = ids.iter().filter_map(|&id| db.face(id)).collect();
    let rank = |f: &FaceInfo| (f.style != Style::Normal, f.stretch.to_number().abs_diff(Stretch::Normal.to_number()));
    let best = faces.iter().map(|f| rank(f)).min()?;
    let upright: Vec<(&FaceInfo, Option<(u16, u16)>)> = faces.into_iter().filter(|f| rank(f) == best).map(|f| (f, weights(db, f.id))).collect();
    let pick = |wanted: u16, bold: bool| {
        upright.iter().map(|(f, range)| {
            let weight = range.map_or(f.weight.0, |(low, high)| wanted.clamp(low.min(high), high));
            // for bold: a heavy one before any light one
            let cost = if bold && weight < 500 { 2000 - weight } else { weight.abs_diff(wanted) };
            (cost, f.id, Look { weight, style: f.style, stretch: f.stretch })
        })
        .min_by_key(|x| x.0)
        .map(|x| (x.1, x.2))
    };
    Some([pick(400, false)?, pick(600, true)?])
}

/// Whether text can be read in this face: it has letters, and is not a set of symbols.
fn readable(data: &[u8], index: u32) -> bool {
    FontRef::from_index(data, index).is_ok_and(|f| {
        let map = f.charmap();
        !map.is_symbol() && LETTERS.chars().any(|c| map.map(c).is_some())
    })
}

fn has_all(data: &[u8], index: u32, text: &str) -> bool {
    FontRef::from_index(data, index).is_ok_and(|f| {
        let map = f.charmap();
        text.chars().filter(|c| !c.is_whitespace()).all(|c| map.map(c).is_some())
    })
}

/// A few letters that show what a face is for.
fn sample(data: &[u8], index: u32) -> String {
    if has_all(data, index, "Aa") {
        return "Aa".into();
    }
    if has_all(data, index, "ابج") {
        return "ابج".into();
    }
    let own = LETTERS.chars().find(|c| has_all(data, index, &c.to_string()));
    own.map_or_else(String::new, |c| c.to_string())
}

fn plain(folder: &str) -> bool {
    // a backslash too, on every system: no folder made here has one (see `folder_for`)
    !folder.starts_with('.') && !folder.contains('\\') && Path::new(folder).file_name().is_some_and(|n| n == folder)
}

pub fn root() -> PathBuf {
    dictagram::data_dir().join("fonts")
}

pub fn is_font(path: &Path) -> bool {
    path.extension().is_some_and(|x| ["ttf", "otf", "ttc", "otc"].iter().any(|k| x.eq_ignore_ascii_case(k)))
}

fn font_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file() && is_font(p)).collect();
    files.sort();
    files
}

fn family_in(root: &Path, folder: &str) -> Option<String> {
    let name = std::fs::read_to_string(root.join(folder).join("family.txt")).ok()?;
    Some(name.trim().to_string()).filter(|n| !n.is_empty())
}

/// (folder, family) of each font that was added.
pub fn added(root: &Path) -> Vec<(String, String)> {
    let folders = std::fs::read_dir(root).into_iter().flatten().flatten().filter(|e| e.path().is_dir());
    let mut list: Vec<(String, String)> = folders
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|f| plain(f) && !font_files(&root.join(f)).is_empty())
        .filter_map(|f| family_in(root, &f).map(|family| (f, family)))
        .collect();
    list.sort_by_key(|x| x.1.to_lowercase());
    list
}

pub fn forget(root: &Path, folder: &str) -> std::io::Result<()> {
    if !plain(folder) {
        return Ok(());
    }
    std::fs::remove_dir_all(root.join(folder))
}

fn folder_for(family: &str) -> String {
    let clean: String = family.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).take(60).collect();
    let clean = clean.trim_matches([' ', '.']).to_string();
    let stem = clean.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
    if clean.is_empty() || device { format!("font {clean}").trim().to_string() } else { clean }
}

/// The weights, styles and widths a file holds.
fn shapes(path: &Path) -> Vec<(u16, Style, Stretch)> {
    let mut db = Database::new();
    let Ok(data) = std::fs::read(path) else { return Vec::new() };
    db.load_font_source(Source::Binary(Arc::new(data)));
    db.faces().map(|f| (f.weight.0, f.style, f.stretch)).collect()
}

/// Copies one family's files into its folder. What was added for it before stays, unless one of
/// the new files has the same weight. All or nothing: it is built aside and then moved in.
fn store(root: &Path, family: &str, files: &[PathBuf]) -> Result<String, String> {
    let said = |e: std::io::Error| format!("Could not save the font: {e}");
    let base = folder_for(family);
    let (mut folder, mut n) = (base.clone(), 1);
    while family_in(root, &folder).is_some_and(|f| f != family) {
        n += 1;
        folder = format!("{base} {n}");
    }
    let (dir, new) = (root.join(&folder), root.join(format!(".new-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(said)?;
    let done = (|| {
        let coming: Vec<_> = files.iter().flat_map(|p| shapes(p)).collect();
        let kept = font_files(&dir).into_iter().filter(|p| !shapes(p).iter().any(|s| coming.contains(s)));
        for from in kept.chain(files.iter().cloned()) {
            let name = from.file_name().ok_or_else(|| "That file has no name".to_string())?;
            std::fs::copy(&from, new.join(name)).map_err(said)?;
        }
        if font_files(&new).len() > MAX_FILES {
            return Err(format!("Keep it to {MAX_FILES} files for one font"));
        }
        std::fs::write(new.join("family.txt"), family).map_err(said)?;
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(said)?;
        }
        std::fs::rename(&new, &dir).map_err(said)
    })();
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&new);
    }
    done.map(|()| folder)
}

/// Whether the face really puts letters on the screen. A damaged file must not take the app down.
fn draws(data: Arc<Vec<u8>>) -> bool {
    std::panic::catch_unwind(move || {
        let mut db = Database::new();
        let ids = db.load_font_source(Source::Binary(data));
        let Some((id, look)) = choose(&db, &ids).map(|c| c[0]) else { return false };
        let Some(family) = db.face(id).map(|f| family_of(f).to_string()) else { return false };
        let Some(text) = db.with_face_data(id, sample) else { return false };
        let mut system = FontSystem::new_with_locale_and_db("en-US".into(), db);
        let attrs = look.attrs(&family);
        let mut buffer = Buffer::new(&mut system, Metrics::new(24.0, 36.0));
        buffer.set_size(Some(400.0), None);
        buffer.set_rich_text([(text.as_str(), attrs.clone())], &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut system, false);
        let mut seen = false;
        buffer.draw(&mut system, &mut SwashCache::new(), Color::rgb(255, 255, 255), |_, _, _, _, c| seen |= c.a() > 0);
        seen
    })
    .unwrap_or(false)
}

/// The family of a font file, if words can be written with it.
fn inspect(path: &Path) -> Result<String, String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    if path.extension().is_some_and(|x| x.to_string_lossy().to_ascii_lowercase().starts_with("woff")) {
        return Err(format!("{name} is a web font. Use its TTF or OTF file"));
    }
    if !is_font(path) {
        return Err(format!("{name} is not a TTF or OTF font"));
    }
    let size = std::fs::metadata(path).map_err(|e| format!("{name}: {e}"))?.len();
    if size > MAX_BYTES {
        return Err(format!("{name} is larger than {} MB", MAX_BYTES >> 20));
    }
    let data = Arc::new(std::fs::read(path).map_err(|e| format!("{name}: {e}"))?);
    let mut db = Database::new();
    let ids = db.load_font_source(Source::Binary(data.clone()));
    if ids.is_empty() {
        return Err(format!("{name} is damaged or is not a font"));
    }
    let family = ids.iter().find(|&&id| db.with_face_data(id, readable) == Some(true)).and_then(|&id| db.face(id)).map(|f| family_of(f).to_string());
    let family = family.filter(|f| !f.is_empty()).ok_or_else(|| format!("{name} has no letters to write with"))?;
    if !draws(data) {
        return Err(format!("{name} cannot be drawn"));
    }
    Ok(family)
}

/// Adds the chosen files, grouped by family, and names the folder of the first. Nothing is
/// written unless every file is good.
pub fn add_files(root: &Path, files: &[PathBuf]) -> Result<String, String> {
    let mut families: Vec<(String, Vec<PathBuf>)> = Vec::new();
    for path in files {
        let family = inspect(path)?;
        match families.iter_mut().find(|f| f.0 == family) {
            Some(f) => f.1.push(path.clone()),
            None => families.push((family, vec![path.clone()])),
        }
    }
    let mut first = None;
    for (family, files) in families {
        let folder = store(root, &family, &files)?;
        first.get_or_insert(folder);
    }
    first.ok_or_else(|| "No font was chosen".into())
}

/// The font in use.
pub struct Face {
    pub folder: String,
    pub family: String,
    pub normal: Look,
    pub bold: Look,
    main: ID,
    ids: Vec<ID>,
    /// Installed faces of the same name, set aside so the copy is the one used.
    hidden: Vec<FaceInfo>,
    /// The same files, lent to Windows for its own edit boxes.
    lent: Vec<usize>,
}

/// Loads an added font from memory, so its files stay free to move or delete.
pub fn load(root: &Path, db: &mut Database, folder: &str) -> Option<Face> {
    if !plain(folder) {
        return None;
    }
    let family = family_in(root, folder)?;
    let (mut ids, mut lent) = (Vec::new(), Vec::new());
    for path in font_files(&root.join(folder)).into_iter().take(MAX_FILES) {
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
            continue;
        }
        let Ok(data) = std::fs::read(&path) else { continue };
        let data = Arc::new(data);
        let mut used = false;
        for id in db.load_font_source(Source::Binary(data.clone())) {
            if db.face(id).is_some_and(|f| family_of(f) == family) && db.with_face_data(id, readable) == Some(true) {
                ids.push(id);
                used = true;
            } else {
                db.remove_face(id);
            }
        }
        if used {
            lent.extend(dictagram::platform::lend_font(&data));
        }
    }
    let Some([(main, normal), (_, bold)]) = choose(db, &ids) else {
        lent.into_iter().for_each(dictagram::platform::return_font);
        return None;
    };
    let hidden: Vec<FaceInfo> = db.faces().filter(|f| family_of(f) == family && !matches!(f.source, Source::Binary(_))).cloned().collect();
    hidden.iter().for_each(|f| db.remove_face(f.id));
    Some(Face { folder: folder.into(), family, normal, bold, main, ids, hidden, lent })
}

pub fn unload(db: &mut Database, face: Face) {
    face.ids.into_iter().for_each(|id| db.remove_face(id));
    face.hidden.into_iter().for_each(|f| _ = db.push_face_info(f));
    face.lent.into_iter().for_each(dictagram::platform::return_font);
}

impl Face {
    /// Whether the font itself has every letter of `text`.
    pub fn writes(&self, db: &Database, text: &str) -> bool {
        db.with_face_data(self.main, |data, index| has_all(data, index, text)) == Some(true)
    }
}

/// Family and weight of the font in use, for Windows' edit boxes.
static TYPING: Mutex<Option<(String, u16)>> = Mutex::new(None);

pub fn typing_with(face: Option<&Face>) {
    *TYPING.lock().unwrap() = face.map(|f| (f.family.clone(), f.normal.weight));
}

/// What an edit box should use: the chosen font, else the carried one for right to left text.
pub fn for_typing(rtl: bool) -> (String, u16) {
    if let Some(own) = TYPING.lock().unwrap().clone() {
        return own;
    }
    static LENT: std::sync::Once = std::sync::Once::new();
    LENT.call_once(|| _ = dictagram::platform::lend_font(VAZIRMATN));
    (if rtl { ARABIC } else { "Segoe UI" }.into(), 400)
}

/// An installed family, as the list offers it.
pub struct Installed {
    pub name: String,
    pub sample: String,
    look: Look,
    files: Vec<PathBuf>,
}

pub struct Catalog {
    pub fonts: Vec<Installed>,
    db: Database,
}

/// Linux's symbol fonts: they map letters to pictures and do not say that they are symbols.
const PICTURES: [&str; 3] = ["D050000L", "OpenSymbol", "Standard Symbols PS"];

/// Reads what is installed now, so a font added while the app runs is there too.
pub fn catalog() -> Catalog {
    let mut db = Database::new();
    db.load_system_fonts();
    let mut families: BTreeMap<String, (String, Vec<ID>)> = BTreeMap::new();
    for f in db.faces() {
        let name = family_of(f);
        if !name.is_empty() && !name.starts_with('@') {
            families.entry(name.to_lowercase()).or_insert_with(|| (name.into(), Vec::new())).1.push(f.id);
        }
    }
    let fonts = families.into_values().filter_map(|(name, ids)| {
        let [(main, look), (heavy, _)] = choose(&db, &ids)?;
        if db.with_face_data(main, readable) != Some(true) || PICTURES.contains(&name.as_str()) {
            return None;
        }
        let sample = db.with_face_data(main, sample)?;
        let path = |id| match db.face(id).map(|f| &f.source) {
            Some(Source::File(p) | Source::SharedFile(p, _)) => Some(p.clone()),
            _ => None,
        };
        let mut files: Vec<PathBuf> = [path(main), path(heavy)].into_iter().flatten().collect();
        files.dedup();
        (!files.is_empty()).then(|| Installed { name, sample, look, files })
    });
    let fonts = fonts.collect();
    Catalog { fonts, db }
}

/// Copies an installed font in, and names its folder.
pub fn add_installed(root: &Path, font: &Installed) -> Result<String, String> {
    if font.files.iter().any(|p| std::fs::metadata(p).map_or(true, |m| m.len() > MAX_BYTES)) {
        return Err(format!("{} is too large or can no longer be read", font.name));
    }
    store(root, &font.name, &font.files)
}

/// What the Font page shows.
#[derive(Clone, Default)]
pub struct Sheet {
    /// (folder, family) of the fonts the user added.
    pub added: Vec<(String, String)>,
    /// The folder in use; empty for the built-in fonts.
    pub current: String,
    pub all: bool,
    pub query: String,
    /// The installed fonts, once they have been read.
    pub list: Option<Arc<Catalog>>,
}

static CATALOG: Mutex<(u32, Option<Arc<Catalog>>)> = Mutex::new((0, None));
static LOADING: AtomicBool = AtomicBool::new(false);
/// Set while some preview is still to be drawn.
pub static PENDING: AtomicBool = AtomicBool::new(false);

/// The list, if it is ready; otherwise it is read on another thread.
pub fn listed() -> Option<Arc<Catalog>> {
    let held = CATALOG.lock().unwrap();
    if held.1.is_none() && !LOADING.swap(true, SeqCst) {
        let wanted = held.0;
        std::thread::spawn(move || {
            let made = std::panic::catch_unwind(catalog).unwrap_or_else(|_| Catalog { fonts: Vec::new(), db: Database::new() });
            let mut held = CATALOG.lock().unwrap();
            if held.0 == wanted {
                held.1 = Some(Arc::new(made));
            }
            LOADING.store(false, SeqCst);
        });
    }
    held.1.clone()
}

/// Whether the list or a preview is still on its way.
pub fn busy() -> bool {
    LOADING.load(SeqCst) || PENDING.load(SeqCst)
}

/// The page was left: its memory goes back.
pub fn unlist() {
    let mut held = CATALOG.lock().unwrap();
    held.0 += 1;
    held.1 = None;
    PENDING.store(false, SeqCst);
}

/// Names of installed fonts, each written in itself. Lives only while the list is on screen.
pub struct Previews {
    system: FontSystem,
    cache: SwashCache,
    drawn: HashMap<(usize, u32, u32), Pixmap>,
    pub of: usize,
}

impl Previews {
    pub fn new(catalog: &Arc<Catalog>) -> Previews {
        let system = FontSystem::new_with_locale_and_db(dictagram::platform::locale(), catalog.db.clone());
        Previews { system, cache: SwashCache::new(), drawn: HashMap::new(), of: Arc::as_ptr(catalog) as usize }
    }

    /// Row `i` at this width and text size. `budget` limits how many are made in one frame.
    pub fn row(&mut self, catalog: &Catalog, i: usize, width: u32, size: f32, budget: &mut u32) -> Option<&Pixmap> {
        let key = (i, width, size.to_bits());
        if !self.drawn.contains_key(&key) {
            if *budget == 0 {
                PENDING.store(true, SeqCst);
                return None;
            }
            *budget -= 1;
            // rows far behind are drawn again if they come back
            if self.drawn.len() >= 120 {
                self.drawn.clear();
            }
            let font = catalog.fonts.get(i)?;
            let mut pix = Pixmap::new(width.max(1), (size * 2.0).ceil() as u32)?;
            let attrs = font.look.attrs(&font.name);
            // the name on the left, a sample at the right edge
            for (text, from, wide) in [(font.name.as_str(), 0.0, width as f32 * 0.72), (font.sample.as_str(), width as f32 * 0.76, width as f32 * 0.24)] {
                let mut buffer = Buffer::new(&mut self.system, Metrics::new(size, (size * 2.0).ceil()));
                buffer.set_size(Some(wide * 4.0), None);
                buffer.set_rich_text([(text, attrs.clone())], &attrs, Shaping::Advanced, None);
                buffer.shape_until_scroll(&mut self.system, false);
                let length = buffer.layout_runs().next().map_or(0.0, |r| r.line_w);
                let rtl = buffer.layout_runs().next().is_some_and(|r| r.rtl);
                // a buffer four times as wide never wraps; right to left text is moved back
                let shift = if rtl { length - wide * 4.0 } else { 0.0 };
                let x0 = if from > 0.0 { width as f32 - length.min(wide) } else { 0.0 };
                let (left, right) = (x0 as i32, (x0 + wide) as i32);
                let (w, h) = (pix.width() as i32, pix.height() as i32);
                let data = pix.data_mut();
                buffer.draw(&mut self.system, &mut self.cache, Color::rgb(255, 255, 255), |gx, gy, gw, gh, c| {
                    let a = c.a() as u32;
                    for py in gy..gy + gh as i32 {
                        for gx in gx..gx + gw as i32 {
                            let px = gx + (x0 + shift) as i32;
                            if a == 0 || px < left.max(0) || px >= right.min(w) || py < 0 || py >= h {
                                continue;
                            }
                            let at = ((py * w + px) * 4) as usize;
                            for (k, s) in [c.r(), c.g(), c.b(), 255].into_iter().enumerate() {
                                data[at + k] = ((s as u32 * a + data[at + k] as u32 * (255 - a)) / 255) as u8;
                            }
                        }
                    }
                });
            }
            self.drawn.insert(key, pix);
        }
        self.drawn.get(&key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    fn windows(name: &str) -> PathBuf {
        PathBuf::from(std::env::var_os("SYSTEMROOT").unwrap()).join("Fonts").join(name)
    }

    #[cfg(windows)]
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dictagram-fonts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The families that drew the letters.
    fn drawn_by(system: &mut FontSystem, attrs: Attrs, text: &str) -> Vec<String> {
        let mut buffer = Buffer::new(system, Metrics::new(16.0, 24.0));
        buffer.set_size(Some(600.0), None);
        buffer.set_rich_text([(text, attrs.clone())], &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(system, false);
        let ids: Vec<ID> = buffer.layout_runs().flat_map(|r| r.glyphs.iter().map(|g| g.font_id).collect::<Vec<_>>()).collect();
        let mut names: Vec<String> = ids.into_iter().filter_map(|id| system.db().face(id).map(|f| family_of(f).to_string())).collect();
        names.dedup();
        names
    }

    #[test]
    fn carried_fonts_write_persian_and_latin_on_any_pc() {
        let mut system = system();
        let ui = Attrs::new().family(Family::Name(BUILT_IN));
        assert_eq!(drawn_by(&mut system, ui.clone(), "سلامدنیا۱۲۳"), [ARABIC]);
        assert_eq!(drawn_by(&mut system, ui.clone().weight(Weight::MEDIUM), "سلام"), [ARABIC]);
        assert_eq!(drawn_by(&mut system, ui, "Azərbaycan"), [BUILT_IN]);
    }

    #[test]
    fn carried_marks_are_written_inside_plain_and_bold_text() {
        let mut system = with_marks(true);
        for weight in [Weight::NORMAL, Weight::MEDIUM, Weight::BOLD] {
            let ui = Attrs::new().family(Family::Name(BUILT_IN)).weight(weight);
            assert_eq!(drawn_by(&mut system, ui, "←→↵⌫"), [MARKS], "{weight:?}");
        }
    }

    #[cfg(windows)] // uses Windows' own font files
    #[test]
    fn a_font_with_one_weight_is_still_used_for_bold() {
        let root = scratch("one");
        let folder = add_files(&root, &[windows("impact.ttf")]).unwrap();
        let mut system = system();
        let face = load(&root, system.db_mut(), &folder).unwrap();
        for look in [face.normal, face.bold] {
            assert_eq!(drawn_by(&mut system, look.attrs(&face.family), "Hello"), ["Impact"]);
        }
        // Persian is not in it: the carried font writes that
        assert_eq!(drawn_by(&mut system, face.normal.attrs(&face.family), "سلام"), [ARABIC]);
        unload(system.db_mut(), face);
        assert_eq!(added(&root), [(folder.clone(), "Impact".to_string())]);
        forget(&root, &folder).unwrap();
        assert!(added(&root).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn a_second_weight_joins_the_first() {
        let root = scratch("two");
        let folder = add_files(&root, &[windows("arial.ttf")]).unwrap();
        assert_eq!(add_files(&root, &[windows("arialbd.ttf")]).unwrap(), folder);
        assert_eq!(font_files(&root.join(&folder)).len(), 2);
        let mut system = system();
        let face = load(&root, system.db_mut(), &folder).unwrap();
        assert_eq!((face.normal.weight, face.bold.weight), (400, 700));
        unload(system.db_mut(), face);
        // the installed Arial is back after the copy goes
        assert!(system.db().faces().any(|f| family_of(f) == "Arial"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn what_cannot_be_read_is_refused_and_leaves_nothing() {
        let root = scratch("bad");
        let junk = root.join("junk.ttf");
        std::fs::write(&junk, vec![7u8; 4096]).unwrap();
        assert!(add_files(&root, &[junk.clone()]).unwrap_err().contains("not a font"));
        assert!(add_files(&root, &[windows("wingding.ttf")]).unwrap_err().contains("no letters"));
        assert!(add_files(&root, &[windows("impact.ttf"), junk]).is_err());
        assert!(add_files(&root, &[root.join("a.woff2")]).unwrap_err().contains("web font"));
        assert!(added(&root).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn folder_names_are_safe() {
        assert_eq!(folder_for("A/B:C*?"), "A_B_C__");
        assert_eq!(folder_for(".. "), "font");
        assert_eq!(folder_for("CON"), "font CON");
        assert!(!plain("..") && !plain("a\\b") && !plain("") && plain("Segoe UI"));
    }

    #[test]
    fn the_list_offers_text_fonts_only() {
        let c = catalog();
        let names: Vec<&str> = c.fonts.iter().map(|f| f.name.as_str()).collect();
        assert!(!cfg!(windows) || names.contains(&"Arial") && names.contains(&"Segoe UI"), "{names:?}");
        let pictures = ["Wingdings", "Webdings", "Marlett", "Segoe MDL2 Assets", "Segoe Fluent Icons"];
        assert!(!names.iter().any(|n| pictures.contains(n) || PICTURES.contains(n)), "{names:?}");
    }
}

#[cfg(test)]
mod symbols {
    use super::{Database, FontRef, ICON_FONT, ICONS, MetadataProvider};

    /// The font database drops a font it cannot name, without a word: the symbols would be blank.
    #[test]
    fn the_carried_icon_font_is_found_by_its_family() {
        let mut db = Database::new();
        db.load_font_data(ICON_FONT.to_vec());
        assert!(db.faces().any(|f| f.families.iter().any(|(name, _)| name == ICONS)));
    }

    /// A symbol added on Windows must be in the other systems' icon font too.
    #[test]
    fn every_symbol_the_app_draws_is_carried() {
        let carried = FontRef::new(ICON_FONT).unwrap();
        let carried = carried.charmap();
        // a test program copied to another computer has no sources to read
        let Ok(sources) = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")) else { return };
        let mut missing = Vec::new();
        for file in sources.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|x| x == "rs")) {
            for written in std::fs::read_to_string(&file).unwrap().split("\\u{").skip(1) {
                let code = written.split('}').next().and_then(|hex| u32::from_str_radix(hex, 16).ok());
                if let Some(code) = code.filter(|c| (0xE000..=0xF8FF).contains(c))
                    && carried.map(code).is_none()
                {
                    missing.push(format!("{code:04X}"));
                }
            }
        }
        assert!(missing.is_empty(), "add these to tools/icons.py and run it: {missing:?}");
    }
}

