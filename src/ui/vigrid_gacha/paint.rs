//! A small CPU painter for the Gacha's windows: what Caravan's `vg_paint` / `vg_drawlist` do that rustnarok's sprite
//! pipeline can't (it has straight-alpha quads only: no tint, rotation, gradient, rounded box or additive light).
//! The window is painted here into one image, uploaded as one texture and drawn as one sprite.
//!
//! Pixels are premultiplied RGBA in 0..1, in the images' own (sRGB) space, as `vg_paint` blends.
//!
//! A paint is first written down as a `List` of operations, each with the clip and offset it is painted under and the
//! pixels it can touch. Every operation works pixel by pixel: a pixel's colour comes from that pixel's own colour
//! before it and the operation's numbers, never from its neighbours. So a `Layer` keeps its last canvas and list, and
//! paints only where the new list differs from the old one (the pixels either version of a changed operation
//! touches), every operation again in order but only there, from the same start (the base art, or clear). The pixels
//! come out exactly as from a whole paint, and a frame whose list didn't change isn't painted at all.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use image::RgbaImage;

use super::layout::Rect;

pub type Rgba = [u8; 4];

/// A colour from 0xRRGGBB and an alpha.
pub fn rgb(rgb: u32, a: u8) -> Rgba {
    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, a]
}

fn premul([r, g, b, a]: Rgba) -> [f32; 4] {
    let a = f32::from(a) / 255.0;
    [f32::from(r) / 255.0 * a, f32::from(g) / 255.0 * a, f32::from(b) / 255.0 * a, a]
}

/// An image decoded once into premultiplied pixels, for painting.
pub struct Image {
    pub w: usize,
    pub h: usize,
    px: Vec<[f32; 4]>,
    /// The alphas alone, for light (which reads only them): a quarter of the memory to go through.
    alpha: Vec<f32>,
}

impl Image {
    pub fn new(image: &RgbaImage) -> Self {
        let px: Vec<[f32; 4]> = image.pixels().map(|pixel| premul(pixel.0)).collect();
        let alpha = px.iter().map(|p| p[3]).collect();
        Self { w: image.width() as usize, h: image.height() as usize, px, alpha }
    }

    fn at(&self, x: usize, y: usize) -> [f32; 4] {
        self.px[y * self.w + x]
    }

    /// Bilinear, clamped to the edge; (u, v) in source px, pixel centres at .5.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (u, v) = (u - 0.5, v - 0.5);
        let (x0, y0) = (floor(u), floor(v));
        let (fx, fy) = (u - x0, v - y0);
        let clamp = |value: f32, size: usize| (value.max(0.0) as usize).min(size - 1);
        let (xa, xb) = (clamp(x0, self.w), clamp(x0 + 1.0, self.w));
        let (ya, yb) = (clamp(y0, self.h), clamp(y0 + 1.0, self.h));
        let (p, q, r, s) = (self.at(xa, ya), self.at(xb, ya), self.at(xa, yb), self.at(xb, yb));
        std::array::from_fn(|c| (p[c] * (1.0 - fx) + q[c] * fx) * (1.0 - fy) + (r[c] * (1.0 - fx) + s[c] * fx) * fy)
    }

    /// `sample`'s alpha alone, worked out the same way (what light reads).
    fn sample_alpha(&self, u: f32, v: f32) -> f32 {
        let (u, v) = (u - 0.5, v - 0.5);
        let (x0, y0) = (floor(u), floor(v));
        let (fx, fy) = (u - x0, v - y0);
        let clamp = |value: f32, size: usize| (value.max(0.0) as usize).min(size - 1);
        let (xa, xb) = (clamp(x0, self.w), clamp(x0 + 1.0, self.w));
        let (ya, yb) = (clamp(y0, self.h), clamp(y0 + 1.0, self.h));
        let at = |x: usize, y: usize| self.alpha[y * self.w + x];
        let (p, q, r, s) = (at(xa, ya), at(xb, ya), at(xa, yb), at(xb, yb));
        (p * (1.0 - fx) + q * fx) * (1.0 - fy) + (r * (1.0 - fx) + s * fx) * fy
    }
}

/// A shared decoded image: the same one when it is the same allocation (a `List` keeps the ones it names alive).
#[derive(Clone)]
pub struct Src(pub Arc<Image>);

impl std::fmt::Debug for Src {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Src({}x{})", self.w, self.h)
    }
}

impl PartialEq for Src {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::ops::Deref for Src {
    type Target = Image;
    fn deref(&self) -> &Image {
        &self.0
    }
}

impl Src {
    pub fn new(image: Image) -> Self {
        Self(Arc::new(image))
    }
}

/// `v.floor()`, without the library call it is on a plain x86-64 build (no SSE4.1): the same value, its sign too.
#[inline]
fn floor(v: f32) -> f32 {
    if v.abs() < 8_388_608.0 && v != 0.0 {
        let t = v as i32 as f32;
        if t > v { t - 1.0 } else { t }
    } else {
        v.floor()
    }
}

/// How much of the pixel span [p, p + 1) lies in [a, b).
fn overlap(p: f32, a: f32, b: f32) -> f32 {
    ((p + 1.0).min(b) - p.max(a)).clamp(0.0, 1.0)
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// The pixels kept: a band's (`band`) from `org`, `stride` a row, or the whole canvas's.
    px: Vec<[f32; 4]>,
    org: [usize; 2],
    stride: usize,
    clip: Rect,
    /// The pixels the clip covers whole (x0, y0, x1, y1): there its coverage is exactly 1.
    inner: [usize; 4],
    /// Where (0, 0) of what is painted lands: every position given is moved by it.
    off: [f32; 2],
    /// The only pixels painted (x0, y0, x1, y1): a `Layer`'s changed part.
    limit: [usize; 4],
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        let mut canvas =
            Self { w, h, px: vec![[0.0; 4]; w * h], org: [0; 2], stride: w, clip: Self::full(w, h), inner: [0; 4], off: [0.0; 2], limit: [0, 0, w, h] };
        canvas.set_clip(Self::full(w, h));
        canvas
    }

