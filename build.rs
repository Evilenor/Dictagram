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

/// The mark: a D made of a text caret and two waves of voice.
fn draw(n: u32) -> Pixmap {
    let mut pix = Pixmap::new(n, n).unwrap();
    let ts = Transform::from_scale(n as f32 / 256.0, n as f32 / 256.0);
    let gradient = |from: (f32, f32), to: (f32, f32), a: [u8; 4], b: [u8; 4]| {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        let stop = |at, c: [u8; 4]| GradientStop::new(at, Color::from_rgba8(c[0], c[1], c[2], c[3]));
        paint.shader = LinearGradient::new(Point::from_xy(from.0, from.1), Point::from_xy(to.0, to.1), vec![stop(0.0, a), stop(1.0, b)], SpreadMode::Pad, Transform::identity()).unwrap();
        paint
    };
    let small = n <= 24;
    let neon = gradient((60.0, 40.0), (200.0, 220.0), [70, 222, 255, 255], [172, 105, 255, 255]);
    let white = gradient((0.0, 0.0), (0.0, 256.0), [255, 255, 255, 255], [222, 230, 255, 255]);
    let body = rounded(6.0, 6.0, 244.0, 244.0, 68.0);
    // tray sizes need a bright tile to be seen on a dark taskbar
    let back = if small { gradient((30.0, 10.0), (220.0, 250.0), [44, 170, 255, 255], [120, 80, 240, 255]) } else { gradient((20.0, 0.0), (230.0, 256.0), [32, 37, 64, 255], [8, 9, 15, 255]) };
    pix.fill_path(&body, &back, FillRule::Winding, ts, None);
    let round = |width| Stroke { width, line_cap: LineCap::Round, ..Stroke::default() };
    let wave = |top: f32, reach: f32| {
        let mut p = PathBuilder::new();
        p.move_to(112.0, top);
        p.cubic_to(reach, top, reach, 256.0 - top, 112.0, 256.0 - top);
        p.finish().unwrap()
    };
    let width = if small { 34.0 } else { 22.0 };
    pix.fill_path(&rounded(68.0 - width / 2.0, 49.0, width, 158.0, width / 2.0), &white, FillRule::Winding, ts, None);
    if small {
        pix.stroke_path(&wave(62.0, 236.0), &white, &round(width), ts, None);
        pix.fill_path(&rounded(106.0, 108.0, 40.0, 40.0, 20.0), &white, FillRule::Winding, ts, None);
        return pix;
    }
    pix.stroke_path(&body, &gradient((0.0, 0.0), (256.0, 256.0), [80, 215, 255, 170], [170, 105, 255, 170]), &round(4.0), ts, None);
    for y in [49.0, 185.0] {
        pix.fill_path(&rounded(44.0, y, 48.0, 22.0, 11.0), &white, FillRule::Winding, ts, None);
    }
    for (top, reach) in [(60.0, 228.0), (96.0, 162.0)] {
        let path = wave(top, reach);
        let mut glow = gradient((60.0, 40.0), (200.0, 220.0), [70, 222, 255, 9], [172, 105, 255, 9]);
        glow.anti_alias = true;
        for extra in [34.0, 27.0, 20.0, 13.0, 6.0] {
            pix.stroke_path(&path, &glow, &round(width + extra), ts, None);
        }
        pix.stroke_path(&path, &neon, &round(width), ts, None);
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
