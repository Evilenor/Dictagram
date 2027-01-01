//! What Linux and the other Unix systems share: the XDG folders, commands and keyboards.
use std::path::{Path, PathBuf};

pub fn home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| ".".into()))
}

/// An XDG folder: the variable when it holds a whole path, else its usual place.
fn xdg(var: &str, below_home: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(below_home))
}

/// Where settings, history and words are kept.
pub fn settings_home() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share")
}

/// Where large files such as models go.
pub fn local_home() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share")
}

/// Where other programs keep their settings.
pub fn programs_config_home() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config")
}

/// Whether `dir` holds a command of this name.
pub fn command_in(dir: &Path, name: &str) -> bool {
    dir.join(name).is_file()
}

/// Russian and Ukrainian ride along in the English model: guessed only with their keyboard.
pub fn has_keyboard(code: &str) -> bool {
    let layout = match code {
        "ru" => "ru",
        "uk" => "ua",
        _ => return true,
    };
    keyboard_layouts().iter().any(|l| l == layout)
}

/// The keyboard layouts set up here, from every usual place that names them.
pub fn keyboard_layouts() -> Vec<String> {
    let read = |file: PathBuf| std::fs::read_to_string(file).unwrap_or_default();
    let mut said = vec![std::env::var("XKB_DEFAULT_LAYOUT").unwrap_or_default()];
    // the system's own, and KDE's
    for (file, key) in [
        (PathBuf::from("/etc/default/keyboard"), "XKBLAYOUT="),
        (PathBuf::from("/etc/vconsole.conf"), "XKBLAYOUT="),
        (programs_config_home().join("kxkbrc"), "LayoutList="),
    ] {
        said.extend(read(file).lines().filter_map(|l| l.trim().strip_prefix(key)).map(|v| v.trim_matches('"').to_string()));
    }
    // GNOME answers with [('xkb', 'us'), ('xkb', 'ru+phonetic')]
    if let Ok(out) = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.input-sources", "sources"]).output() {
        let text = String::from_utf8_lossy(&out.stdout);
        said.extend(text.split("('xkb', '").skip(1).filter_map(|p| p.split('\'').next()).map(String::from));
    }
    said.iter().flat_map(|v| v.split(',')).map(|l| l.split('+').next().unwrap_or(l).trim().to_string()).filter(|l| !l.is_empty()).collect()
}