    /// Becomes the pixels `rect` (x0, y0, x1, y1) of a `w` x `h` canvas, and paints only those.
    fn band(&mut self, w: usize, h: usize, rect: [usize; 4]) {
        let [x0, y0, x1, y1] = rect;
        (self.w, self.h, self.org, self.stride) = (w, h, [x0, y0], x1 - x0);
        self.px.resize((x1 - x0) * (y1 - y0), [0.0; 4]);
        self.limit = rect;
    }

    /// Where pixel (x, y) is kept.
    fn idx(&self, x: usize, y: usize) -> usize {
        (y - self.org[1]) * self.stride + x - self.org[0]
    }

    fn set_clip(&mut self, clip: Rect) {
        self.clip = clip;
        let whole = |a: f32, b: f32| (a.ceil().max(0.0) as usize, b.floor().max(0.0) as usize);
        let ((x0, x1), (y0, y1)) = (whole(clip.x0, clip.x1), whole(clip.y0, clip.y1));
        self.inner = [x0, y0, x1, y1];
    }

    /// Paints what follows `off` px further right and down (the clip set after it too).
    pub fn offset(&mut self, off: [f32; 2]) {
        self.off = off;
    }

    fn mv(&self, r: Rect) -> Rect {
        r.moved(self.off)
    }

    fn full(w: usize, h: usize) -> Rect {
        Rect { x0: 0.0, y0: 0.0, x1: w as f32, y1: h as f32 }
    }

    /// Paints only inside `rect` (None: everywhere) until the next call.
    #[cfg(test)]
    pub fn clip(&mut self, rect: Option<Rect>) {
        let full = Self::full(self.w, self.h);
        let rect = rect.map(|r| self.mv(r));
        self.set_clip(clip_rect(full, rect));
    }

