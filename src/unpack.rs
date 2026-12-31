//! Updating a portable copy: the new files are read out of the release's zip and swapped in.
//! `data\` and `models\` are never written to.
use std::path::{Path, PathBuf};

/// A new file waiting beside the old one, and the old one waiting to be removed.
const NEW: &str = ".dg-new";
const OLD: &str = ".dg-old";
/// The most one file may unpack to; the whole program is far smaller.
const MOST: usize = 128 << 20;

fn number(b: &[u8], at: usize, bytes: usize) -> Option<usize> {
    Some(b.get(at..at + bytes)?.iter().rev().fold(0, |n, &x| n << 8 | x as usize))
}

/// The path inside the folder, or nothing for an entry that must not be written.
fn inside(name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let name = name.strip_prefix("Dictagram/").unwrap_or(&name);
    let plain = name.split('/').all(|p| !p.is_empty() && p != "." && p != ".." && !p.contains(':'));
    let first = name.split('/').next().unwrap_or_default().to_ascii_lowercase();
    (plain && first != "data" && first != "models").then(|| name.to_string())
}

/// Every file in the zip by its place in the folder; nothing when the zip is damaged.
fn files(zip: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let end = (0..=zip.len().checked_sub(22)?).rev().take(70_000).find(|&i| zip[i..].starts_with(b"PK\x05\x06"))?;
    let (count, mut at) = (number(zip, end + 10, 2)?, number(zip, end + 16, 4)?);
    let mut out = Vec::new();
    for _ in 0..count {
        if !zip.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (method, packed, size) = (number(zip, at + 10, 2)?, number(zip, at + 20, 4)?, number(zip, at + 24, 4)?);
        let (name_len, extra, note, local) = (number(zip, at + 28, 2)?, number(zip, at + 30, 2)?, number(zip, at + 32, 2)?, number(zip, at + 42, 4)?);
        let name = String::from_utf8_lossy(zip.get(at + 46..at + 46 + name_len)?);
        at += 46 + name_len + extra + note;
        if name.ends_with(['/', '\\']) {
            continue;
        }
        let Some(name) = inside(&name) else { continue };
        if !zip.get(local..)?.starts_with(b"PK\x03\x04") || size > MOST {
            return None;
        }
        let from = local + 30 + number(zip, local + 26, 2)? + number(zip, local + 28, 2)?;
        let body = zip.get(from..from + packed)?;
        let body = match method {
            0 => body.to_vec(),
            8 => miniz_oxide::inflate::decompress_to_vec_with_limit(body, size).ok()?,
            _ => return None,
        };
        if body.len() != size {
            return None;
        }
        out.push((name, body));
    }
    Some(out)
}

fn marked(file: &Path, mark: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(mark);
    name.into()
}

/// Puts the zip's files into `home`. All of them change or none does.
pub fn apply(zip: &[u8], home: &Path) -> Result<(), String> {
    let files = files(zip).filter(|f| f.iter().any(|(n, _)| n == "Dictagram.exe")).ok_or("The download is damaged; download it again")?;
    let failed = |name: &str, e: std::io::Error| format!("Cannot write {name}. Close what is using it and try again. ({e})");
    // every new file is written beside the old one first, so a full drive changes nothing
    for (name, body) in &files {
        let to = home.join(name);
        let done = to.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(marked(&to, NEW), body));
        if let Err(e) = done {
            sweep(home);
            return Err(failed(name, e));
        }
    }
    let mut swapped: Vec<(PathBuf, bool)> = Vec::new();
    for (name, _) in &files {
        let to = home.join(name);
        let old = marked(&to, OLD);
        let _ = std::fs::remove_file(&old);
        let had = to.exists();
        // a running program can be renamed, not overwritten
        let done = if had { std::fs::rename(&to, &old) } else { Ok(()) }.and_then(|_| {
            std::fs::rename(marked(&to, NEW), &to).inspect_err(|_| {
                if had {
                    let _ = std::fs::rename(&old, &to);
                }
            })
        });
        if let Err(e) = done {
            for (to, had) in swapped.into_iter().rev() {
                let _ = std::fs::remove_file(&to);
                if had {
                    let _ = std::fs::rename(marked(&to, OLD), &to);
                }
            }
            sweep(home);
            return Err(failed(name, e));
        }
        swapped.push((to, had));
    }
    Ok(())
}

