//! The reel-stop effects, painted as light (Caravan's `core/gacha_fx` drawing, the DLL's `draw_reel_fx`, `draw_rays`,
//! `draw_shine` and `draw_jackpot`): blooms and rings on each reel as it lands, bursts of flares, a shine across the
//! symbols, rays behind the machine for a Very rare or better, and the jackpot's glow and gold rain for a costume.
//! The numbers are `model`'s.

use super::layout::{self, Layout, Rect};
use super::look::Art;
use super::model::{self, Light, Tint};
use super::paint::Canvas;

/// The middle reel's gold.
const FX_GOLD: u32 = 0xffe08a;

/// What the effects of one pull read.
pub struct Fx<'a> {
    pub l: &'a Layout,
    pub art: &'a Art,
    pub level: i32,
    pub rgb: u32,
}

fn tint(rgb: u32) -> [f32; 3] {
    [(rgb >> 16 & 255) as f32 / 255.0, (rgb >> 8 & 255) as f32 / 255.0, (rgb & 255) as f32 / 255.0]
}

fn light_rgb(t: Tint, tier: u32) -> u32 {
    match t {
        Tint::White => 0xffffff,
        Tint::Gold => FX_GOLD,
        Tint::Tier => tier,
    }
}

/// gacha_fx_light: a light sprite centred on `c`, `size` wide, tinted `rgb`, at `a` (at most 1).
fn fx_light(canvas: &mut Canvas, fx: &Fx, sprite: usize, c: [f32; 2], size: f32, rgb: u32, a: f32) {
    let Some(image) = fx.art.get(layout::PNG_FX[sprite]) else { return };
    if a <= 0.003 || size < 1.0 {
        return;
    }
    let h = size * 0.5;
    canvas.light(image, Rect { x0: c[0] - h, y0: c[1] - h, x1: c[0] + h, y1: c[1] + h }, tint(rgb), a.min(1.0));
}

const ORB: usize = 0;
const FLARE: usize = 1;
const STREAK: usize = 2;
const RAYS: usize = 3;

fn put(canvas: &mut Canvas, fx: &Fx, sprite: usize, l: Light, tier: u32) {
    fx_light(canvas, fx, sprite, [l.x, l.y], l.size, light_rgb(l.tint, tier), l.alpha);
}

/// The rays behind the machine, turning slowly round the middle reel, kept off the three reel windows.
pub fn rays(canvas: &mut Canvas, fx: &Fx, land3: f32) {
    let a = model::rays_alpha(fx.level, land3);
    let Some(image) = fx.art.get(layout::PNG_FX[RAYS]) else { return };
    if a <= 0.003 {
        return;
    }
    let (l, r) = (fx.l, &fx.l.reel);
    let c = r[1].centre();
    // The sprite's half-width is one window width (its falloff is baked for that).
    let half = l.w;
    let t = -model::rays_turn(land3);
    let (cs, sn) = (t.cos(), t.sin());
    let corner = |x: f32, y: f32| [c[0] + (x * cs - y * sn) * half, c[1] + (x * sn + y * cs) * half];
    let (p1, p2, p4) = (corner(-1.0, -1.0), corner(1.0, -1.0), corner(-1.0, 1.0));
    let (ex, ey) = ([p2[0] - p1[0], p2[1] - p1[1]], [p4[0] - p1[0], p4[1] - p1[1]]);
    let y0 = r[0].y0.min(r[1].y0).min(r[2].y0);
    let y1 = r[0].y1.max(r[1].y1).max(r[2].y1);
    let boxes = [
        Rect { x0: 0.0, y0: 0.0, x1: l.w, y1: y0 },
        Rect { x0: 0.0, y0: y1, x1: l.w, y1: l.h },
        Rect { x0: 0.0, y0, x1: r[0].x0, y1 },
        Rect { x0: r[2].x1, y0, x1: l.w, y1 },
        Rect { x0: r[0].x1, y0, x1: r[1].x0, y1 },
        Rect { x0: r[1].x1, y0, x1: r[2].x0, y1 },
    ];
    for b in boxes.into_iter().filter(|b| b.x1 > b.x0 && b.y1 > b.y0) {
        canvas.clip(Some(b));
        canvas.light_quad(image, p1, ex, ey, tint(fx.rgb), a);
    }
    canvas.clip(None);
}