    /// The pixels `rect` and the clip cover: (x range, y range), with the rect's bounds; only those in the limit.
    fn span(&self, rect: Rect) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let [x0, y0, x1, y1] = span(self.clip, self.w, self.h, rect);
        let [lx0, ly0, lx1, ly1] = self.limit;
        (x0.max(lx0)..x1.min(lx1), y0.max(ly0)..y1.min(ly1))
    }

    /// The clip's own coverage of pixel (x, y): a fractional clip edge blends. Exactly 1 inside it.
    fn clip_cover(&self, x: usize, y: usize) -> f32 {
        let c = self.clip;
        overlap(x as f32, c.x0, c.x1) * overlap(y as f32, c.y0, c.y1)
    }

    /// `cover` times the clip's coverage of pixel (x, y) (a pixel the clip covers whole is times 1: as it was).
    fn clipped(&self, x: usize, y: usize, cover: f32) -> f32 {
        let [x0, y0, x1, y1] = self.inner;
        if x >= x0 && x < x1 && y >= y0 && y < y1 { cover } else { cover * self.clip_cover(x, y) }
    }

    /// Source-over of premultiplied `s` at `cover`.
    fn over(&mut self, x: usize, y: usize, s: [f32; 4], cover: f32) {
        let cover = self.clipped(x, y, cover);
        if cover <= 0.0 || s[3] <= 0.0 {
            return;
        }
        let i = self.idx(x, y);
        let d = &mut self.px[i];
        let k = 1.0 - s[3] * cover;
        for c in 0..4 {
            d[c] = s[c] * cover + d[c] * k;
        }
    }

    /// vg_paint's `add_light`: light `rgb` at `a` added. Over an opaque pixel the colour just brightens; over a
    /// see-through one it is summed with it and the alpha grows to the brightest channel's.
    fn add(&mut self, x: usize, y: usize, rgb: [f32; 3], a: f32) {
        let a = self.clipped(x, y, a);
        if a <= 0.0 {
            return;
        }
        let i = self.idx(x, y);
        let d = &mut self.px[i];
        let n = [d[0] + rgb[0] * a, d[1] + rgb[1] * a, d[2] + rgb[2] * a];
        let peak = n[0].max(n[1]).max(n[2]);
        let oa = d[3].max(peak.min(1.0));
        *d = [n[0].min(oa), n[1].min(oa), n[2].min(oa), oa];
    }

    /// `image` 1:1 with its top left at whole px `at`, at `alpha`.
    pub fn blit(&mut self, image: &Image, at: [f32; 2], alpha: f32) {
        let (ox, oy) = ((at[0] + self.off[0]).round() as isize, (at[1] + self.off[1]).round() as isize);
        let rect = Rect { x0: ox as f32, y0: oy as f32, x1: (ox + image.w as isize) as f32, y1: (oy + image.h as isize) as f32 };
        let (xs, ys) = self.span(rect);
        for y in ys {
            for x in xs.clone() {
                let s = image.at((x as isize - ox) as usize, (y as isize - oy) as usize);
                self.over(x, y, s, alpha);
            }
        }
    }

    /// `image` stretched over `rect` (bilinear), at `alpha`.
    pub fn draw(&mut self, image: &Image, rect: Rect, alpha: f32) {
        if image.w == 0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let rect = self.mv(rect);
        let (sx, sy) = (image.w as f32 / rect.width(), image.h as f32 / rect.height());
        let (xs, ys) = self.span(rect);
        for y in ys {
            let cy = overlap(y as f32, rect.y0, rect.y1);
            let v = (y as f32 + 0.5 - rect.y0) * sy;
            for x in xs.clone() {
                let cover = overlap(x as f32, rect.x0, rect.x1) * cy;
                let s = image.sample((x as f32 + 0.5 - rect.x0) * sx, v);
                self.over(x, y, s.map(|c| c * alpha), cover);
            }
        }
    }

    /// `image` stretched over `rect` as light: its alpha times `alpha` adds `tint` (vg_paint's tinted additive quad;
    /// the light sprites are white in alpha).
    pub fn light(&mut self, image: &Image, rect: Rect, tint: [f32; 3], alpha: f32) {
        if image.w == 0 || rect.width() < 1.0 || alpha <= 0.003 {
            return;
        }
        let rect = self.mv(rect);
        let (sx, sy) = (image.w as f32 / rect.width(), image.h as f32 / rect.height());
        let (xs, ys) = self.span(rect);
        for y in ys {
            let v = (y as f32 + 0.5 - rect.y0) * sy;
            for x in xs.clone() {
                let a = image.sample_alpha((x as f32 + 0.5 - rect.x0) * sx, v);
                self.add(x, y, tint, a * alpha);
            }
        }
    }

    /// `image` on the quad whose top left goes to `o` and whose x and y edges are `ex`, `ey` (a rotated light), added.
    pub fn light_quad(&mut self, image: &Image, o: [f32; 2], ex: [f32; 2], ey: [f32; 2], tint: [f32; 3], alpha: f32) {
        let det = ex[0] * ey[1] - ex[1] * ey[0];
        if image.w == 0 || det.abs() < 1e-6 || alpha <= 0.003 {
            return;
        }
        let o = [o[0] + self.off[0], o[1] + self.off[1]];
        let corners = [o, [o[0] + ex[0], o[1] + ex[1]], [o[0] + ey[0], o[1] + ey[1]], [o[0] + ex[0] + ey[0], o[1] + ex[1] + ey[1]]];
        let bound = Rect {
            x0: corners.iter().map(|c| c[0]).fold(f32::MAX, f32::min),
            y0: corners.iter().map(|c| c[1]).fold(f32::MAX, f32::min),
            x1: corners.iter().map(|c| c[0]).fold(f32::MIN, f32::max),
            y1: corners.iter().map(|c| c[1]).fold(f32::MIN, f32::max),
        };
        let (xs, ys) = self.span(bound);
        for y in ys {
            for x in xs.clone() {
                let (px, py) = (x as f32 + 0.5 - o[0], y as f32 + 0.5 - o[1]);
                let u = (px * ey[1] - py * ey[0]) / det;
                let v = (ex[0] * py - ex[1] * px) / det;
                if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
                    continue;
                }
                let a = image.sample_alpha(u * image.w as f32, v * image.h as f32);
                self.add(x, y, tint, a * alpha);
            }
        }
    }

    /// Light from a coverage function over `bound`: `f(x, y)` gives (rgb, alpha) at a pixel centre.
    pub fn light_fn(&mut self, bound: Rect, mut f: impl FnMut(f32, f32) -> Option<([f32; 3], f32)>) {
        let (xs, ys) = self.span(self.mv(bound));
        for y in ys {
            for x in xs.clone() {
                if let Some((rgb, a)) = f(x as f32 + 0.5 - self.off[0], y as f32 + 0.5 - self.off[1]) {
                    self.add(x, y, rgb, a);
                }
            }
        }
    }

    /// Paint from a function over `bound`: `f(x, y)` gives a straight colour at a pixel centre and its coverage.
    pub fn paint_fn(&mut self, bound: Rect, mut f: impl FnMut(f32, f32) -> Option<(Rgba, f32)>) {
        let (xs, ys) = self.span(self.mv(bound));
        for y in ys {
            for x in xs.clone() {
                if let Some((colour, cover)) = f(x as f32 + 0.5 - self.off[0], y as f32 + 0.5 - self.off[1]) {
                    self.over(x, y, premul(colour), cover);
                }
            }
        }
    }

    /// A box with corners rounded by `radius`, filled with a colour that runs from `top` to `bottom`.
    pub fn round_gradient(&mut self, rect: Rect, radius: f32, top: Rgba, bottom: Rgba) {
        let rect = self.mv(rect);
        let (t, b) = (premul(top), premul(bottom));
        let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
        let (xs, ys) = self.span(rect);
        for y in ys {
            let py = y as f32 + 0.5;
            let f = ((py - rect.y0) / rect.height()).clamp(0.0, 1.0);
            let s: [f32; 4] = std::array::from_fn(|c| t[c] + (b[c] - t[c]) * f);
            for x in xs.clone() {
                let cover = if radius > 0.0 {
                    let px = x as f32 + 0.5;
                    // Distance outside the rounded box, through its inner rect.
                    let dx = (rect.x0 + radius - px).max(px - (rect.x1 - radius)).max(0.0);
                    let dy = (rect.y0 + radius - py).max(py - (rect.y1 - radius)).max(0.0);
                    let d = (dx * dx + dy * dy).sqrt() - radius;
                    let edge = overlap(x as f32, rect.x0, rect.x1) * overlap(y as f32, rect.y0, rect.y1);
                    (0.5 - d).clamp(0.0, 1.0).min(edge)
                } else {
                    overlap(x as f32, rect.x0, rect.x1) * overlap(y as f32, rect.y0, rect.y1)
                };
                self.over(x, y, s, cover);
            }
        }
    }

    pub fn round_fill(&mut self, rect: Rect, radius: f32, colour: Rgba) {
        self.round_gradient(rect, radius, colour, colour);
    }

    /// The outline of a rounded box, `width` px wide, inside its edge.
    pub fn round_stroke(&mut self, rect: Rect, radius: f32, width: f32, colour: Rgba) {
        let rect = self.mv(rect);
        let s = premul(colour);
        let radius = radius.min(rect.width() * 0.5).min(rect.height() * 0.5).max(0.0);
        let (xs, ys) = self.span(rect);
        let sd = |px: f32, py: f32, inset: f32| {
            let (x0, y0, x1, y1, r) = (rect.x0 + inset, rect.y0 + inset, rect.x1 - inset, rect.y1 - inset, (radius - inset).max(0.0));
            let dx = (x0 + r - px).max(px - (x1 - r));
            let dy = (y0 + r - py).max(py - (y1 - r));
            let outside = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt();
            outside + dx.max(dy).min(0.0) - r
        };
        for y in ys {
            for x in xs.clone() {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let outer = (0.5 - sd(px, py, 0.0)).clamp(0.0, 1.0);
                let inner = (0.5 - sd(px, py, width)).clamp(0.0, 1.0);
                self.over(x, y, s, (outer - inner).max(0.0));
            }
        }
    }

    /// `draw` from a `Resampled` made for the same image, rect (moved) and alpha: the same pixels without sampling.
    fn draw_resampled(&mut self, table: &Resampled) {
        let (xs, ys) = self.span(table.rect);
        for y in ys {
            for x in xs.clone() {
                let (s, cover) = table.px[(y - table.y0) * table.w + x - table.x0];
                self.over(x, y, s, cover);
            }
        }
    }

    /// `draw`'s sampled colours and coverages for `rect` (moved) over a whole `w` x `h` canvas, clip aside.
    fn resample(w: usize, h: usize, image: &Src, rect: Rect, alpha: f32) -> Resampled {
        let (sx, sy) = (image.w as f32 / rect.width(), image.h as f32 / rect.height());
        let [x0, y0, x1, y1] = span(Self::full(w, h), w, h, rect);
        let w = x1.saturating_sub(x0);
        let mut px = Vec::with_capacity(w * y1.saturating_sub(y0));
        for y in y0..y1 {
            let cy = overlap(y as f32, rect.y0, rect.y1);
            let v = (y as f32 + 0.5 - rect.y0) * sy;
            for x in x0..x1 {
                let cover = overlap(x as f32, rect.x0, rect.x1) * cy;
                let s = image.sample((x as f32 + 0.5 - rect.x0) * sx, v);
                px.push((s.map(|c| c * alpha), cover));
            }
        }
        Resampled { _image: image.clone(), rect, x0, y0, w, px }
    }

    /// Pixels `r` (x0, y0, x1, y1) from `base` (a whole canvas the same size), or clear.
    fn reset(&mut self, base: Option<&Canvas>, [x0, y0, x1, y1]: [usize; 4]) {
        for y in y0..y1 {
            let i = self.idx(x0, y);
            let row = &mut self.px[i..i + x1 - x0];
            match base {
                Some(base) => row.copy_from_slice(&base.px[base.idx(x0, y)..base.idx(x1, y)]),
                None => row.fill([0.0; 4]),
            }
        }
    }

    /// Pixels `r` (x0, y0, x1, y1), row by row (straight alpha).
    fn bytes(&self, [x0, y0, x1, y1]: [usize; 4]) -> Vec<u8> {
        let mut out = vec![0; (x1 - x0) * (y1 - y0) * 4];
        let mut pixels = out.chunks_exact_mut(4);
        for y in y0..y1 {
            let i = self.idx(x0, y);
            // The row's pixels first: zip asks it first, so no byte slot is taken past the row's end.
            for (p, pixel) in self.px[i..i + x1 - x0].iter().zip(pixels.by_ref()) {
                let a = p[3];
                let bytes = if a <= 0.0 {
                    [0; 4]
                } else if a == 1.0 {
                    // v / 1 is v.
                    let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    [c(p[0]), c(p[1]), c(p[2]), 255]
                } else {
                    let c = |v: f32| ((v / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    [c(p[0]), c(p[1]), c(p[2]), (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8]
                };
                pixel.copy_from_slice(&bytes);
            }
        }
        out
    }

    /// The pixels as an image (straight alpha).
    #[cfg(test)]
    pub fn image(&self) -> RgbaImage {
        RgbaImage::from_raw(self.w as u32, self.h as u32, self.bytes([0, 0, self.w, self.h])).unwrap()
    }

    /// One operation of a list, under its clip and offset, inside the limit. `table`: its `Resampled` when it is a
    /// draw that has one.
    fn run(&mut self, entry: &Entry, table: Option<&Resampled>) {
        self.set_clip(entry.clip);
        self.off = entry.off;
        match &entry.op {
            Op::Blit { image, at, alpha } => self.blit(image, *at, *alpha),
            Op::Draw { image, rect, alpha } => match table {
                Some(table) if image.w != 0 && rect.width() > 0.0 && rect.height() > 0.0 => self.draw_resampled(table),
                _ => self.draw(image, *rect, *alpha),
            },
            Op::Light { image, rect, tint, alpha } => self.light(image, *rect, *tint, *alpha),
            Op::LightQuad { image, o, ex, ey, tint, alpha } => self.light_quad(image, *o, *ex, *ey, *tint, *alpha),
            Op::Gradient { rect, radius, top, bottom } => self.round_gradient(*rect, *radius, *top, *bottom),
            Op::Stroke { rect, radius, width, colour } => self.round_stroke(*rect, *radius, *width, *colour),
            Op::Paint { bound, shape } => self.paint_fn(*bound, |x, y| shape.at(x, y)),
            Op::Light2 { bound, shape } => self.light_fn(*bound, |x, y| shape.light_at(x, y)),
        }
    }
}

/// The clip `rect` (moved; None: everything) gives on a canvas `full`.
fn clip_rect(full: Rect, rect: Option<Rect>) -> Rect {
    rect.map_or(full, |r| Rect { x0: r.x0.max(0.0), y0: r.y0.max(0.0), x1: r.x1.min(full.x1), y1: r.y1.min(full.y1) })
}

/// The pixels (x0, y0, x1, y1) that `rect` and clip `c` cover on a `w` x `h` canvas (none when x0 >= x1 or y0 >= y1).
fn span(c: Rect, w: usize, h: usize, rect: Rect) -> [usize; 4] {
    let (x0, x1) = (rect.x0.max(c.x0).floor().max(0.0) as usize, rect.x1.min(c.x1).ceil().max(0.0) as usize);
    let (y0, y1) = (rect.y0.max(c.y0).floor().max(0.0) as usize, rect.y1.min(c.y1).ceil().max(0.0) as usize);
    [x0, y0, x1.min(w), y1.min(h)]
}

/// A draw's sampled pixels, kept while the same draw is in every paint: `draw_resampled`.
struct Resampled {
    /// Kept alive: its address, in the table's key, is never another image's while the table is.
    _image: Src,
    /// The rect, moved.
    rect: Rect,
    x0: usize,
    y0: usize,
    w: usize,
    /// Each pixel's colour (premultiplied, times the alpha) and coverage.
    px: Vec<([f32; 4], f32)>,
}

/// A shape painted from its coverage at each pixel centre: `Canvas::paint_fn` (a colour) or `light_fn` (light).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// A filled circle (`look::disc`).
    Disc { c: [f32; 2], r: f32, colour: Rgba },
    /// A circle's outline `width` px wide on radius `r` (`look::ring`).
    Ring { c: [f32; 2], r: f32, width: f32, colour: Rgba },
    /// A sparkle's two diamonds, `r` long and `w` wide (`look::sparkle`).
    Star { c: [f32; 2], r: f32, w: f32, colour: Rgba },
    /// A card's glint: a slanted band `gw` wide from `gx` across `hole`, `hh` tall (`look`'s popup).
    Glint { hole: Rect, gx: f32, gw: f32, hh: f32 },
    /// A reel's shine: a tent `half` wide round a line slanting across `r` from `c` (`fx::shine`).
    Shine { r: Rect, c: f32, half: f32, alpha: f32 },
    /// A soft ring of light (`fx`'s ring_light).
    RingLight { c: [f32; 2], rad: f32, width: f32, colour: [f32; 3], alpha: f32 },
}

impl Shape {
    /// Its colour and coverage at pixel centre (x, y), as a paint.
    fn at(&self, x: f32, y: f32) -> Option<(Rgba, f32)> {
        match *self {
            Shape::Disc { c, r, colour } => {
                let d = ((x - c[0]).powi(2) + (y - c[1]).powi(2)).sqrt();
                let cover = (r - d + 0.5).clamp(0.0, 1.0);
                (cover > 0.0).then_some((colour, cover))
            }
            Shape::Ring { c, r, width, colour } => {
                let d = (((x - c[0]).powi(2) + (y - c[1]).powi(2)).sqrt() - r).abs();
                let cover = (width * 0.5 - d + 0.5).clamp(0.0, 1.0);
                (cover > 0.0).then_some((colour, cover))
            }
            Shape::Star { c, r, w, colour } => {
                let (dx, dy) = ((x - c[0]).abs(), (y - c[1]).abs());
                // Two diamonds, r long and w wide; inside one when |dx|/r + |dy|/w <= 1, softened by a pixel.
                let edge = |along: f32, across: f32| (1.0 - along / r - across / w) * w;
                let cover = (edge(dx, dy).max(edge(dy, dx)) + 0.5).clamp(0.0, 1.0);
                (cover > 0.0).then_some((colour, cover))
            }
            Shape::Glint { hole, gx, gw, hh } => {
                let left = gx - hh * 0.5 * ((y - hole.y0) / hh);
                let cover = (x + 0.5).min(left + gw) - (x - 0.5).max(left);
                (cover > 0.0).then_some(([255, 255, 255, 70], cover.min(1.0)))
            }
            Shape::Shine { .. } | Shape::RingLight { .. } => None,
        }
    }

    /// Its light and alpha at pixel centre (x, y).
    fn light_at(&self, x: f32, y: f32) -> Option<([f32; 3], f32)> {
        match *self {
            Shape::Shine { r, c, half, alpha } => {
                let centre = r.x0 + c - 0.6 * (y - r.y0);
                let d = (x - centre).abs();
                (d < half).then_some(([1.0; 3], alpha * (1.0 - d / half)))
            }
            Shape::RingLight { c, rad, width, colour, alpha } => {
                let d = (((x - c[0]).powi(2) + (y - c[1]).powi(2)).sqrt() - rad).abs();
                let cover = (width * 0.5 - d + 0.5).clamp(0.0, 1.0);
                (cover > 0.0).then_some((colour, cover * alpha))
            }
            _ => None,
        }
    }
}

/// One painting operation: `Canvas`'s methods of the same names.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Blit {
        image: Src,
        at: [f32; 2],
        alpha: f32,
    },
    Draw {
        image: Src,
        rect: Rect,
        alpha: f32,
    },
    Light {
        image: Src,
        rect: Rect,
        tint: [f32; 3],
        alpha: f32,
    },
    LightQuad {
        image: Src,
        o: [f32; 2],
        ex: [f32; 2],
        ey: [f32; 2],
        tint: [f32; 3],
        alpha: f32,
    },
    Gradient {
        rect: Rect,
        radius: f32,
        top: Rgba,
        bottom: Rgba,
    },
    Stroke {
        rect: Rect,
        radius: f32,
        width: f32,
        colour: Rgba,
    },
    /// `paint_fn` with a shape's colour.
    Paint {
        bound: Rect,
        shape: Shape,
    },
    /// `light_fn` with a shape's light.
    Light2 {
        bound: Rect,
        shape: Shape,
    },
}