/// Removes what an update left behind; a file still in use goes at a later start.
pub fn sweep(home: &Path) {
    for file in std::fs::read_dir(home).into_iter().flatten().flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if name.ends_with(NEW) || name.ends_with(OLD) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zip as other tools write it: the first file stored, the rest deflated.
    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut list) = (Vec::new(), Vec::new());
        for (i, (name, body)) in files.iter().enumerate() {
            let (method, packed) = if i == 0 { (0u16, body.to_vec()) } else { (8, miniz_oxide::deflate::compress_to_vec(body, 6)) };
            let local = out.len() as u32;
            let sizes = [(packed.len() as u32).to_le_bytes(), (body.len() as u32).to_le_bytes()].concat();
            out.extend_from_slice(b"PK\x03\x04\x14\0\0\0");
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&[0; 8]); // time, date, checksum
            out.extend_from_slice(&sizes);
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&[0; 2]);
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&packed);
            list.extend_from_slice(b"PK\x01\x02\x14\0\x14\0\0\0");
            list.extend_from_slice(&method.to_le_bytes());
            list.extend_from_slice(&[0; 8]);
            list.extend_from_slice(&sizes);
            list.extend_from_slice(&(name.len() as u16).to_le_bytes());
            list.extend_from_slice(&[0; 12]); // extra, note, disk, attributes
            list.extend_from_slice(&local.to_le_bytes());
            list.extend_from_slice(name.as_bytes());
        }
        let at = out.len() as u32;
        out.extend_from_slice(&list);
        out.extend_from_slice(b"PK\x05\x06\0\0\0\0");
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(files.len() as u16).to_le_bytes());
        out.extend_from_slice(&(list.len() as u32).to_le_bytes());
        out.extend_from_slice(&at.to_le_bytes());
        out.extend_from_slice(&[0; 2]);
        out
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dictagram-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).unwrap();
        dir
    }

    #[test]
    fn new_files_are_swapped_in_and_your_own_are_left_alone() {
        let home = folder("unpack");
        std::fs::write(home.join("Dictagram.exe"), "old").unwrap();
        std::fs::write(home.join("data/settings.txt"), "mine").unwrap();
        let bytes = zip(&[("Dictagram/Dictagram.exe", b"new program".repeat(100).as_slice()), ("Dictagram\\NOTICE.txt", b"notice notice notice"), ("Dictagram/data/settings.txt", b"theirs"), ("Dictagram/../evil.txt", b"x"), ("Dictagram/Models/x.tzf", b"x")]);
        apply(&bytes, &home).unwrap();
        assert_eq!(std::fs::read(home.join("Dictagram.exe")).unwrap(), b"new program".repeat(100));
        assert_eq!(std::fs::read_to_string(home.join("NOTICE.txt")).unwrap(), "notice notice notice");
        assert_eq!(std::fs::read_to_string(home.join("data/settings.txt")).unwrap(), "mine");
        assert!(!home.join("models").exists() && !home.parent().unwrap().join("evil.txt").exists());
        assert!(home.join("Dictagram.exe.dg-old").exists());
        sweep(&home);
        assert!(!home.join("Dictagram.exe.dg-old").exists());
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_damaged_zip_changes_nothing() {
        let home = folder("damaged");
        std::fs::write(home.join("Dictagram.exe"), "old").unwrap();
        let good = zip(&[("Dictagram/Dictagram.exe", b"new"), ("Dictagram/LICENSE.txt", b"words words words")]);
        for bad in [&good[..good.len() - 30], &zip(&[("Dictagram/readme.txt", b"no program in it")])[..], b"not a zip"] {
            assert!(apply(bad, &home).is_err());
        }
        assert_eq!(std::fs::read_to_string(home.join("Dictagram.exe")).unwrap(), "old");
        assert!(!home.join("LICENSE.txt").exists());
        std::fs::remove_dir_all(home).unwrap();
    }

    /// The zip that tools\dist.ps1 made, unpacked over an older copy.
    #[test]
    #[ignore = "needs a built zip in DG_ZIP"]
    fn the_built_zip_unpacks() {
        let zip = std::fs::read(std::env::var_os("DG_ZIP").unwrap()).unwrap();
        let home = folder("built");
        apply(&zip, &home).unwrap();
        let built = std::env::var_os("DG_EXE").map(|p| std::fs::read(p).unwrap()).unwrap();
        assert_eq!(std::fs::read(home.join("Dictagram.exe")).unwrap(), built);
        assert!(home.join("portable.txt").is_file() && home.join("dictagram-cli.exe").is_file());
        std::fs::remove_dir_all(home).unwrap();
    }
}
