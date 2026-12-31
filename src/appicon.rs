//! The icon an installed program carries, read from the program itself.
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::rc::Rc;

use tiny_skia::Pixmap;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO, PrivateExtractIconsW};

use crate::sys::wide;

thread_local!(static SEEN: RefCell<HashMap<(String, u32), Option<Rc<Pixmap>>>> = RefCell::default());

/// The agent's icon at `side` pixels, if its program is on this PC.
pub fn of(id: &str, side: u32) -> Option<Rc<Pixmap>> {
    SEEN.with_borrow_mut(|seen| seen.entry((id.to_string(), side)).or_insert_with(|| program(id).and_then(|p| read(&p, side)).map(Rc::new)).clone())
}

fn program(id: &str) -> Option<PathBuf> {
    let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    let files = PathBuf::from(std::env::var_os("ProgramFiles")?);
    let at: &[(&PathBuf, &str)] = match id {
        "claude" => &[(&local, "AnthropicClaude/claude.exe")],
        "cursor" => &[(&local, "Programs/cursor/Cursor.exe"), (&files, "cursor/Cursor.exe")],
        "vscode" => &[(&local, "Programs/Microsoft VS Code/Code.exe"), (&files, "Microsoft VS Code/Code.exe")],
        "antigravity" => &[(&local, "Programs/antigravity/Antigravity.exe")],
        "windsurf" => &[(&local, "Programs/Windsurf/Windsurf.exe")],
        "opencode" => &[(&local, "Programs/@opencode-aidesktop/opencode-desktop.exe")],
        "zed" => &[(&local, "Programs/Zed/Zed.exe"), (&files, "Zed/Zed.exe")],
        "lmstudio" => &[(&local, "Programs/LM Studio/LM Studio.exe"), (&files, "LM Studio/LM Studio.exe")],
        _ => &[],
    };
    let found = at.iter().map(|(root, rest)| root.join(rest)).find(|p| p.is_file());
    found.or_else(|| (id == "claude").then(|| store("Claude_").map(|d| d.join("app").join("Claude.exe"))).flatten().filter(|p| p.is_file()))
}

/// Where a Store package whose name starts like this is installed.
fn store(start: &str) -> Option<PathBuf> {
    const PACKAGES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    unsafe {
        let mut key: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide(PACKAGES).as_ptr(), 0, KEY_READ, &mut key) != 0 {
            return None;
        }
        let mut found = None;
        for i in 0.. {
            let (mut name, mut len) = ([0u16; 256], 256u32);
            if RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut len, null(), null_mut(), null_mut(), null_mut()) != 0 {
                break;
            }
            if String::from_utf16_lossy(&name[..len as usize]).starts_with(start) {
                let (mut out, mut bytes) = ([0u16; 512], 1024u32);
                if RegGetValueW(key, name.as_ptr(), wide("PackageRootFolder").as_ptr(), RRF_RT_REG_SZ, null_mut(), out.as_mut_ptr().cast(), &mut bytes) == 0 {
                    let end = out.iter().position(|c| *c == 0).unwrap_or(out.len());
                    found = Some(PathBuf::from(String::from_utf16_lossy(&out[..end])));
                }
            }
        }
        RegCloseKey(key);
        found
    }
}

fn read(path: &Path, side: u32) -> Option<Pixmap> {
    let file = wide(&path.to_string_lossy());
    unsafe {
        let (mut icon, mut id): (HICON, u32) = (null_mut(), 0);
        let got = PrivateExtractIconsW(file.as_ptr(), 0, side as i32, side as i32, &mut icon, &mut id, 1, 0);
        if got == 0 || got == u32::MAX || icon.is_null() {
            return None;
        }
        let mut info: ICONINFO = std::mem::zeroed();
        let mut pix = None;
        if GetIconInfo(icon, &mut info) != 0 {
            let mut head: BITMAPINFO = std::mem::zeroed();
            head.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            (head.bmiHeader.biWidth, head.bmiHeader.biHeight) = (side as i32, -(side as i32));
            (head.bmiHeader.biPlanes, head.bmiHeader.biBitCount) = (1, 32);
            let mut px = vec![0u8; (side * side * 4) as usize];
            let dc = CreateCompatibleDC(null_mut());
            if GetDIBits(dc, info.hbmColor, 0, side, px.as_mut_ptr().cast(), &mut head, DIB_RGB_COLORS) != 0 {
                // an old icon without transparency comes with every alpha empty
                let flat = px.chunks_exact(4).all(|p| p[3] == 0);
                for p in px.chunks_exact_mut(4) {
                    let a = if flat { 255 } else { p[3] as u32 };
                    let (b, g, r) = (p[0] as u32, p[1] as u32, p[2] as u32);
                    p.copy_from_slice(&[(r * a / 255) as u8, (g * a / 255) as u8, (b * a / 255) as u8, a as u8]);
                }
                pix = Pixmap::new(side, side).map(|mut m| {
                    m.data_mut().copy_from_slice(&px);
                    m
                });
            }
            DeleteDC(dc);
            DeleteObject(info.hbmColor);
            DeleteObject(info.hbmMask);
        }
        DestroyIcon(icon);
        pix
    }
}