/// An operation with the clip (moved, on the canvas) and offset it is painted under, and the pixels it can touch
/// (x0, y0, x1, y1).
#[derive(Debug, Clone)]
pub struct Entry {
    op: Op,
    clip: Rect,
    off: [f32; 2],
    span: [usize; 4],
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.op == other.op && self.clip == other.clip && self.off == other.off
    }
}

/// A paint written down: `Canvas`'s painting methods, kept in order to be painted by a `Layer`.
pub struct List {
    w: usize,
    h: usize,
    clip: Rect,
    off: [f32; 2],
    entries: Vec<Entry>,
}

impl List {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, clip: Canvas::full(w, h), off: [0.0; 2], entries: Vec::new() }
    }

    /// `Canvas::offset`.
    pub fn offset(&mut self, off: [f32; 2]) {
        self.off = off;
    }

    /// `Canvas::clip`.
    pub fn clip(&mut self, rect: Option<Rect>) {
        self.clip = clip_rect(Canvas::full(self.w, self.h), rect.map(|r| r.moved(self.off)));
    }

    /// `op`, touching what `bound` (on the canvas) and the clip cover.
    fn push(&mut self, op: Op, bound: Rect) {
        let span = span(self.clip, self.w, self.h, bound);
        self.entries.push(Entry { op, clip: self.clip, off: self.off, span });
    }

    pub fn blit(&mut self, image: &Src, at: [f32; 2], alpha: f32) {
        let (ox, oy) = ((at[0] + self.off[0]).round() as isize, (at[1] + self.off[1]).round() as isize);
        let bound = Rect { x0: ox as f32, y0: oy as f32, x1: (ox + image.w as isize) as f32, y1: (oy + image.h as isize) as f32 };
        self.push(Op::Blit { image: image.clone(), at, alpha }, bound);
    }

    pub fn draw(&mut self, image: &Src, rect: Rect, alpha: f32) {
        self.push(Op::Draw { image: image.clone(), rect, alpha }, rect.moved(self.off));
    }

    pub fn light(&mut self, image: &Src, rect: Rect, tint: [f32; 3], alpha: f32) {
        self.push(Op::Light { image: image.clone(), rect, tint, alpha }, rect.moved(self.off));
    }

    pub fn light_quad(&mut self, image: &Src, o: [f32; 2], ex: [f32; 2], ey: [f32; 2], tint: [f32; 3], alpha: f32) {
        let o2 = [o[0] + self.off[0], o[1] + self.off[1]];
        let corners = [o2, [o2[0] + ex[0], o2[1] + ex[1]], [o2[0] + ey[0], o2[1] + ey[1]], [o2[0] + ex[0] + ey[0], o2[1] + ex[1] + ey[1]]];
        let bound = Rect {
            x0: corners.iter().map(|c| c[0]).fold(f32::MAX, f32::min),
            y0: corners.iter().map(|c| c[1]).fold(f32::MAX, f32::min),
            x1: corners.iter().map(|c| c[0]).fold(f32::MIN, f32::max),
            y1: corners.iter().map(|c| c[1]).fold(f32::MIN, f32::max),
        };
        self.push(Op::LightQuad { image: image.clone(), o, ex, ey, tint, alpha }, bound);
    }

    pub fn round_gradient(&mut self, rect: Rect, radius: f32, top: Rgba, bottom: Rgba) {
        self.push(Op::Gradient { rect, radius, top, bottom }, rect.moved(self.off));
    }

    pub fn round_fill(&mut self, rect: Rect, radius: f32, colour: Rgba) {
        self.round_gradient(rect, radius, colour, colour);
    }

    pub fn round_stroke(&mut self, rect: Rect, radius: f32, width: f32, colour: Rgba) {
        self.push(Op::Stroke { rect, radius, width, colour }, rect.moved(self.off));
    }

    /// `Canvas::paint_fn` with `shape`'s colour, over `bound`.
    pub fn paint(&mut self, bound: Rect, shape: Shape) {
        self.push(Op::Paint { bound, shape }, bound.moved(self.off));
    }

    /// `Canvas::light_fn` with `shape`'s light, over `bound`.
    pub fn light_shape(&mut self, bound: Rect, shape: Shape) {
        self.push(Op::Light2 { bound, shape }, bound.moved(self.off));
    }
}