/// The diagonal shine across a stopped reel's symbols: a soft white band sweeping left to right.
pub fn shine(canvas: &mut Canvas, fx: &Fx, reel: usize, land: f32) {
    let Some((u, alpha)) = model::shine(fx.level, reel == 2, land) else { return };
    let r = fx.l.reel[reel];
    let (w, h) = (r.width(), r.height());
    let c = -0.3 * w + u * (w + h * 0.6 + 0.6 * w);
    // Its gaussian as a tent of the same area.
    let half = w * 0.09 * 2.5;
    canvas.clip(Some(r));
    canvas.light_fn(r, |x, y| {
        let centre = r.x0 + c - 0.6 * (y - r.y0);
        let d = (x - centre).abs();
        (d < half).then_some(([1.0; 3], alpha * (1.0 - d / half)))
    });
    canvas.clip(None);
}

/// A soft ring of light: `alpha` over a `width` px line on radius `rad`.
fn ring_light(canvas: &mut Canvas, c: [f32; 2], rad: f32, width: f32, rgb: u32, alpha: f32) {
    let o = rad + width;
    let colour = tint(rgb);
    canvas.light_fn(Rect { x0: c[0] - o, y0: c[1] - o, x1: c[0] + o, y1: c[1] + o }, |x, y| {
        let d = (((x - c[0]).powi(2) + (y - c[1]).powi(2)).sqrt() - rad).abs();
        let cover = (width * 0.5 - d + 0.5).clamp(0.0, 1.0);
        (cover > 0.0).then_some((colour, cover * alpha))
    });
}

/// One reel's landing: its bloom, the white core, the ring, the burst of flares and the twinkles that linger.
pub fn reel_fx(canvas: &mut Canvas, fx: &Fx, reel: usize, land: f32) {
    let l = fx.l;
    let rr = l.reel[reel];
    let last = reel == 2;
    let mid = rr.centre();
    let w = rr.width();
    let ba = model::bloom_alpha(fx.level, land);
    let rc = model::fx_reel_colour(fx.level, reel);
    fx_light(canvas, fx, ORB, mid, model::bloom_size(fx.level, last, land, w), rc, ba);
    fx_light(canvas, fx, ORB, mid, w * 0.45, 0xffffff, ba * 0.35);
    if let Some((rad, ra)) = model::ring(fx.level, last, land, w) {
        // A soft line: a faint wide stroke under a bright thin one.
        let sigma = 3.3 * l.scale;
        ring_light(canvas, mid, rad, sigma * 4.0, rc, ra * 0.35);
        ring_light(canvas, mid, rad, sigma * 1.6, rc, ra);
    }
    for k in 0..model::burst_count(fx.level, last) {
        if let Some(light) = model::burst(reel as i32, k, fx.level, land, mid[0], mid[1], l.scale) {
            put(canvas, fx, FLARE, light, rc);
        }
    }
    for k in 0..model::twinkle_count(fx.level) {
        let light = model::twinkle(reel as i32, k, land, rr.array(), l.scale);
        fx_light(canvas, fx, FLARE, [light.x, light.y], light.size, 0xffffeb, light.alpha);
    }
}

/// The jackpot (a costume): a warm glow and a streak over the middle reel, and the gold rain.
pub fn jackpot(canvas: &mut Canvas, fx: &Fx, land3: f32) {
    if fx.level < 4 || land3 < 0.0 {
        return;
    }
    let l = fx.l;
    let c = l.reel[1].centre();
    let pulse = model::pulse(fx.level, land3);
    fx_light(canvas, fx, ORB, c, l.w * 0.45, 0xffb347, pulse * 0.22);
    fx_light(canvas, fx, STREAK, c, l.w * 0.9, 0xffe6b3, pulse * 0.45);
    for k in 0..model::FX_RAIN {
        if let Some(light) = model::rain(k, land3, l.w, l.h, l.scale) {
            put(canvas, fx, FLARE, light, fx.rgb);
        }
    }
}
