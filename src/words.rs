//! "My words": words.txt read, changed and written back without losing what else is in it.
use std::path::Path;

const HEADER: &str = "# Dictagram: my words\r\n\
# One name or term per line: recognition leans toward it.\r\n\
# Or  heard = written  : whenever the left side comes out, the right side is written instead.\r\n\
# Lines starting with # are ignored. Changes apply to the next dictation.\r\n\r\n";

const LONGEST: usize = 120;

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Word(String),
    Fix { heard: String, written: String },
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Filter {
    #[default]
    All,
    Words,
    Fixes,
}

/// The entry being typed: `old` is the one it replaces.
#[derive(Clone, Debug, Default)]
pub struct Draft {
    pub old: Option<Entry>,
    pub fix: bool,
    /// Which box has the caret: 0 is the word or what was heard, 1 what to write.
    pub part: usize,
    pub text: [String; 2],
    pub problem: Option<String>,
}

impl Draft {
    pub fn of(entry: &Entry, part: usize) -> Draft {
        let (fix, text) = match entry {
            Entry::Word(w) => (false, [w.clone(), String::new()]),
            Entry::Fix { heard, written } => (true, [heard.clone(), written.clone()]),
        };
        Draft { old: Some(entry.clone()), fix, part: if fix { part.min(1) } else { 0 }, text, problem: None }
    }

    pub fn complete(&self) -> bool {
        !self.text[0].trim().is_empty() && (!self.fix || !self.text[1].trim().is_empty())
    }

    pub fn empty(&self) -> bool {
        self.text.iter().all(|t| t.trim().is_empty())
    }
}

/// The page as it stands.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub open: bool,
    /// Newest first.
    pub list: Vec<Entry>,
    pub filter: Filter,
    pub query: String,
    pub draft: Option<Draft>,
    /// The entry whose trash button was pressed once.
    pub armed: Option<Entry>,
    /// Why the file cannot be read; nothing is written while this stands.
    pub broken: Option<String>,
}

impl Entry {
    pub fn line(&self) -> String {
        match self {
            Entry::Word(w) => w.clone(),
            Entry::Fix { heard, written } => format!("{heard} = {written}"),
        }
    }

    pub fn is_fix(&self) -> bool {
        matches!(self, Entry::Fix { .. })
    }

    pub fn matches(&self, filter: Filter, query: &str) -> bool {
        let kind = match filter {
            Filter::All => true,
            Filter::Words => !self.is_fix(),
            Filter::Fixes => self.is_fix(),
        };
        kind && folded(&self.line()).contains(&folded(query))
    }

    /// Two entries with one key would fight over the same words.
    fn key(&self) -> (bool, String) {
        match self {
            Entry::Word(w) => (false, folded(w)),
            Entry::Fix { heard, .. } => (true, dictagram::asr::rule(heard, "x").map_or_else(|| folded(heard), |r| r.0.join(" "))),
        }
    }
}

/// No case, single spaces, one spelling of the letters Arabic and Persian keyboards differ on.
fn folded(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase().replace('ي', "ی").replace('ك', "ک")
}

pub fn rtl(t: &str) -> bool {
    t.chars().find(|c| c.is_alphabetic()).is_some_and(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFEFC))
}

/// What was typed, as an entry, or why it cannot be one.
pub fn make(fix: bool, text: &[String; 2]) -> Result<Entry, String> {
    let clean = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let (first, second) = (clean(&text[0]), clean(&text[1]));
    if first.chars().count() > LONGEST || second.chars().count() > LONGEST {
        return Err(format!("Keep it under {LONGEST} characters"));
    }
    if first.is_empty() {
        return Err(if fix { "Type what comes out" } else { "Type a name or term" }.into());
    }
    if first.starts_with('#') {
        return Err("A line starting with # is ignored".into());
    }
    if first.contains('=') {
        return Err(if fix { "\u{201c}Heard\u{201d} cannot hold =" } else { "Use + Fix for a heard = written pair" }.into());
    }
    if !fix {
        return Ok(Entry::Word(first));
    }
    if second.is_empty() {
        return Err("Type what should be written".into());
    }
    if dictagram::asr::rule(&first, &second).is_none() {
        return Err("\u{201c}Heard\u{201d} needs a letter or a number".into());
    }
    Ok(Entry::Fix { heard: first, written: second })
}

fn parse(line: &str) -> Option<Entry> {
    let s = line.trim();
    if s.is_empty() || s.starts_with('#') {
        return None;
    }
    match s.split_once('=') {
        Some((h, w)) => (!h.trim().is_empty() && !w.trim().is_empty()).then(|| Entry::Fix { heard: h.trim().into(), written: w.trim().into() }),
        None => Some(Entry::Word(s.into())),
    }
}

/// The file's lines; a missing file is an empty one, an unreadable one is an error.
fn lines(path: &Path) -> Result<Vec<String>, String> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("words.txt cannot be read: {e}")),
    };
    // Notepad's "Unicode" is UTF-16 with a mark in front
    let text = match bytes.as_slice() {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16(&rest.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect::<Vec<_>>()).ok(),
        _ => String::from_utf8(bytes).ok(),
    };
    let text = text.ok_or("words.txt is not UTF-8 text. Open the file and save it as UTF-8.")?;
    Ok(text.trim_start_matches('\u{feff}').lines().map(str::to_string).collect())
}