/// What a canvas starts from: a base image (the same size), or clear. Its `key` changes when its pixels do.
pub struct Start<'a> {
    pub base: Option<&'a Canvas>,
    pub key: u64,
}

/// A window's image kept between paints, with the list it shows.
#[derive(Default)]
pub struct Layer {
    /// The canvas size and the start it was painted from (None: not yet painted).
    painted: Option<(usize, usize, u64)>,
    entries: Vec<Entry>,
    out: RgbaImage,
    /// The draws in the last list (image, rect, alpha, offset, clip aside), and the sampled pixels of those that
    /// were in the list before it too.
    draws: HashSet<DrawKey>,
    tables: HashMap<DrawKey, Resampled>,
    /// Draws whose sampled pixels are kept for the next paint though it may not have them (`keep`).
    kept: HashSet<DrawKey>,
    /// The band painted in when it isn't worth threads.
    scratch: Option<Canvas>,
}

/// A draw, clip aside: its image, rect, alpha and offset, by their bits.
type DrawKey = (usize, [u32; 4], u32, [u32; 2]);

fn draw_key(entry: &Entry) -> Option<DrawKey> {
    let Op::Draw { image, rect, alpha } = &entry.op else { return None };
    Some(key_of(image, *rect, *alpha, entry.off))
}

