//! Telegram's dictation glow (DictationGlow.java, GPL, its dark palette) on the CPU: a luminous rim,
//! a soft halo, slow blue · cyan · indigo light inside the field, and fine drifting sparks.

use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use tiny_skia::Pixmap;

use crate::canvas::{Area, disc};

const TAU: f32 = std::f32::consts::TAU;
static SINE: LazyLock<Vec<f32>> = LazyLock::new(|| (0..4096).map(|i| (i as f32 / 4096.0 * TAU).sin()).collect());

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far a point is from the edge of a rounded box (negative inside).
pub fn distance(a: Area, r: f32, x: f32, y: f32) -> f32 {
    let (hx, hy) = (a[2] / 2.0, a[3] / 2.0);
    let r = r.min(hx).min(hy);
    let (qx, qy) = ((x - a[0] - hx).abs() - hx + r, (y - a[1] - hy).abs() - hy + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// What a pixel needs that only changes with the field's size.
struct Cell { at: u32, d: f32, ang: f32, ux: f32, uy: f32, halo: f32, rim: f32, band: f32 }

static CACHE: Mutex<([i32; 6], Vec<Cell>)> = Mutex::new(([0; 6], Vec::new()));

fn cell(at: u32, fx: f32, fy: f32, d: f32, a: Area, s: f32) -> Cell {
    let [x, y, w, h] = a;
    let reach = 28.0 * s;
    let (hx, hy) = (w / 2.0, h / 2.0);
    let (out, within) = (d.max(0.0), d.min(0.0));
    Cell {
        at,
        d,
        ang: ((fy - y - hy) / hy.max(1.0)).atan2((fx - x - hx) / hx.max(1.0)),
        ux: (fx - x) / h.max(1.0),
        uy: (fy - y) / h.max(1.0),
        halo: (-out / (reach * 0.36)).exp() * (1.0 - smooth(reach * 0.7, reach, out)),
        rim: (within / (1.4 * s)).exp(),
        band: (within / (11.0 * s)).exp() + (-(h + within) / (11.0 * s)).exp(),
    }
}

fn cells(pw: u32, ph: u32, a: Area, r: f32, s: f32) -> Vec<Cell> {
    let [x, y, w, h] = a;
    let reach = 28.0 * s;
    let mut v = Vec::new();
    for py in ((y - reach).max(0.0) as u32)..((y + h + reach).ceil() as u32).min(ph) {
        for px in ((x - reach).max(0.0) as u32)..((x + w + reach).ceil() as u32).min(pw) {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let d = distance(a, r, fx, fy);
            if d > reach { continue; }
            v.push(cell((py * pw + px) * 4, fx, fy, d, a, s));
        }
    }
    v
}

/// Adds the light around and inside the field `a`. `level` is the voice, `sweeping` the accurate pass.
pub fn draw(pix: &mut Pixmap, a: Area, r: f32, s: f32, t: f32, level: f32, sweeping: bool) {
    let key = [a[0] as i32, a[1] as i32, a[2] as i32, a[3] as i32, pix.width() as i32, pix.height() as i32];
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.0 != key {
        *cache = (key, cells(pix.width(), pix.height(), a, r, s));
    }
    let frame = Frame::new(a, s, t, level, sweeping, pix.width());
    let data = pix.data_mut();
    for c in &cache.1 {
        let Some(add) = shine(c, &frame) else { continue };
        let d = &mut data[c.at as usize..c.at as usize + 4];
        for k in 0..4 {
            d[k] = (d[k] as f32 + add[k]).min(255.0) as u8;
        }
    }
}

/// What one frame shines with.
struct Frame { t: f32, level: f32, sweeping: bool, s: f32, thin: f32, sweep_at: f32, mid: f32, half: f32, width: u32 }

impl Frame {
    fn new(a: Area, s: f32, t: f32, level: f32, sweeping: bool, width: u32) -> Frame {
        let thin = 1.0 - 0.45 * (1.0 - smooth(52.0 * s, 70.0 * s, a[3]));
        let sweep_at = a[0] + (-0.35 + 1.7 * (t / 1.3).fract()) * a[2];
        Frame { t, level, sweeping, s, thin, sweep_at, mid: a[1] + a[3] / 2.0, half: 0.7 * s, width }
    }
}

/// The light at one cell, as what is added to its pixel (premultiplied), or None where there is none to speak of.
fn shine(c: &Cell, f: &Frame) -> Option<[f32; 4]> {
        let Frame { t, level, sweeping, s, thin, sweep_at, mid, half, width } = *f;
        let table = &*SINE;
        let sine = |v: f32| table[((v * (4096.0 / TAU)) as i32 & 4095) as usize];
        let (blue, cyan, indigo) = ([0.12, 0.40, 1.0], [0.22, 0.86, 1.0], [0.43, 0.33, 1.0]);
        let hot = 0.5 + 0.5 * sine(c.ang * 2.0 + t * 1.15) * sine(c.ang * 3.0 - t * 0.73 + 1.7);
        let hot = (smooth(0.15, 1.0, hot) * (0.75 + 0.6 * level) + 0.12 * level).clamp(0.0, 1.0);
        let one = 0.5 + 0.5 * sine(c.ang + t * 0.9);
        let two = 0.5 + 0.5 * sine(c.ang * 2.0 - t * 0.6 + c.ux * 1.3);
        let mut colour: [f32; 3] = std::array::from_fn(|k| {
            let col = blue[k] + (cyan[k] - blue[k]) * one;
            col + (indigo[k] - col) * two
        });
        let outside = smooth(-half, half, c.d);
        let (mut inner, mut light) = (0.0, colour);
        if outside < 1.0 {
            let rim = c.rim * (0.45 + 0.55 * hot);
            let n = sine(c.ux * 3.1 + t * 0.8 + sine(c.uy * 4.0 - t * 0.5) * 1.2)
                * sine(c.uy * 5.0 - t * 0.6 + sine(c.ux * 2.3 + t * 0.4) * 1.4);
            let cloud = (0.5 + 0.5 * n) * (0.5 + 0.5 * n) * 0.2 * (0.7 + 0.5 * level);
            inner = rim * 0.95 + (c.band * (0.25 + 0.75 * hot) * 0.42 + cloud) * thin;
            let white = rim.min(1.0) * 0.55;
            light = std::array::from_fn(|k| colour[k] + ([0.86, 0.95, 1.0][k] - colour[k]) * white);
        }
        let outer = (c.halo * (0.22 + 0.78 * hot) * (0.85 + 0.25 * level)).clamp(0.0, 1.0);
        let mut alpha = inner * (1.0 - outside) + outer * outside;
        if alpha <= 0.004 { return None; }
        for k in 0..3 {
            colour[k] = (light[k] * inner * (1.0 - outside) + colour[k] * outer * outside) / alpha;
        }
        if sweeping && c.d < 0.0 {
            let (px, py) = ((c.at / 4 % width) as f32, (c.at / 4 / width) as f32);
            let far = (px - sweep_at + (py - mid) * 0.9) / (34.0 * s);
            alpha += (-far * far).exp() * 0.16;
        }
        let alpha = alpha.min(1.0);
        Some([colour[0] * alpha * 255.0, colour[1] * alpha * 255.0, colour[2] * alpha * 255.0, alpha * 255.0])
}

/// Pixels that share one value: two by two away from the rim, where the light changes slowly.
struct Patch { cell: Cell, into: [u32; 4], n: u8 }

/// The light of the last time it was worked out, ready to be added to a picture.
struct Kept { key: [i32; 6], patches: Vec<Patch>, layer: Vec<u8>, area: [usize; 4], t: f32, level: f32, sweeping: bool }

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn patches(pw: u32, ph: u32, a: Area, r: f32, s: f32, key: [i32; 6]) -> Kept {
    let [x, y, w, h] = a;
    let reach = 28.0 * s;
    let (x0, x1) = ((x - reach).max(0.0) as u32, ((x + w + reach).ceil() as u32).min(pw));
    let (y0, y1) = ((y - reach).max(0.0) as u32, ((y + h + reach).ceil() as u32).min(ph));
    let (wide, tall) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
    let mut patches = Vec::new();
    for by in (y0..y1).step_by(2) {
        for bx in (x0..x1).step_by(2) {
            let mut four = [(0u32, 0u32, 0.0f32); 4];
            let mut n = 0;
            for (px, py) in [(bx, by), (bx + 1, by), (bx, by + 1), (bx + 1, by + 1)] {
                if px >= x1 || py >= y1 { continue; }
                let d = distance(a, r, px as f32 + 0.5, py as f32 + 0.5);
                if d > reach { continue; }
                four[n] = (px, py, d);
                n += 1;
            }
            let into = |px: u32, py: u32| ((py - y0) * wide + (px - x0)) * 4;
            if n == 4 && (four.iter().all(|p| p.2 > 3.0 * s) || four.iter().all(|p| p.2 < -3.0 * s)) {
                let (fx, fy) = (bx as f32 + 1.0, by as f32 + 1.0);
                let cell = cell((by * pw + bx) * 4, fx, fy, distance(a, r, fx, fy), a, s);
                patches.push(Patch { cell, into: four.map(|p| into(p.0, p.1)), n: 4 });
            } else {
                for &(px, py, d) in &four[..n] {
                    let cell = cell((py * pw + px) * 4, px as f32 + 0.5, py as f32 + 0.5, d, a, s);
                    patches.push(Patch { cell, into: [into(px, py); 4], n: 1 });
                }
            }
        }
    }
    let layer = vec![0; (wide * tall * 4) as usize];
    let area = [x0, y0, wide, tall].map(|v| v as usize);
    Kept { key, patches, layer, area, t: 0.0, level: 0.0, sweeping: false }
}

/// [`draw`] for a phone's popup, where working the light out afresh for every pixel of every frame is half the
/// frame: it is worked out two by two away from the rim and some 25 times a second, and added to the frames between.
#[allow(dead_code)]
pub fn draw_kept(pix: &mut Pixmap, a: Area, r: f32, s: f32, t: f32, level: f32, sweeping: bool) {
    let key = [a[0] as i32, a[1] as i32, a[2] as i32, a[3] as i32, pix.width() as i32, pix.height() as i32];
    let mut held = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let new = held.as_ref().is_none_or(|k| k.key != key);
    if new {
        *held = Some(patches(pix.width(), pix.height(), a, r, s, key));
    }
    let Some(kept) = held.as_mut() else { return };
    if new || sweeping || kept.sweeping || (t - kept.t).abs() >= 0.04 || (level - kept.level).abs() > 0.08 {
        (kept.t, kept.level, kept.sweeping) = (t, level, sweeping);
        let frame = Frame::new(a, s, t, level, sweeping, pix.width());
        for p in &kept.patches {
            let add = shine(&p.cell, &frame).map_or([0; 4], |v| v.map(|v| v as u8));
            for &at in &p.into[..p.n as usize] {
                kept.layer[at as usize..at as usize + 4].copy_from_slice(&add);
            }
        }
    }
    let [x, y, wide, _] = kept.area;
    if wide == 0 { return; }
    let stride = pix.width() as usize * 4;
    let data = pix.data_mut();
    for (row, light) in kept.layer.chunks_exact(wide * 4).enumerate() {
        let at = (y + row) * stride + x * 4;
        for (d, l) in data[at..at + wide * 4].iter_mut().zip(light) {
            *d = d.saturating_add(*l);
        }
    }
}

struct Spark { x: f32, up: f32, vx: f32, vy: f32, life: f32, age: f32, size: f32, phase: f32, tone: usize }

struct Sparks { list: Vec<Spark>, owed: f32, last: Option<Instant>, seed: u32 }

static SPARKS: Mutex<Sparks> = Mutex::new(Sparks { list: Vec::new(), owed: 0.0, last: None, seed: 0x9E37_79B9 });

impl Sparks {
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        self.seed as f32 / u32::MAX as f32
    }

    fn add(&mut self, x: f32, up: f32, speed: f32, angle: f32, lift: f32, life: f32, size: f32) {
        if self.list.len() >= 140 { self.list.remove(0); }
        let (phase, tone) = (self.random() * TAU, (self.random() * 2.99) as usize);
        self.list.push(Spark { x, up, vx: angle.cos() * speed, vy: angle.sin() * speed - lift, life, age: 0.0, size, phase, tone });
    }
}

/// A few sparks where a word has just started to form.
pub fn word(field: Area, at: Area, level: f32, s: f32) {
    let mut v = SPARKS.lock().unwrap_or_else(|e| e.into_inner());
    let n = 2 + (level * 2.5) as usize + usize::from(v.random() < 0.5);
    for _ in 0..n {
        let x = at[0] + v.random() * at[2].max(1.0) - field[0];
        let up = at[1] + (0.15 + v.random() * 0.85) * at[3] - field[1] - field[3];
        let speed = (3.0 + v.random() * 7.0) * s;
        let angle = -TAU / 4.0 + (v.random() - 0.5) * 2.2;
        let (life, size) = (0.45 + v.random() * 0.55, (0.55 + v.random() * 0.5) * s);
        v.add(x, up, speed, angle, 0.0, life, size);
    }
}

/// Moves and draws the sparks along the field's border.
pub fn sparks(pix: &mut Pixmap, field: Area, r: f32, level: f32, s: f32) {
    let mut v = SPARKS.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    let gap = v.last.map_or(1.0, |t| now.duration_since(t).as_secs_f32());
    if gap > 1.0 { v.list.clear(); }
    v.last = Some(now);
    let dt = gap.min(0.05);
    let jitter = 0.6 + 0.8 * v.random();
    v.owed += dt * (3.6 + 3.0 * level) * jitter;
    let [x, y, w, h] = field;
    while v.owed >= 1.0 {
        v.owed -= 1.0;
        let mut along = v.random() * 2.0 * (w + h);
        let inset = (1.0 + v.random() * 4.0) * s;
        let (px, py) = if along < w {
            (along, inset)
        } else if { along -= w; along < h } {
            (w - inset, along)
        } else if { along -= h; along < w } {
            (w - along, h - inset)
        } else {
            (inset, h - (along - w))
        };
        let px = px.clamp(10.0 * s, (w - 10.0 * s).max(10.0 * s));
        let py = py.clamp(2.0 * s, (h - 2.0 * s).max(2.0 * s));
        let (speed, angle) = ((1.5 + v.random() * 3.5) * s, v.random() * TAU);
        let (life, size) = (0.9 + v.random() * 1.1, (0.4 + v.random() * 0.45) * s);
        v.add(px, py - h, speed, angle, s, life, size);
    }
    for p in &mut v.list {
        p.age += dt;
        p.x += p.vx * dt;
        p.up += p.vy * dt;
        p.vx *= 1.0 - 0.8 * dt;
        p.vy *= 1.0 - 0.8 * dt;
    }
    v.list.retain(|p| p.age < p.life);
    for p in &v.list {
        let u = p.age / p.life;
        let a = (u / 0.12).min(1.0) * (1.0 - u * u) * (0.6 + 0.4 * (p.phase + p.age * 14.0).sin());
        let (px, py) = (x + p.x, y + h + p.up);
        if a <= 0.02 || distance(field, r, px, py) > -0.5 { continue; }
        let core = [[255, 255, 255], [191, 230, 255], [210, 196, 255]][p.tone];
        let halo = if p.tone == 2 { [154, 123, 255] } else { [111, 182, 255] };
        disc(pix, px, py, p.size * 2.4, [halo[0], halo[1], halo[2], (a * 56.0) as u8]);
        disc(pix, px, py, p.size.max(0.6), [core[0], core[1], core[2], (a * 255.0) as u8]);
    }
}
