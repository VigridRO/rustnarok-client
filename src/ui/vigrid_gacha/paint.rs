//! A small CPU painter for the Gacha's windows: what Caravan's `vg_paint` / `vg_drawlist` do that rustnarok's sprite
//! pipeline can't (it has straight-alpha quads only: no tint, rotation, gradient, rounded box or additive light).
//! The window is painted here into one image, uploaded as one texture and drawn as one sprite.
//!
//! Pixels are premultiplied RGBA in 0..1, in the images' own (sRGB) space, as `vg_paint` blends.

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
}

impl Image {
    pub fn new(image: &RgbaImage) -> Self {
        let px = image.pixels().map(|pixel| premul(pixel.0)).collect();
        Self { w: image.width() as usize, h: image.height() as usize, px }
    }

    fn at(&self, x: usize, y: usize) -> [f32; 4] {
        self.px[y * self.w + x]
    }

    /// Bilinear, clamped to the edge; (u, v) in source px, pixel centres at .5.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let (u, v) = (u - 0.5, v - 0.5);
        let (x0, y0) = (u.floor(), v.floor());
        let (fx, fy) = (u - x0, v - y0);
        let clamp = |value: f32, size: usize| (value.max(0.0) as usize).min(size - 1);
        let (xa, xb) = (clamp(x0, self.w), clamp(x0 + 1.0, self.w));
        let (ya, yb) = (clamp(y0, self.h), clamp(y0 + 1.0, self.h));
        let (p, q, r, s) = (self.at(xa, ya), self.at(xb, ya), self.at(xa, yb), self.at(xb, yb));
        std::array::from_fn(|c| (p[c] * (1.0 - fx) + q[c] * fx) * (1.0 - fy) + (r[c] * (1.0 - fx) + s[c] * fx) * fy)
    }
}

/// How much of the pixel span [p, p + 1) lies in [a, b).
fn overlap(p: f32, a: f32, b: f32) -> f32 {
    ((p + 1.0).min(b) - p.max(a)).clamp(0.0, 1.0)
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    px: Vec<[f32; 4]>,
    clip: Rect,
    /// Where (0, 0) of what is painted lands: every position given is moved by it.
    off: [f32; 2],
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0.0; 4]; w * h], clip: Self::full(w, h), off: [0.0; 2] }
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
    pub fn clip(&mut self, rect: Option<Rect>) {
        let full = Self::full(self.w, self.h);
        let rect = rect.map(|r| self.mv(r));
        self.clip = rect.map_or(full, |r| Rect { x0: r.x0.max(0.0), y0: r.y0.max(0.0), x1: r.x1.min(full.x1), y1: r.y1.min(full.y1) });
    }

    /// The whole of `other` (the same size) in place of this one's pixels.
    pub fn copy_from(&mut self, other: &Canvas) {
        self.px.copy_from_slice(&other.px);
    }

    /// The pixels `rect` and the clip cover: (x range, y range), with the rect's bounds.
    fn span(&self, rect: Rect) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
        let c = self.clip;
        let (x0, x1) = (rect.x0.max(c.x0).floor().max(0.0) as usize, rect.x1.min(c.x1).ceil().max(0.0) as usize);
        let (y0, y1) = (rect.y0.max(c.y0).floor().max(0.0) as usize, rect.y1.min(c.y1).ceil().max(0.0) as usize);
        (x0..x1.min(self.w), y0..y1.min(self.h))
    }

    /// The clip's own coverage of pixel (x, y): a fractional clip edge blends.
    fn clip_cover(&self, x: usize, y: usize) -> f32 {
        let c = self.clip;
        overlap(x as f32, c.x0, c.x1) * overlap(y as f32, c.y0, c.y1)
    }

    /// Source-over of premultiplied `s` at `cover`.
    fn over(&mut self, x: usize, y: usize, s: [f32; 4], cover: f32) {
        let cover = cover * self.clip_cover(x, y);
        if cover <= 0.0 || s[3] <= 0.0 {
            return;
        }
        let d = &mut self.px[y * self.w + x];
        let k = 1.0 - s[3] * cover;
        for c in 0..4 {
            d[c] = s[c] * cover + d[c] * k;
        }
    }

    /// vg_paint's `add_light`: light `rgb` at `a` added. Over an opaque pixel the colour just brightens; over a
    /// see-through one it is summed with it and the alpha grows to the brightest channel's.
    fn add(&mut self, x: usize, y: usize, rgb: [f32; 3], a: f32) {
        let a = a * self.clip_cover(x, y);
        if a <= 0.0 {
            return;
        }
        let d = &mut self.px[y * self.w + x];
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
                let s = image.sample((x as f32 + 0.5 - rect.x0) * sx, v);
                self.add(x, y, tint, s[3] * alpha);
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
                let s = image.sample(u * image.w as f32, v * image.h as f32);
                self.add(x, y, tint, s[3] * alpha);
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

    /// The pixels as an image to upload (straight alpha).
    pub fn image(&self) -> RgbaImage {
        let mut out = RgbaImage::new(self.w as u32, self.h as u32);
        for (pixel, p) in out.pixels_mut().zip(&self.px) {
            let a = p[3];
            pixel.0 = if a <= 0.0 {
                [0; 4]
            } else {
                let c = |v: f32| ((v / a).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                [c(p[0]), c(p[1]), c(p[2]), (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8]
            };
        }
        out
    }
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
}