fn key_of(image: &Src, r: Rect, alpha: f32, off: [f32; 2]) -> DrawKey {
    let rect = [r.x0.to_bits(), r.y0.to_bits(), r.x1.to_bits(), r.y1.to_bits()];
    (Arc::as_ptr(&image.0) as usize, rect, alpha.to_bits(), off.map(f32::to_bits))
}

/// The tile size the changed pixels are gathered in, and the rows a band (one thread's piece of work) has.
const TILE: usize = 16;
/// Changed pixels from which a paint is shared among threads.
const THREADED: usize = 40_000;

/// What each band of a paint reads.
struct Job<'a> {
    entries: &'a [Entry],
    tables: &'a HashMap<DrawKey, Resampled>,
    base: Option<&'a Canvas>,
    w: usize,
    h: usize,
}

impl Job<'_> {
    /// Band `rect` painted in `canvas`: from the start, every operation that touches it, in order; as bytes.
    fn paint(&self, canvas: &mut Canvas, rect: [usize; 4]) -> Vec<u8> {
        canvas.band(self.w, self.h, rect);
        canvas.reset(self.base, rect);
        for entry in self.entries {
            if meets(entry.span, rect) {
                canvas.run(entry, draw_key(entry).and_then(|key| self.tables.get(&key)));
            }
        }
        canvas.bytes(rect)
    }
}

