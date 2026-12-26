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

/// A white voice wave on a blue-to-violet squircle; three thicker bars at tray sizes.
fn draw(n: u32) -> Pixmap {
    let mut pix = Pixmap::new(n, n).unwrap();
    let ts = Transform::from_scale(n as f32 / 256.0, n as f32 / 256.0);
    let gradient = |from: (f32, f32), to: (f32, f32), stops: [(f32, [u8; 4]); 2]| {
        let mut paint = Paint { anti_alias: true, ..Paint::default() };
        let stops = stops.map(|(at, c)| GradientStop::new(at, Color::from_rgba8(c[0], c[1], c[2], c[3]))).to_vec();
        paint.shader = LinearGradient::new(Point::from_xy(from.0, from.1), Point::from_xy(to.0, to.1), stops, SpreadMode::Pad, Transform::identity()).unwrap();
        paint
    };
    let body = gradient((30.0, 10.0), (220.0, 250.0), [(0.0, [52, 200, 255, 255]), (1.0, [110, 82, 236, 255])]);
    pix.fill_path(&rounded(6.0, 6.0, 244.0, 244.0, 66.0), &body, FillRule::Winding, ts, None);
    let gloss = gradient((128.0, 6.0), (128.0, 140.0), [(0.0, [255, 255, 255, 78]), (1.0, [255, 255, 255, 0])]);
    pix.fill_path(&rounded(6.0, 6.0, 244.0, 244.0, 66.0), &gloss, FillRule::Winding, ts, None);

    let mut white = Paint { anti_alias: true, ..Paint::default() };
    white.set_color_rgba8(255, 255, 255, 255);
    let (width, bars): (f32, &[(f32, f32)]) = if n <= 24 {
        (32.0, &[(70.0, 70.0), (128.0, 150.0), (186.0, 100.0)])
    } else {
        (21.0, &[(58.0, 38.0), (93.0, 92.0), (128.0, 150.0), (163.0, 108.0), (198.0, 56.0)])
    };
    for &(x, h) in bars {
        pix.fill_path(&rounded(x - width / 2.0, 128.0 - h / 2.0, width, h, width / 2.0), &white, FillRule::Winding, ts, None);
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
