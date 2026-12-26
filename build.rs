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
    let quoted = |p: &Path| p.display().to_string().replace('\\', "\\\\");
    let rc = format!("1 ICON \"{}\"\n1 24 \"{}\"\n", quoted(&out.join("app.ico")), quoted(&out.join("app.manifest")));
    std::fs::write(out.join("app.rc"), rc).unwrap();
    embed_resource::compile(out.join("app.rc"), embed_resource::NONE).manifest_required().unwrap();
}

/// A white microphone on a blue disc.
fn draw(n: u32) -> Pixmap {
    let mut pix = Pixmap::new(n, n).unwrap();
    let ts = Transform::from_scale(n as f32 / 256.0, n as f32 / 256.0);
    let mut blue = Paint { anti_alias: true, ..Paint::default() };
    blue.shader = LinearGradient::new(
        Point::from_xy(70.0, 0.0),
        Point::from_xy(186.0, 256.0),
        vec![GradientStop::new(0.0, Color::from_rgba8(70, 190, 255, 255)), GradientStop::new(1.0, Color::from_rgba8(20, 115, 232, 255))],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap();
    pix.fill_path(&PathBuilder::from_circle(128.0, 128.0, 126.0).unwrap(), &blue, FillRule::Winding, ts, None);

    let mut white = Paint { anti_alias: true, ..Paint::default() };
    white.set_color_rgba8(255, 255, 255, 255);
    let pen = |width: f32| Stroke { width, line_cap: LineCap::Round, ..Stroke::default() };
    let mut body = PathBuilder::new();
    body.move_to(128.0, 76.0);
    body.line_to(128.0, 118.0);
    pix.stroke_path(&body.finish().unwrap(), &white, &pen(58.0), ts, None);
    let mut holder = PathBuilder::new();
    holder.move_to(75.0, 118.0);
    holder.cubic_to(75.0, 190.0, 181.0, 190.0, 181.0, 118.0);
    holder.move_to(128.0, 174.0);
    holder.line_to(128.0, 206.0);
    pix.stroke_path(&holder.finish().unwrap(), &white, &pen(17.0), ts, None);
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
