//! Shortcut and talk-key numbers and their names. The numbers are Windows virtual keys on every
//! system, so one settings file works everywhere.

const HOLD_ALT: u32 = 1;
const HOLD_CTRL: u32 = 2;
const HOLD_SHIFT: u32 = 4;
const HOLD_WIN: u32 = 8;
const KEY_F1: u16 = 0x70;
const KEY_F24: u16 = 0x87;

/// Keys pressed together, such as "Ctrl + Shift + Space".
pub fn chord_name(mods: u32, vk: u32) -> String {
    let mut s = String::new();
    for (bit, name) in [(HOLD_CTRL, "Ctrl"), (HOLD_ALT, "Alt"), (HOLD_SHIFT, "Shift"), (HOLD_WIN, "Win")] {
        if mods & bit != 0 {
            s.push_str(name);
            s.push_str(" + ");
        }
    }
    let named = [(0x08, "Backspace"), (0x09, "Tab"), (0x0D, "Enter"), (0x13, "Pause"), (0x1B, "Esc"), (0x20, "Space"), (0x21, "Page Up"), (0x22, "Page Down"), (0x23, "End"), (0x24, "Home"), (0x25, "Left"), (0x26, "Up"), (0x27, "Right"), (0x28, "Down"), (0x2D, "Insert"), (0x2E, "Delete"), (0x5D, "Menu"), (0x91, "Scroll Lock"), (0xC0, "`")];
    match vk as u16 {
        v @ KEY_F1..=KEY_F24 => s.push_str(&format!("F{}", v - KEY_F1 + 1)),
        v @ (0x30..=0x39 | 0x41..=0x5A) => s.push(v as u8 as char),
        v @ 0x60..=0x69 => s.push_str(&format!("Num {}", v - 0x60)),
        v => match named.iter().find(|n| n.0 == v) {
            Some(n) => s.push_str(n.1),
            None => s.push_str(&format!("key {v}")),
        },
    }
    s
}

/// The Left arrow. With no modifiers it stands for the built-in "paste last again", Right Ctrl + ←:
/// watched by the keyboard hook, so no program loses a shortcut to it (Left Ctrl + arrows still
/// jump over words, and Ctrl + . stays the editor's).
pub const AGAIN_ARROW: u32 = 0x25;

/// The Right arrow: with no modifiers it stands for Right Ctrl + →, translating the clipboard.
pub const CLIP_ARROW: u32 = 0x27;

/// What the "translate the clipboard" shortcut is called; empty when it is off.
pub fn clip_name(mods: u32, vk: u32) -> String {
    match (mods, vk) {
        (_, 0) => String::new(),
        (0, CLIP_ARROW) => "Right Ctrl + \u{2192}".into(),
        _ => chord_name(mods, vk),
    }
}

/// What the "paste last again" shortcut is called; empty when it is off.
pub fn again_name(mods: u32, vk: u32) -> String {
    match (mods, vk) {
        (_, 0) => String::new(),
        (0, AGAIN_ARROW) => "Right Ctrl + \u{2190}".into(),
        _ => chord_name(mods, vk),
    }
}

/// Tap or hold; hold only; each press starts or finishes; hold or tap twice.
pub const TALK_MODES: [&str; 4] = ["tap-hold", "hold", "tap", "double"];

/// Keys that can be the talk key, none of which types text.
pub(crate) const TALK_KEYS: [(u32, &str); 32] = [
    (0xA3, "Right Ctrl"), (0xA5, "Right Alt"), (0x14, "Caps Lock"), (0x05, "Mouse Back"), (0x06, "Mouse Forward"),
    (0x2D, "Insert"), (0x91, "Scroll Lock"), (0x5D, "Menu key"),
    (0x70, "F1"), (0x71, "F2"), (0x72, "F3"), (0x73, "F4"), (0x74, "F5"), (0x75, "F6"), (0x76, "F7"), (0x77, "F8"),
    (0x78, "F9"), (0x79, "F10"), (0x7A, "F11"), (0x7B, "F12"), (0x7C, "F13"), (0x7D, "F14"), (0x7E, "F15"), (0x7F, "F16"),
    (0x80, "F17"), (0x81, "F18"), (0x82, "F19"), (0x83, "F20"), (0x84, "F21"), (0x85, "F22"), (0x86, "F23"), (0x87, "F24"),
];

/// The key a saved shortcut stands for, as `vk | modifiers << 16`; 0 for none. An unknown one is Right Ctrl.
pub fn talk_vk(name: &str) -> u32 {
    let chord = |name: &str| {
        let (mods, vk) = name.strip_prefix("chord:")?.split_once(':')?;
        let (mods, vk): (u32, u32) = (mods.parse().ok()?, vk.parse().ok()?);
        (mods > 0 && mods < 16 && vk > 0 && vk < 256 && shortcut_fits(mods, vk)).then_some(vk | mods << 16)
    };
    match name {
        "rctrl" => 0xA3,
        "ralt" => 0xA5,
        "caps" => 0x14,
        "off" => 0,
        other => other.strip_prefix("vk:").and_then(|n| n.parse().ok()).filter(|v| TALK_KEYS.iter().any(|k| k.0 == *v)).or_else(|| chord(other)).unwrap_or(0xA3),
    }
}

/// How a shortcut is written in the settings file; None for one that would take typing away.
pub fn talk_name(code: u32) -> Option<String> {
    let (vk, mods) = (code & 0xFFFF, code >> 16);
    if mods != 0 {
        return shortcut_fits(mods, vk).then(|| format!("chord:{mods}:{vk}"));
    }
    TALK_KEYS.iter().any(|k| k.0 == vk).then(|| match vk {
        0xA3 => "rctrl".into(),
        0xA5 => "ralt".into(),
        0x14 => "caps".into(),
        v => format!("vk:{v}"),
    })
}

/// What the chosen shortcut is called; None when there is none.
pub fn talk_label(name: &str) -> Option<String> {
    let code = talk_vk(name);
    if code >> 16 != 0 {
        return Some(chord_name(code >> 16, code & 0xFFFF));
    }
    TALK_KEYS.iter().find(|k| k.0 == code).map(|k| k.1.to_string())
}

/// What to do to start talking, the way it is set up.
pub fn how_to(key: &str, mode: &str) -> String {
    match talk_label(key) {
        None => "Choose a shortcut to start dictating".into(),
        Some(key) => match mode {
            "tap-hold" => format!("Tap or hold {key} and speak"),
            "tap" => format!("Tap {key} and speak"),
            "double" => format!("Hold or double-tap {key} and speak"),
            _ => format!("Hold {key} and speak"),
        },
    }
}

/// Whether a key with these modifiers can be a global shortcut.
pub fn shortcut_fits(mods: u32, vk: u32) -> bool {
    mods & (1 | 2 | 8) != 0 || (0x70..=0x87).contains(&vk) // Shift alone types capitals
}
