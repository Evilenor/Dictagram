//! The app mark: a send dart leaving a text cursor, on blue running into royal blue. The cursor lies close to the
//! disc and the dart floats above it: what you say is sent from where you type.
//! build.rs turns it into the .ico; the settings window and the popup's send button draw
//! it live.
use tiny_skia::*;

/// The disc's blues, top and bottom.
pub const BLUE: [u8; 3] = [0x41, 0x9C, 0xFF];
pub const DEEP: [u8; 3] = [0x20, 0x3F, 0xC4];

/// The dart's size against the disc (Telegram's proportion), and where its back starts.
const DART: f32 = 0.75;
const WINGS: f32 = 192.0;
/// The cursor on the 512 grid: the stem's middle, its top (the foot mirrors it), and the
/// widths of the stem and of the straight serifs.
const STEM: f32 = 154.0;
const TOP: f32 = 112.0;
const STEM_W: f32 = 30.0;
const SERIF_T: f32 = 28.0;
const SERIF_L: f32 = 90.0;
/// The share of the icon Telegram Desktop's disc takes at every size; ours matches, so the two
/// sit level on the taskbar and in the tray.
const FILL: f32 = 226.0 / 256.0;

/// Shadows as (x, y, blur, strength). The icon's dart casts a wide soft one and a close
/// one, so it floats well above the cursor, which barely leaves the disc.
type Cast = (f32, f32, f32, f32);
const HIGH: [Cast; 2] = [(-16.0, 21.0, 21.0, 0.30), (-4.0, 6.0, 4.0, 0.24)];
const LOW: Cast = (-7.0, 12.0, 11.0, 0.30);
const CARET: [Cast; 2] = [(-7.0, 11.0, 11.0, 0.22), (-2.0, 3.0, 2.0, 0.20)];

/// The mark as an app icon, `n` pixels square, drawn on a 512 grid. Under 40 px the fold
/// is left out; up to 24 px (the tray) the dart stands alone.
pub fn draw(n: u32) -> Pixmap {
    let mut pix = Pixmap::new(n, n).unwrap();
    let tiny = n <= 24;
    let radius = if tiny { 256.0 } else { 248.0 };
    let view = Transform::from_scale(n as f32 / 512.0, n as f32 / 512.0).pre_concat(scaled(FILL * 256.0 / radius));
    let back = PathBuilder::from_circle(256.0, 256.0, radius).expect("disc");
    pix.fill_path(&back, &blue(), FillRule::Winding, view, None);
    if tiny {
        // the tray's sizes keep the cursor too: without it the mark is a plain send arrow
        cursor(&mut pix, view, n);
        // at 16 px the dart steps one pixel right, so it does not run into the cursor
        let apart = if n <= 16 { 32.0 } else { 0.0 };
        plane(&mut pix, view, Transform::from_translate(apart, 0.0).pre_concat(leaving()), NOTCH, None, &[LOW]);
    } else {
        lit(&mut pix, view, 248.0);
        cursor(&mut pix, view, n);
        plane(&mut pix, view, leaving(), NOTCH, (n >= 40).then_some((1.0, 1.0)), &HIGH);
    }
    pix
}