/// Two pixel boxes (x0, y0, x1, y1) share a pixel.
fn meets(a: [usize; 4], b: [usize; 4]) -> bool {
    a[0].max(b[0]) < a[2].min(b[2]) && a[1].max(b[1]) < a[3].min(b[3])
}

impl Layer {
    /// The last image painted.
    pub fn image(&self) -> &RgbaImage {
        &self.out
    }

    /// The next paint keeps (or makes) the sampled pixels of this draw, as `List::draw` with offset `off` would on a
    /// `size` canvas: for one about to come.
    pub fn keep(&mut self, image: &Src, rect: Rect, alpha: f32, off: [f32; 2], (w, h): (usize, usize)) {
        if image.w == 0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let key = key_of(image, rect, alpha, off);
        self.tables.entry(key).or_insert_with(|| Canvas::resample(w, h, image, rect.moved(off), alpha));
        self.kept.insert(key);
    }

    /// Paints `list` from `start`, only where it differs from the list painted last. False when nothing did (the
    /// image is as it was). A big change is painted by several threads, a band each: each pixel is still painted
    /// by the same operations in the same order.
    pub fn paint(&mut self, list: List, start: Start) -> bool {
        let (w, h) = (list.w, list.h);
        let whole = self.painted != Some((w, h, start.key));
        let rects = if whole { vec![[0, 0, w, h]] } else { changed(&self.entries, &list.entries, w, h) };
        if whole {
            self.out = RgbaImage::new(w as u32, h as u32);
            self.painted = Some((w, h, start.key));
        }
        // A draw also in the last list keeps its sampled pixels.
        let draws: HashSet<DrawKey> = list.entries.iter().filter_map(draw_key).collect();
        let kept = std::mem::take(&mut self.kept);
        self.tables.retain(|key, _| draws.contains(key) || kept.contains(key));
        for entry in &list.entries {
            if let Some(key) = draw_key(entry)
                && self.draws.contains(&key)
                && !self.tables.contains_key(&key)
                && rects.iter().any(|&rect| meets(entry.span, rect))
                && let Op::Draw { image, rect, alpha } = &entry.op
                && image.w != 0
                && rect.width() > 0.0
                && rect.height() > 0.0
            {
                self.tables.insert(key, Canvas::resample(w, h, image, rect.moved(entry.off), *alpha));
            }
        }
        let bands: Vec<[usize; 4]> = rects.iter().flat_map(|&[x0, y0, x1, y1]| (y0..y1).step_by(TILE).map(move |y| [x0, y, x1, (y + TILE).min(y1)])).collect();
        let area: usize = rects.iter().map(|[x0, y0, x1, y1]| (x1 - x0) * (y1 - y0)).sum();
        let job = Job { entries: &list.entries, tables: &self.tables, base: start.base, w, h };
        let threads = if area >= THREADED { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8) } else { 1 };
        let painted: Vec<(usize, Vec<u8>)> = if threads > 1 {
            let next = AtomicUsize::new(0);
            std::thread::scope(|scope| {
                let workers: Vec<_> = (0..threads)
                    .map(|_| {
                        scope.spawn(|| {
                            let mut canvas = Canvas::new(0, 0);
                            let mut done = Vec::new();
                            loop {
                                let i = next.fetch_add(1, Ordering::Relaxed);
                                let Some(&band) = bands.get(i) else { break };
                                done.push((i, job.paint(&mut canvas, band)));
                            }
                            done
                        })
                    })
                    .collect();
                workers.into_iter().flat_map(|worker| worker.join().unwrap()).collect()
            })
        } else {
            let canvas = self.scratch.get_or_insert_with(|| Canvas::new(0, 0));
            bands.iter().enumerate().map(|(i, &band)| (i, job.paint(canvas, band))).collect()
        };
        let raw: &mut [u8] = &mut self.out;
        for (i, bytes) in painted {
            let [x0, y0, x1, y1] = bands[i];
            let row = (x1 - x0) * 4;
            for (y, from) in (y0..y1).zip(bytes.chunks_exact(row)) {
                raw[(y * w + x0) * 4..(y * w + x1) * 4].copy_from_slice(from);
            }
        }
        self.draws = draws;
        self.entries = list.entries;
        !rects.is_empty()
    }
}

