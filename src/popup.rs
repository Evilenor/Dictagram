//! The floating menu (language list and tray): liquid glass, checkmarks, a light under the pointer.
use tiny_skia::Pixmap;

use crate::canvas::*;

pub struct Entry {
    /// 0 is a separator.
    pub id: u32,
    pub label: String,
    pub checked: bool,
    /// An archived language: listed apart, in grey.
    pub dim: bool,
    /// A model under its language.
    pub indent: bool,
    /// Which model, small and grey at the right.
    pub tag: String,
}

pub fn entry(id: u32, label: &str, checked: bool) -> Entry {
    Entry { id, label: label.into(), checked, dim: false, indent: false, tag: String::new() }
}

pub fn separator() -> Entry {
    entry(0, "", false)
}

/// A rule with a small name under it.
pub fn header(label: &str) -> Entry {
    entry(0, label, false)
}

const LOOK: Glass = Glass { tint: [17, 17, 20], body: 0.96, shadow: 0.5 };

/// The picture, its place on screen, and each row's area with the entry it belongs to.
pub struct Drawn {
    pub pix: Pixmap,
    pub at: (i32, i32),
    pub hits: Vec<(Area, usize)>,
}

/// Draws the menu no taller than `tallest`, in columns if it has to be. `place` says where a
/// picture of a given size goes on screen.
pub fn draw(p: &mut Painter, list: &[Entry], hover: usize, s: f32, tallest: f32, behind: Option<&Backdrop>, place: impl Fn(i32, i32) -> (i32, i32)) -> Drawn {
    let k = |x: f32| x * s;
    let white = [245, 246, 250, 255];
    let mut blocks: Vec<Block> = list.iter().map(|e| p.rich(&[(e.label.clone(), if e.dim || e.id == 0 { [150, 152, 162, 255] } else { white })], k(if e.id == 0 { 11.5 } else { 14.0 }), k(320.0), false, None)).collect();
    let mut tags: Vec<Block> = list.iter().map(|e| p.rich(&[(e.tag.clone(), [140, 143, 153, 255])], k(11.5), k(200.0), false, None)).collect();
    let column = list.iter().zip(&blocks).zip(&tags).fold(k(190.0), |w, ((e, b), t)| {
        let tag = if e.tag.is_empty() { 0.0 } else { t.width + k(22.0) };
        w.max(b.width + k(62.0) + tag + if e.indent { k(18.0) } else { 0.0 })
    });
    let row = |e: &Entry| if e.id != 0 { k(36.0) } else if e.label.is_empty() { k(11.0) } else { k(30.0) };
    let m = k(16.0); // room for the shadow
    let limit = (tallest - 2.0 * m - k(12.0)).max(k(110.0));
    let (mut col, mut y, mut deepest) = (0usize, 0f32, 0f32);
    let spots: Vec<Option<(usize, f32)>> = list.iter().map(|e| {
        let h = row(e);
        if y > 0.0 && y + h > limit {
            (col, y) = (col + 1, 0.0);
        }
        if e.id == 0 && y == 0.0 && col > 0 {
            return None; // no rule at the head of a column
        }
        let at = (col, y);
        y += h;
        deepest = deepest.max(y);
        Some(at)
    }).collect();
    let (width, height) = (column * (col + 1) as f32, deepest + k(12.0));
    let mut pix = Pixmap::new((width + 2.0 * m).ceil() as u32, (height + 2.0 * m).ceil() as u32).expect("menu size");
    let at = place(pix.width() as i32, pix.height() as i32);
    let seen = behind.map(|b| (b, at.0 as f32, at.1 as f32));
    glass(&mut pix, seen, [m, m, width, height], k(18.0), &LOOK, s);
    let mut hits = Vec::new();
    let bottom = pix.height() as f32;
    for (i, (e, block)) in list.iter().zip(blocks.iter_mut()).enumerate() {
        let Some((col, y)) = spots[i] else { continue };
        let (x, y, h) = (m + col as f32 * column, m + k(6.0) + y, row(e));
        if e.id == 0 {
            let rule = y + if e.label.is_empty() { h / 2.0 } else { k(6.0) };
            line(&mut pix, (x + k(14.0), rule), (x + column - k(14.0), rule), [255, 255, 255, 34], s);
            if !e.label.is_empty() {
                p.put(&mut pix, block, x + k(16.0), y + k(12.0), 0.0, bottom);
            }
            continue;
        }
        if i == hover {
            fill(&mut pix, [x + k(6.0), y + k(1.0), column - k(12.0), h - k(2.0)], k(11.0), [255, 255, 255, 36]);
        }
        if !e.tag.is_empty() {
            let t = &mut tags[i];
            let (tx, ty) = (x + column - k(18.0) - t.width, y + (h - t.height) / 2.0);
            p.put(&mut pix, t, tx, ty, 0.0, bottom);
        }
        let in_by = if e.indent { k(18.0) } else { 0.0 };
        if e.checked {
            let (cx, cy, blue) = (x + in_by + k(22.0), y + h / 2.0, [219, 212, 196, 255]);
            line(&mut pix, (cx - k(5.0), cy), (cx - k(1.5), cy + k(3.5)), blue, k(2.0));
            line(&mut pix, (cx - k(1.5), cy + k(3.5)), (cx + k(5.5), cy - k(3.5)), blue, k(2.0));
        }
        let ty = y + (h - block.height) / 2.0;
        p.put(&mut pix, block, x + in_by + k(38.0), ty, 0.0, bottom);
        hits.push(([x, y, column, h], i));
    }
    Drawn { pix, at, hits }
}
