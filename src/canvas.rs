//! A tiny software renderer: shapes by tiny-skia, text (Persian too) by cosmic-text, blitted by GDI.
use cosmic_text::{Align, Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache, Weight};
use tiny_skia::{FillRule, LineCap, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

pub type Rgba = [u8; 4];
/// x, y, width, height in pixels.
pub type Area = [f32; 4];

pub fn inside(a: Area, x: f32, y: f32) -> bool {
    x >= a[0] && y >= a[1] && x < a[0] + a[2] && y < a[1] + a[3]
}

fn paint(c: Rgba) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p
}

fn rounded(a: Area, r: f32) -> Option<Path> {
    let [x, y, w, h] = a;
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = r * 0.448; // control points of a quarter circle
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
    p.finish()
}

fn fill_path(pix: &mut Pixmap, path: Option<Path>, c: Rgba) {
    if let Some(p) = path {
        pix.fill_path(&p, &paint(c), FillRule::Winding, Transform::identity(), None);
    }
}

fn stroke_path(pix: &mut Pixmap, path: Option<Path>, c: Rgba, width: f32) {
    if let Some(p) = path {
        let stroke = Stroke { width, line_cap: LineCap::Round, ..Stroke::default() };
        pix.stroke_path(&p, &paint(c), &stroke, Transform::identity(), None);
    }
}

pub fn fill(pix: &mut Pixmap, a: Area, r: f32, c: Rgba) {
    fill_path(pix, rounded(a, r), c);
}

pub fn outline(pix: &mut Pixmap, a: Area, r: f32, c: Rgba, width: f32) {
    stroke_path(pix, rounded(a, r), c, width);
}

pub fn disc(pix: &mut Pixmap, x: f32, y: f32, r: f32, c: Rgba) {
    fill_path(pix, PathBuilder::from_circle(x, y, r), c);
}

pub fn ring(pix: &mut Pixmap, x: f32, y: f32, r: f32, c: Rgba, width: f32) {
    stroke_path(pix, PathBuilder::from_circle(x, y, r), c, width);
}

pub fn line(pix: &mut Pixmap, from: (f32, f32), to: (f32, f32), c: Rgba, width: f32) {
    let mut p = PathBuilder::new();
    p.move_to(from.0, from.1);
    p.line_to(to.0, to.1);
    stroke_path(pix, p.finish(), c, width);
}

pub fn polygon(pix: &mut Pixmap, points: &[(f32, f32)], c: Rgba) {
    let mut p = PathBuilder::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 { p.move_to(x, y) } else { p.line_to(x, y) }
    }
    p.close();
    fill_path(pix, p.finish(), c);
}

pub struct Painter {
    fonts: FontSystem,
    cache: SwashCache,
}

pub struct Block {
    buffer: Buffer,
    pub width: f32,
    pub height: f32,
}

impl Painter {
    pub fn new() -> Painter {
        Painter { fonts: FontSystem::new(), cache: SwashCache::new() }
    }

    /// Lays out runs of (text, colour), wrapped at `width`.
    pub fn rich(&mut self, spans: &[(String, Rgba)], size: f32, width: f32, bold: bool, align: Option<Align>) -> Block {
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, (size * 1.5).round()));
        buffer.set_size(Some(width), None);
        let base = Attrs::new().family(Family::Name("Segoe UI")).weight(if bold { Weight::SEMIBOLD } else { Weight::NORMAL });
        buffer.set_rich_text(spans.iter().map(|(t, c)| (t.as_str(), base.clone().color(Color::rgba(c[0], c[1], c[2], c[3])))), &base, Shaping::Advanced, align);
        buffer.shape_until_scroll(&mut self.fonts, false);
        let (mut w, mut h) = (0f32, 0f32);
        for run in buffer.layout_runs() {
            w = w.max(run.line_w);
            h = h.max(run.line_top + run.line_height);
        }
        Block { buffer, width: w, height: h }
    }

    /// Draws a block at (x, y), only between the rows `top` and `bottom`.
    pub fn put(&mut self, pix: &mut Pixmap, block: &mut Block, x: f32, y: f32, top: f32, bottom: f32) {
        let (w, h) = (pix.width() as i32, pix.height() as i32);
        let (top, bottom) = ((top as i32).max(0), (bottom as i32).min(h));
        let (x, y) = (x.round() as i32, y.round() as i32);
        let data = pix.data_mut();
        block.buffer.draw(&mut self.fonts, &mut self.cache, Color::rgb(255, 255, 255), |gx, gy, gw, gh, c| {
            let a = c.a() as u32;
            if a == 0 {
                return;
            }
            for py in (y + gy)..(y + gy + gh as i32) {
                for px in (x + gx)..(x + gx + gw as i32) {
                    if px < 0 || px >= w || py < top || py >= bottom {
                        continue;
                    }
                    let i = ((py * w + px) * 4) as usize;
                    for (k, s) in [c.r(), c.g(), c.b(), 255].into_iter().enumerate() {
                        data[i + k] = ((s as u32 * a + data[i + k] as u32 * (255 - a)) / 255) as u8;
                    }
                }
            }
        });
    }

    /// One block of text in one colour; returns its width and height.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, pix: &mut Pixmap, text: &str, x: f32, y: f32, width: f32, size: f32, c: Rgba, bold: bool, align: Option<Align>) -> (f32, f32) {
        let mut b = self.rich(&[(text.to_string(), c)], size, width, bold, align);
        let bottom = pix.height() as f32;
        self.put(pix, &mut b, x, y, 0.0, bottom);
        (b.width, b.height)
    }
}

fn bitmap_info(w: i32, h: i32) -> BITMAPINFO {
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = w;
    info.bmiHeader.biHeight = -h; // top row first
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info
}

fn bgra(pix: &Pixmap) -> Vec<u8> {
    let mut v = pix.data().to_vec();
    v.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    v
}

/// Shows the picture, with its transparency, as the whole of a layered window at (x, y).
pub fn present(hwnd: HWND, pix: &Pixmap, x: i32, y: i32) {
    let (w, h) = (pix.width() as i32, pix.height() as i32);
    let data = bgra(pix);
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        let dc = CreateCompatibleDC(screen);
        let info = bitmap_info(w, h);
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if !bitmap.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), bits.cast::<u8>(), data.len());
            let old = SelectObject(dc, bitmap as _);
            let (at, size, zero) = (POINT { x, y }, SIZE { cx: w, cy: h }, POINT { x: 0, y: 0 });
            let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
            UpdateLayeredWindow(hwnd, screen, &at, &size, dc, &zero, 0, &blend, ULW_ALPHA);
            SelectObject(dc, old);
            DeleteObject(bitmap as _);
        }
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
    }
}

/// Copies an opaque picture into a window being painted.
pub fn blit(dc: HDC, pix: &Pixmap) {
    let (w, h) = (pix.width(), pix.height());
    let data = bgra(pix);
    let info = bitmap_info(w as i32, h as i32);
    unsafe { SetDIBitsToDevice(dc, 0, 0, w, h, 0, 0, 0, h, data.as_ptr().cast(), &info, DIB_RGB_COLORS) };
}