/// The pixels where `new` may paint other than `old`, in rects of whole tiles: wherever either version of an
/// operation that differs touches (by place in the lists; one only in one list counts as differing).
fn changed(old: &[Entry], new: &[Entry], w: usize, h: usize) -> Vec<[usize; 4]> {
    let (tw, th) = (w.div_ceil(TILE), h.div_ceil(TILE));
    let mut tiles = vec![false; tw * th];
    let mut any = false;
    let mut mark = |[x0, y0, x1, y1]: [usize; 4]| {
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        any = true;
        for ty in y0 / TILE..y1.div_ceil(TILE) {
            for tx in x0 / TILE..x1.div_ceil(TILE) {
                tiles[ty * tw + tx] = true;
            }
        }
    };
    for i in 0..old.len().max(new.len()) {
        match (old.get(i), new.get(i)) {
            (Some(a), Some(b)) if a == b => {}
            (a, b) => {
                for entry in [a, b].into_iter().flatten() {
                    mark(entry.span);
                }
            }
        }
    }
    if !any {
        return Vec::new();
    }
    // Each row's runs of marked tiles, a run joined to the one above when it spans the same tiles.
    let mut rects: Vec<[usize; 4]> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    for ty in 0..th {
        let mut next = Vec::new();
        let mut tx = 0;
        while tx < tw {
            if !tiles[ty * tw + tx] {
                tx += 1;
                continue;
            }
            let start = tx;
            while tx < tw && tiles[ty * tw + tx] {
                tx += 1;
            }
            let (x0, x1) = (start * TILE, (tx * TILE).min(w));
            let (y0, y1) = (ty * TILE, ((ty + 1) * TILE).min(h));
            match open.iter().find(|&&i| rects[i][0] == x0 && rects[i][2] == x1) {
                Some(&i) => {
                    rects[i][3] = y1;
                    next.push(i);
                }
                None => {
                    next.push(rects.len());
                    rects.push([x0, y0, x1, y1]);
                }
            }
        }
        open = next;
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(canvas: &Canvas, x: usize, y: usize) -> [u8; 4] {
        canvas.image().get_pixel(x as u32, y as u32).0
    }

    #[test]
    fn source_over_and_clip() {
        let mut c = Canvas::new(8, 8);
        c.round_fill(Rect { x0: 0.0, y0: 0.0, x1: 8.0, y1: 8.0 }, 0.0, [255, 0, 0, 255]);
        c.clip(Some(Rect { x0: 0.0, y0: 0.0, x1: 4.0, y1: 8.0 }));
        c.round_fill(Rect { x0: 0.0, y0: 0.0, x1: 8.0, y1: 8.0 }, 0.0, [0, 0, 255, 128]);
        assert_eq!(px(&c, 1, 1), [127, 0, 128, 255]);
        assert_eq!(px(&c, 6, 1), [255, 0, 0, 255], "clipped away");
    }

    #[test]
    fn rounded_corners_are_soft() {
        let mut c = Canvas::new(20, 20);
        c.round_fill(Rect { x0: 0.0, y0: 0.0, x1: 20.0, y1: 20.0 }, 8.0, [255, 255, 255, 255]);
        assert_eq!(px(&c, 0, 0)[3], 0);
        assert_eq!(px(&c, 10, 10)[3], 255);
        assert_eq!(px(&c, 10, 0)[3], 255);
        let edge = px(&c, 1, 3)[3];
        assert!(edge > 0 && edge < 255, "{edge}");
    }

    #[test]
    fn light_adds() {
        let mut c = Canvas::new(2, 1);
        c.round_fill(Rect { x0: 0.0, y0: 0.0, x1: 1.0, y1: 1.0 }, 0.0, [100, 100, 100, 255]);
        c.light_fn(Rect { x0: 0.0, y0: 0.0, x1: 2.0, y1: 1.0 }, |_, _| Some(([1.0, 0.5, 0.0], 0.5)));
        assert_eq!(px(&c, 0, 0), [228, 164, 100, 255], "an opaque pixel brightens");
        assert_eq!(px(&c, 1, 0), [255, 128, 0, 128], "a clear one takes the light's brightest channel as alpha");
    }

    #[test]
    fn scaled_image() {
        let mut src = RgbaImage::new(2, 2);
        for pixel in src.pixels_mut() {
            pixel.0 = [0, 255, 0, 255];
        }
        let mut c = Canvas::new(10, 10);
        c.draw(&Image::new(&src), Rect { x0: 2.0, y0: 2.0, x1: 6.5, y1: 6.0 }, 1.0);
        assert_eq!(px(&c, 3, 3), [0, 255, 0, 255]);
        assert_eq!(px(&c, 6, 3)[3], 128, "half the pixel covered");
        assert_eq!(px(&c, 7, 3)[3], 0);
    }

    #[test]
    fn floor_is_the_library_floor() {
        let mut values =
            vec![0.0, -0.0, 0.5, -0.5, 1.0, -1.0, 2.5, -2.5, 8_388_607.5, -8_388_607.5, 8_388_608.0, 1e20, -1e20, f32::INFINITY, f32::NEG_INFINITY];
        values.extend((0..20000).map(|k| (k as f32 - 10000.0) * 0.0371));
        values.extend([f32::MIN_POSITIVE, -f32::MIN_POSITIVE, 1e-40, -1e-40, 0.99999994, -0.99999994]);
        for v in values {
            assert_eq!(floor(v).to_bits(), v.floor().to_bits(), "{v}");
        }
        assert!(floor(f32::NAN).is_nan());
    }
}