/// The mark as the popup's send button, a circle of radius `r` about (`cx`, `cy`). The fold
/// is a sound wave: at rest it is the icon's, and a voice (`level`, 0 to 1) makes it swell.
pub fn button(dst: &mut Pixmap, cx: f32, cy: f32, r: f32, level: f32, t: f32) {
    let side = (r * 2.0).ceil() as u32 + 2;
    let Some(mut pix) = Pixmap::new(side, side) else { return };
    let (x, y) = ((cx - r - 1.0).floor(), (cy - r - 1.0).floor());
    let view = Transform::from_row(r / 256.0, 0.0, 0.0, r / 256.0, cx - r - x, cy - r - y);
    if under_dart(&mut pix, view, side).is_none() { return; }
    plane(&mut pix, view, leaving(), NOTCH, Some(swells(level, t)), &HIGH);
    dst.draw_pixmap(x as i32, y as i32, pix.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
}

/// The button's disc and cursor: what lies under the dart.
fn under_dart(pix: &mut Pixmap, view: Transform, side: u32) -> Option<()> {
    let disc = PathBuilder::from_circle(256.0, 256.0, 256.0)?;
    pix.fill_path(&disc, &blue(), FillRule::Winding, view, None);
    lit(pix, view, 256.0);
    cursor(pix, view, side.max(48));
    Some(())
}

/// How far the wave in the dart swells with this voice, crest and trough.
fn swells(level: f32, t: f32) -> (f32, f32) {
    let level = level.clamp(0.0, 1.0);
    let swell = |phase: f32| 1.0 + 0.6 * level * (0.5 + 0.5 * (t * 9.0 + phase).sin());
    (swell(0.0), swell(2.2))
}

/// [`button`] as a picture of its own, and where it goes, for a phone's popup: all of it but the wave is the same
/// from frame to frame, and its soft shadows cost far more than the wave, so that part is drawn once for each size
/// and copied. The size steps by whole pixels.
#[allow(dead_code)]
pub fn button_sprite(cx: f32, cy: f32, r: f32, level: f32, t: f32) -> Option<(Pixmap, i32, i32)> {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local!(static UNDER: RefCell<HashMap<[u32; 3], (Pixmap, Path)>> = Default::default());
    let r = r.round();
    let side = (r * 2.0).ceil() as u32 + 2;
    let (x, y) = ((cx - r - 1.0).floor(), (cy - r - 1.0).floor());
    let (ox, oy) = (cx - r - x, cy - r - y);
    let view = Transform::from_row(r / 256.0, 0.0, 0.0, r / 256.0, ox, oy);
    UNDER.with_borrow_mut(|kept| {
        if kept.len() > 16 {
            kept.clear();
        }
        let key = [r.to_bits(), ox.to_bits(), oy.to_bits()];
        if let std::collections::hash_map::Entry::Vacant(slot) = kept.entry(key) {
            let mut pix = Pixmap::new(side, side)?;
            under_dart(&mut pix, view, side)?;
            let dart = plane(&mut pix, view, leaving(), NOTCH, None, &HIGH)?;
            slot.insert((pix, dart));
        }
        let (base, dart) = kept.get(&key)?;
        let mut pix = base.clone();
        let (crest, trough) = swells(level, t);
        folded(&mut pix, view, leaving(), dart, crest, trough);
        Some((pix, x as i32, y as i32))
    })
}

const NOTCH: f32 = 162.2;

/// Where the dart sits when it leaves the cursor.
fn leaving() -> Transform {
    Transform::from_row(DART, 0.0, 0.0, DART, WINGS - DART * 122.0, 256.0 * (1.0 - DART))
}

/// Light on the disc: a lit upper rim and a shaded lower one, so it reads as a dome.
fn lit(pix: &mut Pixmap, view: Transform, r: f32) {
    let Some(rim) = PathBuilder::from_circle(256.0, 256.0, r - 5.0) else { return };
    let stop = |at, r, g, b, a| GradientStop::new(at, Color::from_rgba8(r, g, b, a));
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.shader = LinearGradient::new(
        Point::from_xy(160.0, 0.0),
        Point::from_xy(352.0, 512.0),
        vec![stop(0.0, 255, 255, 255, 140), stop(0.5, 255, 255, 255, 0), stop(1.0, 6, 14, 70, 150)],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap();
    pix.stroke_path(&rim, &paint, &Stroke { width: 10.0, ..Stroke::default() }, view, None);
}

/// The thickness under a face: the same outline stepped down and back.
fn slab(pix: &mut Pixmap, shape: &Path, view: Transform, steps: u32, ink: &Paint) {
    for i in (1..=steps).rev() {
        let by = Transform::from_translate(-0.7 * i as f32, 1.1 * i as f32);
        if let Some(under) = shape.clone().transform(by) {
            pix.fill_path(&under, ink, FillRule::Winding, view, None);
        }
    }
}

/// Scaling about the middle of the grid.
fn scaled(k: f32) -> Transform {
    Transform::from_row(k, 0.0, 0.0, k, 256.0 * (1.0 - k), 256.0 * (1.0 - k))
}

/// The text cursor the dart leaves from: an I-beam with straight serifs and barely
/// softened corners, paler toward its foot. Small sizes take a heavier one.
fn cursor(pix: &mut Pixmap, view: Transform, n: u32) {
    let (x, w, t, l) = if n < 40 { (STEM - 8.0, 42.0, 40.0, 104.0) } else { (STEM, STEM_W, SERIF_T, SERIF_L) };
    let (top, end, w, l) = (TOP, 512.0 - TOP, w / 2.0, l / 2.0);
    let (r, f) = (9.0, 14.0);
    // small sizes put the edges on whole pixels
    let snap = |v: f32, k: f32, o: f32| if n < 48 { ((v * k + o).round() - o) / k } else { v };
    let Some(beam) = rounded(&[
        (x - l, top, r), (x + l, top, r), (x + l, top + t, r), (x + w, top + t, f),
        (x + w, end - t, f), (x + l, end - t, r), (x + l, end, r), (x - l, end, r),
        (x - l, end - t, r), (x - w, end - t, f), (x - w, top + t, f), (x - l, top + t, r),
    ].map(|(a, b, r)| (snap(a, view.sx, view.tx), snap(b, view.sy, view.ty), r))) else {
        return;
    };
    for cast in CARET {
        shadow(pix, &beam, view, cast);
    }
    if n >= 48 {
        slab(pix, &beam, view, 8, &solid(0x8C, 0xB4, 0xF2));
    }
    let stop = |at, r, g, b| GradientStop::new(at, Color::from_rgba8(r, g, b, 255));
    let mut paint = Paint { anti_alias: true, ..Paint::default() };
    paint.shader = LinearGradient::new(
        Point::from_xy(x, top),
        Point::from_xy(x, end),
        vec![stop(0.0, 0xEC, 0xF4, 0xFF), stop(1.0, 0xC2, 0xDA, 0xFF)],
        SpreadMode::Pad,
        Transform::identity(),
    )
    .unwrap();
    pix.fill_path(&beam, &paint, FillRule::Winding, view, None);
}

/// A closed outline through `corners` (x, y, radius), each rounded by its own radius.
fn rounded(corners: &[(f32, f32, f32)]) -> Option<Path> {
    let n = corners.len();
    let mut p = PathBuilder::new();
    for (i, &(x, y, r)) in corners.iter().enumerate() {
        let toward = |(tx, ty, _): (f32, f32, f32)| {
            let k = r / (tx - x).hypot(ty - y).max(1.0);
            (x + (tx - x) * k, y + (ty - y) * k)
        };
        let (a, b) = (toward(corners[(i + n - 1) % n]), toward(corners[(i + 1) % n]));
        if i == 0 {
            p.move_to(a.0, a.1);
        } else {
            p.line_to(a.0, a.1);
        }
        p.quad_to(x, y, b.0, b.1);
    }
    p.close();
    p.finish()
}

/// The dart with its soft shadow and the wave folded into it, crest and trough scaled as
/// given.
fn plane(pix: &mut Pixmap, view: Transform, place: Transform, notch: f32, fold: Option<(f32, f32)>, casts: &[Cast]) -> Option<Path> {
    let dart = dart(notch).transform(place)?;
    for &cast in casts {
        shadow(pix, &dart, view, cast);
    }
    if notch == NOTCH {
        slab(pix, &dart, view, 14, &solid(0x9A, 0xC0, 0xF6));
    }
    pix.fill_path(&dart, &solid(255, 255, 255), FillRule::Winding, view, None);
    if let Some((crest, trough)) = fold {
        folded(pix, view, place, &dart, crest, trough);
    }
    Some(dart)
}

/// The sound wave folded into the dart.
fn folded(pix: &mut Pixmap, view: Transform, place: Transform, dart: &Path, crest: f32, trough: f32) {
    let Some(wave) = wave(crest, trough).transform(place) else { return };
    let Some(mut inside) = Mask::new(pix.width(), pix.height()) else { return };
    inside.fill_path(dart, FillRule::Winding, true, view);
    pix.fill_path(&wave, &solid(0xCF, 0xE2, 0xFF), FillRule::Winding, view, Some(&inside));
}

/// A soft shadow of `shape`, cast down and back, only on what is already painted.
fn shadow(pix: &mut Pixmap, shape: &Path, view: Transform, (dx, dy, soft, strength): Cast) {
    let (w, h) = (pix.width() as usize, pix.height() as usize);
    let Some(mut mask) = Mask::new(w as u32, h as u32) else { return };
    mask.fill_path(shape, FillRule::Winding, true, view.pre_translate(dx, dy));
    let r = (view.sx * soft).round() as usize;
    let mut a: Vec<f32> = mask.data().iter().map(|&v| v as f32 / 255.0).collect();
    for _ in 0..3 {
        blur(&mut a, w, h, r);
    }
    for (p, s) in pix.data_mut().chunks_exact_mut(4).zip(a) {
        let (k, under) = (s * strength, p[3] as f32 / 255.0);
        for (c, ink) in p[..3].iter_mut().zip([4.0, 66.0, 100.0]) {
            *c = (*c as f32 * (1.0 - k) + ink * under * k).round() as u8;
        }
    }
}

/// One box blur of radius `r`, across then down. Past an edge counts as empty.
fn blur(a: &mut [f32], w: usize, h: usize, r: usize) {
    if r == 0 {
        return;
    }
    let norm = 1.0 / (2 * r + 1) as f32;
    let mut line = vec![0.0f32; w.max(h)];
    let mut pass = |a: &mut [f32], start: usize, step: usize, len: usize| {
        for i in 0..len {
            line[i] = a[start + i * step];
        }
        let mut sum: f32 = line[..len.min(r)].iter().sum();
        for i in 0..len {
            if i + r < len {
                sum += line[i + r];
            }
            if i > r {
                sum -= line[i - r - 1];
            }
            a[start + i * step] = sum * norm;
        }
    };
    for y in 0..h {
        pass(a, y * w, 1, w);
    }
    for x in 0..w {
        pass(a, x, w, h);
    }
}

fn blue() -> Paint<'static> {
    let stop = |at, r, g, b| GradientStop::new(at, Color::from_rgba8(r, g, b, 255));
    let mut p = Paint { anti_alias: true, ..Paint::default() };
    p.shader = LinearGradient::new(
        Point::from_xy(256.0, 0.0),
        Point::from_xy(256.0, 512.0),
        vec![stop(0.0, BLUE[0], BLUE[1], BLUE[2]), stop(1.0, DEEP[0], DEEP[1], DEEP[2])],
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

/// The paper dart: round at every corner, with a shallow notch in its back.
fn dart(notch: f32) -> Path {
    let mut p = PathBuilder::new();
    p.move_to(129.74, 150.24);
    p.quad_to(118.0, 112.0, 154.63, 128.08);
    p.line_to(405.71, 238.31);
    p.quad_to(446.0, 256.0, 405.71, 273.69);
    p.line_to(154.63, 383.92);
    p.quad_to(118.0, 400.0, 129.74, 361.76);
    p.line_to(149.29, 298.06);
    p.quad_to(notch, 256.0, 149.29, 213.94);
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

/// An .ico file holding one PNG per size.
#[allow(dead_code)] // for the build scripts
pub fn ico(sizes: &[u32]) -> Vec<u8> {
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

#[cfg(test)]
mod tests {
    /// Writes the icon files in assets from the drawing: `cargo test export_icons -- --ignored`.
    #[test]
    #[ignore = "writes files"]
    fn export_icons() {
        std::fs::write("assets/Icon/Dictagram.ico", super::ico(&[16, 20, 24, 32, 40, 48, 64, 128, 256])).unwrap();
        for n in [256, 512] {
            super::draw(n).save_png(format!("assets/Icon/Dictagram-{n}.png")).unwrap();
        }
    }
}
