//! The app mark: a white send dart with a sound-wave fold on blue. build.rs turns it
//! into the .ico; the settings window and the popup's send button draw it live.
use tiny_skia::*;

/// The mark as an app icon, `n` pixels square, drawn on a 512 grid. Under 40 px the wave
/// is left out, and up to 24 px the disc fills the square and the dart grows for the tray.
pub fn draw(n: u32) -> Pixmap {
    let mut pix = Pixmap::new(n, n).unwrap();
    let view = Transform::from_scale(n as f32 / 512.0, n as f32 / 512.0);
    let tiny = n <= 24;
    let back = PathBuilder::from_circle(256.0, 256.0, if tiny { 256.0 } else { 248.0 }).expect("disc");
    pix.fill_path(&back, &blue(), FillRule::Winding, view, None);
    let at = if tiny { view.pre_translate(256.0, 256.0).pre_scale(1.12, 1.12).pre_translate(-256.0, -256.0) } else { view };
    emblem(&mut pix, at, (n >= 40).then_some((1.0, 1.0)));
    pix
}

/// The mark as the popup's send button, a circle of radius `r` about (`cx`, `cy`). The fold
/// is a sound wave: at rest it is the icon's, and a voice (`level`, 0 to 1) makes it swell.
pub fn button(dst: &mut Pixmap, cx: f32, cy: f32, r: f32, level: f32, t: f32) {
    let side = (r * 2.0).ceil() as u32 + 2;
    let Some(mut pix) = Pixmap::new(side, side) else { return };
    let (x, y) = ((cx - r - 1.0).floor(), (cy - r - 1.0).floor());
    let view = Transform::from_row(r / 256.0, 0.0, 0.0, r / 256.0, cx - r - x, cy - r - y);
    let Some(disc) = PathBuilder::from_circle(256.0, 256.0, 256.0) else { return };
    pix.fill_path(&disc, &blue(), FillRule::Winding, view, None);
    let level = level.clamp(0.0, 1.0);
    let swell = |phase: f32| 1.0 + 0.6 * level * (0.5 + 0.5 * (t * 9.0 + phase).sin());
    emblem(&mut pix, view, Some((swell(0.0), swell(2.2))));
    dst.draw_pixmap(x as i32, y as i32, pix.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
}

/// The dart, and the wave folded into it with its crest and trough scaled as given.
fn emblem(pix: &mut Pixmap, at: Transform, fold: Option<(f32, f32)>) {
    let dart = dart();
    pix.fill_path(&dart, &solid(255, 255, 255), FillRule::Winding, at, None);
    let Some((crest, trough)) = fold else { return };
    let Some(mut inside) = Mask::new(pix.width(), pix.height()) else { return };
    inside.fill_path(&dart, FillRule::Winding, true, at);
    pix.fill_path(&wave(crest, trough), &solid(0xC4, 0xE4, 0xFA), FillRule::Winding, at, Some(&inside));
}

fn blue() -> Paint<'static> {
    let stop = |at, r, g, b| GradientStop::new(at, Color::from_rgba8(r, g, b, 255));
    let mut p = Paint { anti_alias: true, ..Paint::default() };
    p.shader = LinearGradient::new(
        Point::from_xy(256.0, 0.0),
        Point::from_xy(256.0, 512.0),
        vec![stop(0.0, 0x34, 0xB3, 0xF1), stop(1.0, 0x1B, 0x86, 0xD9)],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap();
    p
}

fn solid(r: u8, g: u8, b: u8) -> Paint<'static> {
    let mut p = Paint { anti_alias: true, ..Paint::default() };
    p.set_color_rgba8(r, g, b, 255);
    p
}

fn dart() -> Path {
    let mut p = PathBuilder::new();
    p.move_to(126.83, 136.45);
    p.quad_to(118.0, 112.0, 141.81, 122.45);
    p.line_to(405.71, 238.31);
    p.quad_to(446.0, 256.0, 405.71, 273.69);
    p.line_to(141.81, 389.55);
    p.quad_to(118.0, 400.0, 126.83, 375.55);
    p.line_to(158.45, 287.98);
    p.quad_to(170.0, 256.0, 158.45, 224.02);
    p.close();
    p.finish().unwrap()
}

fn wave(crest: f32, trough: f32) -> Path {
    let up = |d: f32| 256.0 - d * crest;
    let down = |d: f32| 256.0 + d * trough;
    let mut p = PathBuilder::new();
    p.move_to(150.0, 270.0);
    p.line_to(168.0, 256.0);
    p.cubic_to(190.0, up(18.0), 208.0, up(37.0), 242.0, up(37.0));
    p.cubic_to(286.0, up(37.0), 300.0, down(22.0), 348.0, down(22.0));
    p.cubic_to(390.0, down(22.0), 406.0, 256.0, 446.0, 256.0);
    p.line_to(446.0, 420.0);
    p.line_to(100.0, 420.0);
    p.line_to(100.0, 270.0);
    p.close();
    p.finish().unwrap()
}