fn entries(lines: &[String]) -> Vec<Entry> {
    lines.iter().rev().filter_map(|l| parse(l)).collect()
}

/// Newest first.
pub fn read(path: &Path) -> Result<Vec<Entry>, String> {
    Ok(entries(&lines(path)?))
}

/// Adds `new`, puts it in the place of `old`, or takes `old` out. The file is read afresh, so
/// comments and anything typed into it by hand stay as they were.
pub fn change(path: &Path, old: Option<&Entry>, new: Option<Entry>) -> Result<Vec<Entry>, String> {
    let mut all = lines(path)?;
    let at = old.and_then(|o| all.iter().position(|l| parse(l).as_ref() == Some(o)));
    if let Some(n) = &new {
        let key = n.key();
        if all.iter().enumerate().any(|(i, l)| at != Some(i) && parse(l).is_some_and(|e| e.key() == key)) {
            return Err("Already in your list".into());
        }
    }
    let empty = all.is_empty();
    match (at, new) {
        (Some(i), Some(n)) => all[i] = n.line(),
        (Some(i), None) => drop(all.remove(i)),
        (None, Some(n)) => all.push(n.line()),
        (None, None) => {}
    }
    let mut out: String = all.iter().flat_map(|l| [l.as_str(), "\r\n"]).collect();
    if empty {
        out.insert_str(0, HEADER);
    }
    let failed = |e: std::io::Error| format!("Could not save words.txt: {e}");
    let next = path.with_extension("txt.tmp");
    std::fs::write(&next, out).map_err(failed)?;
    std::fs::rename(&next, path).map_err(failed)?;
    Ok(entries(&all))
}

pub fn examples() -> [Entry; 3] {
    let fix = |h: &str, w: &str| Entry::Fix { heard: h.into(), written: w.into() };
    [Entry::Word("Evilenor".into()), fix("git hub", "GitHub"), fix("پرزنتیشن", "presentation")]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(w: &str) -> Entry {
        Entry::Word(w.into())
    }

    fn fix(h: &str, w: &str) -> Entry {
        Entry::Fix { heard: h.into(), written: w.into() }
    }

    fn file(name: &str, text: &[u8]) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("dictagram-words-{}-{name}.txt", std::process::id()));
        std::fs::write(&p, text).unwrap();
        p
    }

    #[test]
    fn typed_text_becomes_an_entry_or_says_why_not() {
        let t = |a: &str, b: &str| [a.to_string(), b.to_string()];
        assert_eq!(make(false, &t("  The   Evilenor ", "")), Ok(word("The Evilenor")));
        assert_eq!(make(true, &t("گیت هاب", " GitHub ")), Ok(fix("گیت هاب", "GitHub")));
        for bad in [t("", ""), t("# x", "y"), t("a=b", "y"), t("x", ""), t("...", "y")] {
            assert!(make(true, &bad).is_err(), "{bad:?}");
        }
        assert!(make(false, &t("a = b", "")).is_err());
        assert!(make(false, &t(&"x".repeat(121), "")).is_err());
    }

    #[test]
    fn changes_keep_comments_and_refuse_a_second_of_the_same() {
        let p = file("keep", "\u{feff}# mine\r\n\r\nalpha\r\n = half\r\ngit hub = GitHub\r\n".as_bytes());
        assert_eq!(read(&p).unwrap(), [fix("git hub", "GitHub"), word("alpha")]);
        assert_eq!(change(&p, None, Some(word("beta"))).unwrap()[0], word("beta"));
        assert!(change(&p, None, Some(word("ALPHA"))).is_err());
        // the same words heard would be rewritten two ways
        assert!(change(&p, None, Some(fix("Git  Hub,", "other"))).is_err());
        change(&p, Some(&word("alpha")), Some(word("Alpha"))).unwrap();
        change(&p, Some(&fix("git hub", "GitHub")), None).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "# mine\r\n\r\nAlpha\r\n = half\r\nbeta\r\n");
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn a_file_in_another_encoding_is_never_written_over() {
        let ansi = file("ansi", &[b'a', 0xE9, b'\r', b'\n']);
        assert!(read(&ansi).is_err() && change(&ansi, None, Some(word("x"))).is_err());
        assert_eq!(std::fs::read(&ansi).unwrap(), [b'a', 0xE9, b'\r', b'\n']);
        let wide: Vec<u8> = [0xFF, 0xFE].into_iter().chain("سلام\r\n".encode_utf16().flat_map(u16::to_le_bytes)).collect();
        let utf16 = file("utf16", &wide);
        assert_eq!(read(&utf16).unwrap(), [word("سلام")]);
        std::fs::remove_file(ansi).unwrap();
        std::fs::remove_file(utf16).unwrap();
    }

    #[test]
    fn filters_and_search() {
        let list = examples();
        assert!(list[0].matches(Filter::Words, "EVI") && !list[0].matches(Filter::Fixes, ""));
        assert!(list[2].matches(Filter::Fixes, "present") && list[2].matches(Filter::All, "پرزنتيشن"));
        assert!(rtl("، سلام") && !rtl("GitHub سلام"));
    }
}
