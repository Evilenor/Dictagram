//! Draws the app icon and embeds it, with the manifest, into the programs.
use std::path::{Path, PathBuf};

use tiny_skia::*;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("app.ico"), ico(&[16, 20, 24, 32, 40, 48, 64, 128, 256])).unwrap();
    std::fs::write(out.join("app.manifest"), MANIFEST).unwrap();
    draw(256).save_png(out.join("icon.png")).unwrap();
    let quoted = |p: &Path| p.display().to_string().replace('\\', "\\\\");
    let rc = format!("1 ICON \"{}\"\n1 24 \"{}\"\n", quoted(&out.join("app.ico")), quoted(&out.join("app.manifest")));
    std::fs::write(out.join("app.rc"), rc).unwrap();
    embed_resource::compile(out.join("app.rc"), embed_resource::NONE).manifest_required().unwrap();
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> tiny_skia::Path {
    let k = r * 0.448;
    let mut p = PathBuilder::new();
    p.move_to(x + r, y);
    p.line_to(x + w - r, y);
    p.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    p.line_to(x + w, y + h - r);
    p.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    p.line_to(x + r, y + h);
    p.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    p.line_to(x, y + r);
    p.cubic_to(x, y + k, x + k, y, x + r, y);
    p.close();
    p.finish().unwrap()
}

/// A white voice bubble on soft blue, flat like a macOS icon.
fn draw(n: u32) -> Pixmap {
    let mut pix = Pixmap::new(n, n).unwrap();
    let ts = Transform::from_scale(n as f32 / 256.0, n as f32 / 256.0);
    let solid = |c: [u8; 4]| {
        let mut p = Paint { anti_alias: true, ..Paint::default() };
        p.set_color_rgba8(c[0], c[1], c[2], c[3]);
        p
    };
    let mut back = solid([0, 0, 0, 255]);
    let stop = |at, r, g, b| GradientStop::new(at, Color::from_rgba8(r, g, b, 255));
    back.shader = LinearGradient::new(Point::from_xy(128.0, 6.0), Point::from_xy(128.0, 250.0), vec![stop(0.0, 166, 218, 249), stop(1.0, 88, 160, 230)], SpreadMode::Pad, Transform::identity()).unwrap();
    let body = rounded(6.0, 6.0, 244.0, 244.0, 68.0);
    pix.fill_path(&body, &back, FillRule::Winding, ts, None);
    pix.stroke_path(&body, &solid([255, 255, 255, 80]), &Stroke { width: 3.0, ..Stroke::default() }, ts, None);
    let mut tail = PathBuilder::new();
    tail.move_to(62.0, 146.0);
    tail.cubic_to(66.0, 178.0, 58.0, 196.0, 40.0, 210.0);
    tail.cubic_to(70.0, 214.0, 98.0, 204.0, 116.0, 186.0);
    tail.close();
    let tail = tail.finish().unwrap();
    for (dy, colour) in [(6.0, [20, 70, 130, 40]), (0.0, [255, 255, 255, 255])] {
        let at = ts.pre_translate(0.0, dy);
        pix.fill_path(&rounded(38.0, 46.0, 180.0, 148.0, 72.0), &solid(colour), FillRule::Winding, at, None);
        pix.fill_path(&tail, &solid(colour), FillRule::Winding, at, None);
    }
    let (width, bars): (f32, &[(f32, f32)]) = if n <= 24 {
        (24.0, &[(86.0, 46.0), (128.0, 92.0), (170.0, 46.0)])
    } else {
        (14.0, &[(80.0, 30.0), (104.0, 66.0), (128.0, 96.0), (152.0, 56.0), (176.0, 28.0)])
    };
    for &(x, h) in bars {
        pix.fill_path(&rounded(x - width / 2.0, 120.0 - h / 2.0, width, h, width / 2.0), &solid([38, 64, 86, 255]), FillRule::Winding, ts, None);
    }
    pix
}

/// An .ico file holding one PNG per size.
fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<(u32, Vec<u8>)> = sizes.iter().map(|&n| (n, draw(n).encode_png().unwrap())).collect();
    let mut file = vec![0, 0, 1, 0];
    file.extend((images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len();
    for (n, png) in &images {
        let side = if *n >= 256 { 0 } else { *n as u8 };
        file.extend([side, side, 0, 0, 1, 0, 32, 0]);
        file.extend((png.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += png.len();
    }
    for (_, png) in &images {
        file.extend_from_slice(png);
    }
    file
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
  </windowsSettings></application>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
</assembly>
"#;
