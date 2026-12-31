//! Subtitles an AI agent has to read before they become files. `create` keeps the lines aside,
//! `page` hands them over with a code per page, and `finish` writes the files only when every
//! page's code comes back and every doubtful line was either fixed or kept on purpose.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::subs::Cue;

pub const PAGE: usize = 40;

pub struct Draft {
    pub id: String,
    /// The files are named after this.
    pub target: PathBuf,
    pub formats: String,
    pub cues: Vec<Cue>,
    /// Spellings to hold the text against: the person's words and what the agent expects.
    pub names: Vec<String>,
}

pub struct Written {
    pub files: Vec<PathBuf>,
    pub changed: usize,
}

fn file(dir: &Path, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("'{id}' is not a draft id"));
    }
    Ok(dir.join(format!("{id}.draft")))
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Line breaks and tabs would break the draft file.
fn flat(text: &str) -> String {
    text.replace(['\r', '\t'], " ").replace('\n', "\u{1f}")
}

pub fn create(dir: &Path, target: &Path, formats: &str, cues: Vec<Cue>, names: Vec<String>) -> Result<Draft, String> {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if cues.is_empty() {
        return Err("No speech was found in this file".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot keep the draft: {e}"))?;
    // drafts nobody finished
    for old in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let age = old.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
        if old.path().extension().is_some_and(|x| x == "draft") && age.is_some_and(|a| a > Duration::from_secs(7 * 86_400)) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let seed = format!("{now}-{}-{}-{}", std::process::id(), COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), target.display());
    let id = format!("{:016x}", fnv(&seed));
    let names: Vec<String> = names.iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
    let mut text = format!("{}\t{formats}\n{}\n", target.display(), names.iter().map(|n| flat(n)).collect::<Vec<_>>().join("\t"));
    for c in &cues {
        text.push_str(&format!("{}\t{}\t{}\n", c.start, c.end, flat(&c.lines.join("\n"))));
    }
    std::fs::write(file(dir, &id)?, text).map_err(|e| format!("cannot keep the draft: {e}"))?;
    Ok(Draft { id, target: target.to_path_buf(), formats: formats.into(), cues, names })
}

pub fn load(dir: &Path, id: &str) -> Result<Draft, String> {
    let text = std::fs::read_to_string(file(dir, id)?).map_err(|_| format!("there is no draft '{id}': it was finished already, or make the subtitles again"))?;
    let broken = || format!("the draft '{id}' is damaged, make the subtitles again");
    let mut rows = text.split('\n');
    let (target, formats) = rows.next().and_then(|r| r.split_once('\t')).ok_or_else(broken)?;
    let names = rows.next().ok_or_else(broken)?.split('\t').filter(|n| !n.is_empty()).map(String::from).collect();
    let mut cues = Vec::new();
    for row in rows.filter(|r| !r.is_empty()) {
        let mut parts = row.splitn(3, '\t');
        let mut time = || parts.next().and_then(|t| t.parse::<f32>().ok()).ok_or_else(broken);
        let (start, end) = (time()?, time()?);
        let lines = parts.next().ok_or_else(broken)?.split('\u{1f}').map(String::from).collect();
        cues.push(Cue { start, end, lines });
    }
    Ok(Draft { id: id.into(), target: target.into(), formats: formats.into(), cues, names })
}

fn plain(word: &str) -> Vec<char> {
    word.trim_matches(|c: char| !c.is_alphanumeric()).chars().filter(|c| *c != '\u{200c}').flat_map(char::to_lowercase).collect()
}

/// One letter changed, added or missing.
fn near(a: &[char], b: &[char]) -> bool {
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let same = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let skip = usize::from(long.len() == short.len());
    long[same + 1..] == short[same + skip..]
}

impl Draft {
    pub fn pages(&self) -> usize {
        self.cues.len().div_ceil(PAGE)
    }

    /// Lines worth a second look, by number from 1.
    pub fn doubts(&self) -> Vec<(usize, String)> {
        let lines: Vec<String> = self.cues.iter().map(|c| c.lines.join(" ")).collect();
        let mut seen: HashMap<Vec<char>, (usize, String)> = HashMap::new();
        for word in lines.iter().flat_map(|l| l.split_whitespace()) {
            let key = plain(word);
            seen.entry(key).or_insert_with(|| (0, word.trim_matches(|c: char| !c.is_alphanumeric()).to_string())).0 += 1;
        }
        let names: Vec<(Vec<char>, &str)> = self.names.iter().flat_map(|n| n.split_whitespace()).map(|n| (plain(n), n)).filter(|n| n.0.len() >= 3).collect();
        let often: Vec<(&Vec<char>, &str)> = seen.iter().filter(|(k, v)| v.0 >= 3 && k.len() >= 5).map(|(k, v)| (k, v.1.as_str())).collect();
        let mut out = Vec::new();
        for (i, (line, cue)) in lines.iter().zip(&self.cues).enumerate() {
            let words: Vec<Vec<char>> = line.split_whitespace().map(plain).collect();
            let mut why = Vec::new();
            for (raw, key) in line.split_whitespace().zip(&words) {
                let raw = raw.trim_matches(|c: char| !c.is_alphanumeric());
                if let Some((_, name)) = names.iter().find(|(n, _)| near(n, key)) {
                    why.push(format!("'{raw}' is close to '{name}'"));
                } else if key.len() >= 5 && seen.get(key).is_some_and(|v| v.0 == 1) {
                    let mut close: Vec<&str> = often.iter().filter(|(k, _)| near(k, key)).map(|k| k.1).collect();
                    close.sort_unstable();
                    if let Some(other) = close.first() {
                        why.push(format!("'{raw}' is written once, '{other}' several times"));
                    }
                }
            }
            if words.windows(3).any(|w| !w[0].is_empty() && w[0] == w[1] && w[1] == w[2]) {
                why.push("a word three times in a row".into());
            }
            let letters = line.chars().count();
            if letters > 12 && letters as f32 / (cue.end - cue.start).max(0.1) > 25.0 {
                why.push("too long to read in its time".into());
            }
            if !why.is_empty() {
                out.push((i + 1, why.join("; ")));
            }
        }
        out
    }

    fn code(&self, page: usize) -> String {
        let text: Vec<String> = self.cues.iter().skip((page - 1) * PAGE).take(PAGE).map(|c| c.lines.join("\n")).collect();
        format!("p{:06x}", fnv(&format!("{}/{page}/{}", self.id, text.join("\n"))) & 0xff_ffff)
    }

    /// The lines of one page, the doubts among them, and the page's code at the very end.
    pub fn page(&self, page: usize) -> Result<String, String> {
        let pages = self.pages();
        if page == 0 || page > pages {
            return Err(format!("the draft has pages 1 to {pages}"));
        }
        let (from, doubts) = ((page - 1) * PAGE, self.doubts());
        let mut out = format!("DRAFT {} (no subtitle file exists yet), page {page} of {pages}\n", self.id);
        for (i, c) in self.cues.iter().enumerate().skip(from).take(PAGE) {
            out.push_str(&format!("{}\t{:02}:{:04.1}\t{}\n", i + 1, (c.start / 60.0) as u32, c.start % 60.0, c.lines.join(" / ")));
        }
        let here: Vec<&(usize, String)> = doubts.iter().filter(|d| d.0 > from && d.0 <= from + PAGE).collect();
        if !here.is_empty() {
            out.push_str("Check these (each must be in `fixes` or `keep`):\n");
            for (line, why) in here {
                out.push_str(&format!("  line {line}: {why}\n"));
            }
        }
        out.push_str("Read every line for misheard words, names and numbers, not only the ones listed.\n");
        out.push_str(&format!("Code of page {page}: {}\n", self.code(page)));
        Ok(out)
    }

    /// Writes the files. `fixes` replace a line by its number (empty text drops it), `keep`
    /// names doubtful lines that are right as they are.
    pub fn finish(mut self, dir: &Path, codes: &[String], fixes: &[(usize, String)], keep: &[usize]) -> Result<Written, String> {
        let unread: Vec<String> = (1..=self.pages()).filter(|p| !codes.contains(&self.code(*p))).map(|p| p.to_string()).collect();
        if !unread.is_empty() {
            return Err(format!("not written: read page {} and send its code with the others", unread.join(", ")));
        }
        if let Some((bad, _)) = fixes.iter().find(|f| f.0 == 0 || f.0 > self.cues.len()) {
            return Err(format!("not written: there is no line {bad}, the draft has {}", self.cues.len()));
        }
        let open: Vec<String> = self.doubts().into_iter().filter(|d| !keep.contains(&d.0) && !fixes.iter().any(|f| f.0 == d.0)).map(|d| format!("line {}: {}", d.0, d.1)).collect();
        if !open.is_empty() {
            return Err(format!("not written: fix these lines or list them in `keep`:\n{}", open.join("\n")));
        }
        let mut changed = 0;
        for (line, text) in fixes {
            let new: Vec<String> = text.trim().split('\n').map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
            let cue = &mut self.cues[line - 1];
            changed += usize::from(cue.lines != new);
            cue.lines = new;
        }
        self.cues.retain(|c| !c.lines.is_empty());
        let files = crate::write_new(&self.target, &self.cues, &self.formats, None)?;
        let _ = std::fs::remove_file(file(dir, &self.id)?);
        Ok(Written { files, changed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_letter_apart() {
        let c = |s: &str| s.chars().collect::<Vec<_>>();
        assert!(near(&c("نسترن"), &c("نسترد")) && near(&c("Sara"), &c("Sarah")) && near(&c("abc"), &c("xbc")));
        assert!(!near(&c("same"), &c("same")) && !near(&c("abcd"), &c("abdc")));
    }

    #[test]
    fn no_file_until_every_page_is_read_and_every_doubt_answered() {
        let dir = std::env::temp_dir().join(format!("dictagram-draft-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cue = |i: usize, t: &str| Cue { start: i as f32 * 3.0, end: i as f32 * 3.0 + 2.0, lines: vec![t.into()] };
        let mut cues: Vec<Cue> = (0..PAGE + 1).map(|i| cue(i, "سلام")).collect();
        cues[1] = cue(1, "بعد از نسترد");
        let made = create(&dir, &dir.join("film.mp4"), "srt", cues, vec!["نسترن".into()]).unwrap();
        let codes: Vec<String> = (1..=2).map(|p| made.page(p).unwrap().trim_end().rsplit(' ').next().unwrap().to_string()).collect();
        let open = || load(&dir, &made.id).unwrap();
        assert_eq!(open().doubts().len(), 1);
        assert!(open().finish(&dir, &codes[..1], &[], &[2]).err().unwrap().contains("page 2"));
        assert!(open().finish(&dir, &codes, &[], &[]).err().unwrap().contains("line 2"));
        assert!(open().finish(&dir, &codes, &[(99, "x".into())], &[2]).is_err());
        assert!(!dir.join("film.srt").exists());
        let done = open().finish(&dir, &codes, &[(2, "بعد از نسترن".into()), (3, String::new())], &[]).unwrap();
        let text = std::fs::read_to_string(&done.files[0]).unwrap();
        assert!(text.contains("نسترن") && !text.contains("نسترد"));
        assert_eq!((done.changed, text.matches("-->").count()), (2, PAGE));
        assert!(load(&dir, &made.id).is_err() && load(&dir, "../x").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
