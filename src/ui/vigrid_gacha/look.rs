//! The machine window's look, painted on the CPU (`paint`): Caravan's `UIVigridGachaWnd` `DrawMachine`, `DrawReel`,
//! `DrawStats`, `DrawControls`, `DrawPopup` and `DrawMessage`, in the DLL's order: the art and reels, the drum's front,
//! the stats, the controls, the "Your Pull" popup, the message.
//!
//! Caravan keeps the still parts (art with still reels, the stats, the controls) as overlays blended in, a rounding
//! step off where they overlap. Here each paint is written down as a `paint::List` and the window's `paint::Layer`
//! paints again only the pixels where it changed since the last frame, the same pixels a whole paint makes (the
//! golden test holds it to that); the art is a canvas of its own, the popup's art is resampled once. What still
//! costs is the jackpot's rays, which turn over the whole window every frame: painted in bands on several threads
//! (`RUSTNAROK_CLIENT_VIGRID_GACHA_TIMING`, release build on a WSL box: under 1 ms a frame under the waiting popup,
//! about 4 ms under the rays and rain).

use std::collections::HashMap;
use std::f32::consts::PI;

use rustnarok_client::grf::Grf;
use rustnarok_client::text::Font;

use super::fx;
use super::layout::{self, FRAME_IN, Layout, PCARDS, PINNER, POK, POPUP_H, POPUP_W, PTEXT, Rect};
use super::model::{self, hash01};
use super::paint::{Canvas, Image, Layer, List, Rgba, Shape, Src, Start, rgb};
use super::popup;
use super::state::{POP_S, Phase, Prize, REEL_GAP_S, SYM_COUNT, State};

/// The Gacha's art, decoded once (a name missing from the GRF is drawn as the DLL's fallback, or nothing).
pub struct Art {
    images: HashMap<&'static str, Src>,
}

impl Art {
    // ponytail: every PNG decoded at start (about 20 MB as f32 pixels; a GRF without them says so on stderr). Loading
    // on the first open would spare a player who never meets a machine.
    pub fn load(grf: &Grf) -> Self {
        let names = [layout::ZENY.art, layout::ZENY.over_art, layout::MVP.art, layout::MVP.over_art, layout::PNG_POPUP, layout::PNG_REWARDS]
            .into_iter()
            .chain([layout::PNG_XBTN, layout::PNG_TABGOLD])
            .chain(layout::PNG_FRAME)
            .chain(layout::PNG_FX)
            .chain(layout::PNG_SYM);
        let mut images = HashMap::new();
        for name in names {
            match crate::render::load_image(grf, &format!("{}{}{name}", crate::UI, layout::DIR)) {
                Ok(image) => {
                    images.insert(name, Src::new(Image::new(&image)));
                }
                Err(error) => eprintln!("vigrid gacha: {error}"),
            }
        }
        Self { images }
    }

    pub fn get(&self, name: &str) -> Option<&Src> {
        self.images.get(name)
    }
}

/// The painted controls (the DLL's hot_button ids); Ok is the popup's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hot {
    Close,
    Summon1,
    Summon10,
    Odds,
    Ok,
}

/// The rows the window has above (and below) the machine while the popup is up: the MVP machine is shorter than the
/// popup, whose frame the DLL let show past the window's edge.
pub fn popup_pad(l: &Layout) -> f32 {
    if POPUP_H > l.h { ((POPUP_H - l.h + 1.0) / 2.0).floor() } else { 0.0 }
}

/// Seconds since the third reel stopped (negative before): the machine-wide effects' clock.
pub fn land3(state: &State, now: f64) -> f32 {
    (now - state.spin_t0() - (state.stop_base() + f64::from(REEL_GAP_S) * 2.0)) as f32
}

/// The reel-stop effects run while a pull is shown, until FX_END_S after the third reel.
pub fn fx_on(state: &State, now: f64) -> bool {
    !matches!(state.phase(), Phase::Idle | Phase::Pulling) && land3(state, now) < model::FX_END_S
}

/// Something on the window moves at `now`: it is painted every frame.
pub fn animating(state: &State, now: f64) -> bool {
    matches!(state.phase(), Phase::Pulling | Phase::Spinning | Phase::Reveal | Phase::Claiming) || fx_on(state, now) || state.show_results(now)
}

/// What the pointer does to the controls.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pointer {
    pub hover: Option<Hot>,
    pub held: bool,
}

/// The CPU canvases and what they keep between paints: each window's last paint (painted again only where it changes),
/// the machine's art, the texts and icons.
#[derive(Default)]
pub struct Painter {
    machine: Layer,
    rewards: Layer,
    /// Each machine's art at canvas size, by the art it was made of, with a number of its own.
    bases: Vec<(&'static str, u64, Canvas)>,
    texts: HashMap<(String, [u8; 3], u32, bool), Src>,
    icons: HashMap<i32, Option<Src>>,
}

/// What the painter reads besides the state: the font, the item icons' source and the art.
pub struct Sources<'a> {
    pub font: &'a Font,
    pub grf: &'a Grf,
    pub items: &'a HashMap<u32, crate::ItemInfo>,
    pub art: &'a Art,
}

impl Painter {
    /// A line of text at `size` px (bold or not), rendered once.
    fn text(&mut self, font: &Font, text: &str, colour: [u8; 3], size: f32, bold: bool) -> &Src {
        if self.texts.len() > 96 {
            self.texts.clear();
        }
        self.texts
            .entry((text.to_owned(), colour, size.to_bits(), bold))
            .or_insert_with(|| Src::new(Image::new(&if bold { font.render_bold(text, colour, size) } else { font.render_sized(text, colour, size) })))
    }

    fn text_width(&mut self, font: &Font, text: &str, size: f32, bold: bool) -> f32 {
        if text.is_empty() { 0.0 } else { self.text(font, text, [255; 3], size, bold).w as f32 }
    }

    /// `text` with its top left at whole px `at`, at `alpha`.
    fn put_text(&mut self, canvas: &mut List, font: &Font, text: &str, at: [f32; 2], colour: Rgba, size: f32, bold: bool) {
        if text.is_empty() {
            return;
        }
        let image = self.text(font, text, [colour[0], colour[1], colour[2]], size, bold);
        canvas.blit(image, at, f32::from(colour[3]) / 255.0);
    }

    /// An item's icon (`id` 0: the Quest Points coin).
    fn icon(&mut self, id: i32, sources: &Sources) -> Option<&Src> {
        let item = if id == 0 { popup::QP_COIN_ITEM } else { id };
        self.icons
            .entry(item)
            .or_insert_with(|| {
                let info = sources.items.get(&u32::try_from(item).ok()?)?;
                crate::render::load_image(sources.grf, &crate::inventory::icon_path(info, true)).ok().map(|image| Src::new(Image::new(&image)))
            })
            .as_ref()
    }

    /// The window painted for `now` (`image`): the machine `popup_pad` rows down. False when it is as it was.
    pub fn paint(&mut self, state: &State, now: f64, pointer: Pointer, sources: &Sources) -> bool {
        let l = layout::layout(state.machine().art);
        let pad = popup_pad(l);
        let (w, h) = (l.w as usize, (l.h + 2.0 * pad) as usize);
        let mut canvas = List::new(w, h);
        if !self.bases.iter().any(|(art, _, base)| *art == l.art && base.w == w && base.h == h) {
            let mut base = Canvas::new(w, h);
            base.offset([0.0, pad]);
            match sources.art.get(l.art) {
                Some(art) if art.w == w && art.h == l.h as usize => base.blit(art, [0.0, 0.0], 1.0),
                Some(art) => base.draw(art, Rect { x0: 0.0, y0: 0.0, x1: l.w, y1: l.h }, 1.0),
                None => base.round_fill(Rect { x0: 0.0, y0: 0.0, x1: l.w, y1: l.h }, 12.0, [30, 40, 90, 230]),
            }
            self.bases.retain(|(art, _, _)| *art != l.art);
            let key = self.bases.iter().map(|(_, key, _)| key + 1).max().unwrap_or(1);
            self.bases.push((l.art, key, base));
        }
        canvas.offset([0.0, pad]);
        // A pull on its way to the popup: its art is resampled and its prizes' icons loaded ahead (one a frame),
        // while the reels still spin.
        if !state.rolled().is_empty() {
            let p = popup::origin(l);
            if let Some(art) = sources.art.get(layout::PNG_POPUP) {
                self.machine.keep(art, Rect { x0: p[0], y0: p[1], x1: p[0] + POPUP_W, y1: p[1] + POPUP_H }, 1.0, [0.0, pad], (w, h));
            }
            let item = |id: i32| if id == 0 { popup::QP_COIN_ITEM } else { id };
            if let Some(prize) = state.rolled().iter().find(|prize| prize.id >= 0 && !self.icons.contains_key(&item(prize.id))) {
                self.icon(prize.id, sources);
            }
        }

        let fx_on = fx_on(state, now);
        let fx = fx::Fx { l, art: sources.art, level: state.fx_level(), rgb: state.fx_rgb() };
        let land3 = land3(state, now);
        if fx_on {
            fx::rays(&mut canvas, &fx, land3);
        }
        self.reels(&mut canvas, state, l, now, sources.art, fx_on.then_some(&fx));
        if let Some(over) = sources.art.get(l.over_art) {
            canvas.clip(None);
            if over.w == l.over.width() as usize && over.h == l.over.height() as usize {
                canvas.blit(over, [l.over.x0, l.over.y0], 1.0);
            } else {
                canvas.draw(over, l.over, 1.0);
            }
        }
        if fx_on {
            for reel in 0..3 {
                let land = now - state.spin_t0() - (state.stop_base() + f64::from(REEL_GAP_S) * reel as f64);
                if land >= 0.0 {
                    fx::reel_fx(&mut canvas, &fx, reel, land as f32);
                }
            }
            fx::jackpot(&mut canvas, &fx, land3);
        }
        self.stats(&mut canvas, state, l, sources.font);
        let results = state.show_results(now);
        hot_button(&mut canvas, l.close, true, l.close.width() * 0.5, Hot::Close, pointer);
        if !results {
            hot_button(&mut canvas, l.summon1, state.can_summon(1), 22.0, Hot::Summon1, pointer);
            hot_button(&mut canvas, l.summon10, state.can_summon(10), 22.0, Hot::Summon10, pointer);
            hot_button(&mut canvas, l.rodds, true, 6.0, Hot::Odds, pointer);
        } else {
            self.popup(&mut canvas, state, l, now, pointer, sources);
        }
        self.message(&mut canvas, state, l, sources.font);
        let (_, key, base) = self.bases.iter().find(|(art, _, _)| *art == l.art).unwrap();
        self.machine.paint(canvas, Start { base: Some(base), key: *key })
    }

    /// The machine's last painted image.
    pub fn image(&self) -> &image::RgbaImage {
        self.machine.image()
    }

    /// The Rewards panel's last painted image.
    pub fn rewards_image(&self) -> &image::RgbaImage {
        self.rewards.image()
    }

    /// The three reels: spinning from the Summon click until each one's stop time, reel 1 at stop_base and each next
    /// REEL_GAP_S later; with the effects on, the shine sweeps each stopped reel.
    fn reels(&mut self, canvas: &mut List, state: &State, l: &Layout, now: f64, art: &Art, fx: Option<&fx::Fx>) {
        let phase = state.phase();
        let rolling = matches!(phase, Phase::Pulling | Phase::Spinning);
        for reel in 0..3 {
            let stop_at = state.stop_base() + f64::from(REEL_GAP_S) * reel as f64;
            let since = now - state.spin_t0() - stop_at;
            let spinning = phase == Phase::Pulling || (phase == Phase::Spinning && since < 0.0);
            draw_reel(canvas, art, l, reel, state.reel_final(reel), spinning, if rolling { since } else { 1.0 }, now - state.spin_t0());
            if let Some(fx) = fx
                && since >= 0.0
            {
                fx::shine(canvas, fx, reel, since as f32);
            }
        }
        canvas.clip(None);
    }

    /// The currency and Gacha Points on the art's stats plate, centred, with the art's soft shadow; and the points bar.
    fn stats(&mut self, canvas: &mut List, state: &State, l: &Layout, font: &Font) {
        let label = format!("{}:  ", state.machine().currency);
        let notes = [(label.as_str(), [245, 245, 250, 255]), (&state.notes().to_string(), [255, 222, 120, 255])];
        self.centred(canvas, font, l, l.notes, &notes, true, l.notes_px);
        let pity = format!("{} / {}", state.pity(), state.pity_at());
        self.centred(canvas, font, l, l.pity, &[("Gacha Points  ", [236, 238, 248, 255]), (&pity, [255, 170, 205, 255])], false, l.pity_px);
        let frac = if state.pity_at() > 0 { (state.pity() as f32 / state.pity_at() as f32).min(1.0) } else { 0.0 };
        let (a, b) = ([l.bar.x0 + 1.0, l.bar.y0 + 2.0], [l.bar.x1 - 2.0, l.bar.y1 - 2.0]);
        if frac > 0.0 {
            let e = a[0] + (b[0] - a[0]) * frac;
            canvas.round_gradient(Rect { x0: a[0], y0: a[1], x1: e, y1: b[1] }, 0.0, [255, 110, 170, 255], [214, 30, 110, 255]);
            canvas.round_fill(Rect { x0: a[0] + 1.0, y0: a[1] + 0.5, x1: e - 1.0, y1: a[1] + 1.5 }, 0.0, [255, 220, 235, 160]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn centred(&mut self, canvas: &mut List, font: &Font, l: &Layout, r: Rect, parts: &[(&str, Rgba)], bold: bool, size: f32) {
        // The DLL's float sizes (14.5) in whole px.
        let mut px = size.round();
        let width = |me: &mut Self, px: f32| parts.iter().map(|(text, _)| me.text_width(font, text, px, bold)).sum::<f32>();
        let mut w = width(self, px);
        if l.fit && w > r.width() && w > 0.0 {
            px = (size * r.width() / w).floor().round();
            w = width(self, px);
        }
        let mut x = ((r.x0 + r.x1 - w) * 0.5).floor();
        let y = ((r.y0 + r.y1 - px) * 0.5).floor();
        for (text, colour) in parts {
            self.put_text(canvas, font, text, [x + 1.0, y + 1.0], [0, 0, 20, 200], px, bold);
            self.put_text(canvas, font, text, [x, y], *colour, px, bold);
            x += self.text_width(font, text, px, bold);
        }
    }

    /// The line over the reels' top edge: 14 px wrapped at 400 px on a dark plate, red when bad, else green.
    fn message(&mut self, canvas: &mut List, state: &State, l: &Layout, font: &Font) {
        let msg = state.message();
        if msg.is_empty() {
            return;
        }
        const SIZE: f32 = 14.0;
        let mut lines: Vec<String> = Vec::new();
        for word in msg.split(' ') {
            match lines.last_mut() {
                Some(line) if self.text_width(font, &format!("{line} {word}"), SIZE, false) <= 400.0 => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.to_owned()),
            }
        }
        let tw = lines.iter().map(|line| self.text_width(font, line, SIZE, false)).fold(0.0, f32::max);
        let th = SIZE * lines.len() as f32;
        let a = [(l.w - tw) * 0.5 - 10.0, l.reel[0].y0 - th - 16.0];
        canvas.round_fill(Rect { x0: a[0], y0: a[1], x1: a[0] + tw + 20.0, y1: a[1] + th + 8.0 }, 8.0, [12, 22, 60, 235]);
        let colour = if state.message_bad() { [255, 150, 140, 255] } else { [170, 255, 190, 255] };
        for (i, line) in lines.iter().enumerate() {
            // ponytail: the rasterized line is taller than 14 px (its ascent and descent); lifted to sit as ImGui's.
            self.put_text(canvas, font, line, [(a[0] + 10.0).floor(), (a[1] + 2.0 + SIZE * i as f32).floor()], colour, SIZE, false);
        }
    }

    /// The "Your Pull" popup over the machine: its night-blue middle and twinkles, the art, the cards popping in one by
    /// one in their gold frames, the line under them and OK.
    fn popup(&mut self, canvas: &mut List, state: &State, l: &Layout, now: f64, pointer: Pointer, sources: &Sources) {
        let p = popup::origin(l);
        let inner = PINNER.moved(p);
        canvas.round_gradient(inner, 0.0, [22, 34, 96, 245], [10, 16, 56, 245]);
        for k in 0..12 {
            let area = Rect { x0: inner.x0 + 12.0, y0: inner.y0 + 8.0, x1: inner.x1 - 12.0, y1: inner.y1 - 8.0 };
            twinkle(canvas, area, 40 + k, now, 1.6 + 0.25 * (k % 4) as f32, 4.0);
        }
        if let Some(art) = sources.art.get(layout::PNG_POPUP) {
            canvas.draw(art, Rect { x0: p[0], y0: p[1], x1: p[0] + POPUP_W, y1: p[1] + POPUP_H }, 1.0);
        }

        let rolled = state.rolled();
        let n = rolled.len() as i32;
        let g = popup::grid(n, p);
        let cell = g.cell;
        let frame = sources.art.get(layout::PNG_FRAME[usize::from(g.big)]);
        let phase = state.phase();
        let t = now - state.phase_t0() - f64::from(POP_S);
        let shown = popup::shown(phase, n, t);
        canvas.clip(Some(inner));
        for (i, prize) in rolled.iter().enumerate().take(shown.max(0) as usize) {
            let i = i as i32;
            let c = popup::card(&g, i);
            let grow = popup::grow(popup::age(phase, t, i));
            let inset = (1.0 - grow) * cell * 0.5;
            let tc = popup::tier_colour(model::tier_class(state.tier_name(prize.tier)));
            let rare = tc != popup::TIER_COMMON_RGB;
            let (a, b) = ([c[0] + inset, c[1] + inset], [c[0] + cell - inset, c[1] + cell - inset]);
            let hole = Rect { x0: c[0] + cell * FRAME_IN.x0, y0: c[1] + cell * FRAME_IN.y0, x1: c[0] + cell * FRAME_IN.x1, y1: c[1] + cell * FRAME_IN.y1 };
            let pulse = 0.5 + 0.5 * (now * 3.0 + f64::from(i) * 0.7).sin() as f32;
            for k in (1..=3).rev() {
                let e = 2.5 * k as f32 * (0.6 + 0.4 * pulse);
                let alpha = (((if rare { 46 } else { 26 }) / k) as f32 * (0.5 + 0.5 * pulse)) as i32 + 8;
                canvas.round_fill(Rect { x0: a[0] - e, y0: a[1] - e, x1: b[0] + e, y1: b[1] + e }, 8.0, rgb(tc, alpha.clamp(0, 255) as u8));
            }
            let card = Rect { x0: a[0], y0: a[1], x1: b[0], y1: b[1] };
            if grow < 1.0 {
                if let Some(frame) = frame {
                    canvas.draw(frame, card, 1.0);
                }
                continue;
            }
            // The open middle: tier-tinted night blue, the icon a little smaller than the hole.
            canvas.round_gradient(hole, 0.0, rgb(tc, 90), [14, 22, 70, 255]);
            let is = (hole.width().min(hole.height()) * 0.8).floor();
            let at = [(hole.x0 + (hole.width() - is) * 0.5).floor(), (hole.y0 + (hole.height() - is) * 0.5).floor()];
            self.symbol(canvas, prize, at, is, sources);
            // A glint sweeping across the middle every few seconds.
            let sweep = ((now * 0.45 + f64::from(i) * 0.08).rem_euclid(1.0)) as f32 * 2.2 - 0.6;
            if sweep > -0.3 && sweep < 1.3 {
                let (gx, gw, hh) = (hole.x0 + hole.width() * sweep, hole.width() * 0.18, hole.height());
                canvas.clip(Some(hole));
                canvas.paint(hole, Shape::Glint { hole, gx, gw, hh });
                canvas.clip(Some(inner));
            }
            if let Some(frame) = frame {
                if frame.w == cell as usize {
                    canvas.blit(frame, c, 1.0);
                } else {
                    canvas.draw(frame, Rect { x0: c[0], y0: c[1], x1: c[0] + cell, y1: c[1] + cell }, 1.0);
                }
            }
            for k in 0..(if rare { 3 } else { 1 }) {
                let area = Rect { x0: c[0], y0: c[1], x1: c[0] + cell, y1: c[1] + cell };
                twinkle(canvas, area, i * 8 + k, now, 1.1 + 0.3 * k as f32, if g.big { 7.0 } else { 5.0 });
            }
            if prize.amount > 1 && prize.id > 0 {
                let fs: f32 = if g.big { 15.0 } else { 11.5 };
                let q = format!("x{}", prize.amount);
                let px = fs.round();
                let tw = self.text_width(sources.font, &q, px, true);
                let tp = [(hole.x1 - tw + 1.0).floor(), (hole.y1 - fs + 2.0).floor() - 2.0];
                self.put_text(canvas, sources.font, &q, [tp[0] + 1.0, tp[1] + 1.0], [0, 0, 0, 220], px, true);
                self.put_text(canvas, sources.font, &q, tp, [255, 255, 255, 255], px, true);
            }
        }
        canvas.clip(None);

        // The line under the cards.
        let done = phase == Phase::Done;
        let msg = state.message();
        let line = if !done {
            "Handing over your prizes..."
        } else if msg.is_empty() {
            "Added to your inventory (Quest Points to your account)."
        } else {
            msg
        };
        let colour = if done && !msg.is_empty() && state.message_bad() { [255, 120, 110, 255] } else { [255, 225, 150, 255] };
        let ls = 12.5f32;
        let lw = self.text_width(sources.font, line, ls.round(), false);
        let at = [(p[0] + (PTEXT.x0 + PTEXT.x1) * 0.5 - lw * 0.5).floor(), (p[1] + (PTEXT.y0 + PTEXT.y1) * 0.5 - ls * 0.5).floor() - 1.0];
        self.put_text(canvas, sources.font, line, at, colour, ls.round(), false);
        hot_button(canvas, POK.moved(p), done, 18.0, Hot::Ok, pointer);
        let _ = PCARDS;
    }

    /// A prize's picture in an `s` px square at `at`: its icon (a grey plate without), the Quest Points coin (or a drawn
    /// one), or the mystery costume's "?" box.
    fn symbol(&mut self, canvas: &mut List, prize: &Prize, at: [f32; 2], s: f32, sources: &Sources) {
        let square = Rect { x0: at[0], y0: at[1], x1: at[0] + s, y1: at[1] + s };
        if prize.id >= 0 {
            if let Some(icon) = self.icon(prize.id, sources) {
                canvas.draw(icon, square, 1.0);
            } else if prize.id > 0 {
                canvas.round_fill(square, 4.0, rgb(0xdde1ea, 255));
            } else {
                let (c, r) = ([at[0] + s * 0.5, at[1] + s * 0.5], s * 0.38);
                disc(canvas, c, r, rgb(0xe0a020, 255));
                ring(canvas, c, r, 2.0, rgb(0xffffff, 255));
                let px = (s * 0.42).round();
                self.put_text(canvas, sources.font, "QP", [(c[0] - s * 0.17).floor(), (c[1] - s * 0.22).floor()], [255; 4], px, true);
            }
            return;
        }
        let b = Rect { x0: at[0] + s * 0.12, y0: at[1] + s * 0.12, x1: at[0] + s * 0.88, y1: at[1] + s * 0.88 };
        canvas.round_fill(b, 6.0, rgb(0xe8508a, 255));
        canvas.round_stroke(b, 6.0, 2.0, [255; 4]);
        let px = (s * 0.55).round();
        self.put_text(canvas, sources.font, "?", [(at[0] + s * 0.38).floor(), (at[1] + s * 0.2).floor()], [255; 4], px, true);
    }
}

/// hot_button's look: a soft glow on hover (brighter while held), darkened when disabled.
fn hot_button(canvas: &mut List, r: Rect, enabled: bool, round: f32, id: Hot, pointer: Pointer) {
    if !enabled {
        canvas.round_fill(r, round, [0, 0, 0, 120]);
    } else if pointer.hover == Some(id) {
        canvas.round_fill(r, round, [255, 255, 255, if pointer.held { 70 } else { 40 }]);
    }
}

/// Reel symbol `sym` (any int: it wraps around the nine) as an `s` px square centred on `c`.
fn draw_sym(canvas: &mut List, art: &Art, sym: i32, c: [f32; 2], s: f32) {
    let sym = sym.rem_euclid(SYM_COUNT) as usize;
    if let Some(image) = art.get(layout::PNG_SYM[sym]) {
        canvas.draw(image, Rect { x0: c[0] - s * 0.5, y0: c[1] - s * 0.5, x1: c[0] + s * 0.5, y1: c[1] + s * 0.5 }, 1.0);
    }
}

/// One reel window. Spinning, the symbols roll down at 13 cells a second (each reel a little out of step); stopped,
/// its final symbol in the middle with the strip's neighbours above and below, after a short bounce.
#[allow(clippy::too_many_arguments)]
fn draw_reel(canvas: &mut List, art: &Art, l: &Layout, reel: usize, final_sym: i32, spinning: bool, since_stop: f64, since_spin: f64) {
    let r = l.reel[reel];
    let (w, h) = (r.width(), r.height());
    let cell = h / l.cell_div;
    let s = (w * 0.86).min(cell * 0.95).floor();
    let mid = r.centre();
    canvas.clip(Some(r));
    if spinning {
        let pos = since_spin * 13.0 + reel as f64 * 1.7;
        let idx = pos as i32;
        let off = (pos - f64::from(idx)) as f32 * cell;
        for k in -2..=2 {
            draw_sym(canvas, art, (idx - k) * 4 + reel as i32 * 3, [mid[0], mid[1] + off + k as f32 * cell], s);
        }
    } else {
        let bounce = if since_stop < 0.22 { (since_stop / 0.22 * std::f64::consts::PI).sin() as f32 * cell * 0.12 } else { 0.0 };
        draw_sym(canvas, art, final_sym, [mid[0], mid[1] + bounce], s);
        draw_sym(canvas, art, final_sym + 4, [mid[0], mid[1] - cell + bounce], s);
        draw_sym(canvas, art, final_sym + 7, [mid[0], mid[1] + cell + bounce], s);
    }
    // The drum's curve: the symbols darken towards its top and bottom edges.
    let band = h * 0.3;
    let (dark, clear) = ([60, 40, 25, 110], [60, 40, 25, 0]);
    canvas.round_gradient(Rect { y1: r.y0 + band, ..r }, 0.0, dark, clear);
    canvas.round_gradient(Rect { y0: r.y1 - band, ..r }, 0.0, clear, dark);
}

/// A filled circle.
pub fn disc(canvas: &mut List, c: [f32; 2], r: f32, colour: Rgba) {
    let bound = Rect { x0: c[0] - r - 1.0, y0: c[1] - r - 1.0, x1: c[0] + r + 1.0, y1: c[1] + r + 1.0 };
    canvas.paint(bound, Shape::Disc { c, r, colour });
}

/// A circle's outline `width` px wide, centred on radius `r`.
pub fn ring(canvas: &mut List, c: [f32; 2], r: f32, width: f32, colour: Rgba) {
    let o = r + width * 0.5 + 1.0;
    let bound = Rect { x0: c[0] - o, y0: c[1] - o, x1: c[0] + o, y1: c[1] + o };
    canvas.paint(bound, Shape::Ring { c, r, width, colour });
}

/// gacha_draw_sparkle: a soft dot and a four-pointed star, white.
fn sparkle(canvas: &mut List, c: [f32; 2], r: f32, a: f32) {
    if a <= 0.0 || r <= 0.0 {
        return;
    }
    disc(canvas, c, r * 0.55, [255, 255, 255, (60.0 * a) as u8]);
    let w = r * 0.22;
    let star = [255, 255, 255, (255.0 * a).min(255.0) as u8];
    let bound = Rect { x0: c[0] - r - 1.0, y0: c[1] - r - 1.0, x1: c[0] + r + 1.0, y1: c[1] + r + 1.0 };
    canvas.paint(bound, Shape::Star { c, r, w, colour: star });
}

/// gacha_draw_twinkle: a sparkle that lights and fades every `period` s, at a new spot in `area` each time.
pub fn twinkle(canvas: &mut List, area: Rect, seed: i32, t: f64, period: f32, size: f32) {
    let u = t / f64::from(period) + f64::from(hash01(seed, 7));
    let cycle = u.floor();
    let f = (u - cycle) as f32;
    let lit = (f * PI).sin();
    let cycle = cycle as i32;
    let c = [area.x0 + area.width() * hash01(seed, cycle), area.y0 + area.height() * hash01(seed + 101, cycle)];
    sparkle(canvas, c, size * (0.5 + 0.5 * lit), lit * lit);
}

/// The Rewards panel's controls: Close, a tier's tab, the scroll bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RHot {
    Close,
    Tab(i32),
    Bar,
}

/// What the pointer does on the Rewards panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RPointer {
    pub hover: Option<RHot>,
    pub held: Option<RHot>,
    /// The slot under it (0..43).
    pub slot: Option<i32>,
}

impl Painter {
    /// The Gacha Rewards panel (the DLL's draw_rewards_window): the art, its X, the price line, a tab per tier with its
    /// odds, the shown tier's prizes in 11 x 4 slots and the scroll bar.
    /// False when it is as it was (`rewards_image`).
    pub fn paint_rewards(&mut self, state: &State, now: f64, pointer: RPointer, sources: &Sources) -> bool {
        use super::layout::{GRID, PNG_REWARDS, PNG_TABGOLD, PNG_XBTN, RCLOSE, REWARDS_H, REWARDS_W, RNOTE, RSCROLL};
        use super::rewards;
        let (w, h) = (REWARDS_W as usize, REWARDS_H as usize);
        let mut canvas = List::new(w, h);
        let font = sources.font;
        let whole = Rect { x0: 0.0, y0: 0.0, x1: REWARDS_W, y1: REWARDS_H };
        if let Some(art) = sources.art.get(PNG_REWARDS) {
            if art.w == w && art.h == h { canvas.blit(art, [0.0, 0.0], 1.0) } else { canvas.draw(art, whole, 1.0) }
        }
        if let Some(x) = sources.art.get(PNG_XBTN) {
            canvas.draw(x, RCLOSE, 1.0);
        }
        if pointer.hover == Some(RHot::Close) {
            canvas.round_fill(RCLOSE, RCLOSE.width() * 0.5, [255, 255, 255, if pointer.held == Some(RHot::Close) { 70 } else { 40 }]);
        }
        let line = model::price_line(state.machine(), state.price());
        let tw = self.text_width(font, &line, 14.0, false);
        let at = [((RNOTE.x0 + RNOTE.x1 - tw) * 0.5).floor(), ((RNOTE.y0 + RNOTE.y1 - 14.0) * 0.5).floor() - 1.0];
        self.put_text(&mut canvas, font, &line, at, [110, 45, 15, 255], 14.0, false);

        let ntab = rewards::tabs(state);
        let tab = rewards::clamp_tab(state.rewards_tab(), ntab);
        let gold = sources.art.get(PNG_TABGOLD);
        for i in 0..ntab {
            let sel = tab == i;
            let alpha = if sel {
                255.0
            } else if pointer.held == Some(RHot::Tab(i)) {
                200.0
            } else if pointer.hover == Some(RHot::Tab(i)) {
                110.0
            } else {
                0.0
            };
            if let Some(gold) = gold
                && alpha > 0.0
            {
                canvas.draw(gold, rewards::gold_rect(i), alpha / 255.0);
            }
            if !sel {
                self.tab_labels(&mut canvas, state, font, i, false);
            }
        }
        if ntab > 0 {
            // The shown tab: a second gold face breathing on the clock, a sparkle, then its labels.
            let pulse = 0.5 + 0.5 * (now * 3.0).sin() as f32;
            if let Some(gold) = gold {
                canvas.draw(gold, rewards::gold_rect(tab), (70.0 * pulse).floor() / 255.0);
                twinkle(&mut canvas, rewards::tab_rect(tab), 300 + tab, now, 1.4, 5.0);
            }
            self.tab_labels(&mut canvas, state, font, tab, true);
        }

        let list = rewards::list(state, tab);
        let max = rewards::max_scroll(list.len() as i32);
        let row = rewards::clamp_scroll(state.rewards_scroll(), max);
        let g = rewards::grid();
        let is = (g.slot * 0.6).floor();
        for i in 0..rewards::COLS * rewards::ROWS {
            let Some(prize) = list.get((row * rewards::COLS + i) as usize) else { break };
            let r = rewards::slot(&g, i);
            if pointer.slot == Some(i) {
                let tc = popup::tier_colour(model::tier_class(state.tier_name(prize.tier)));
                canvas.round_fill(Rect { x0: r.x0 + 3.0, y0: r.y0 + 3.0, x1: r.x1 - 3.0, y1: r.y1 - 3.0 }, 4.0, rgb(tc, 70));
            }
            self.symbol(&mut canvas, prize, [(r.x0 + (g.slot - is) * 0.5).floor(), (r.y0 + (g.slot - is) * 0.5).floor()], is, sources);
            let n = rewards::amount(prize);
            if !n.is_empty() {
                let tw = self.text_width(font, &n, 12.0, true);
                self.put_text(&mut canvas, font, &n, [(r.x1 - tw - 6.0).floor(), (r.y1 - 12.0 - 4.0).floor() - 2.0], [40, 40, 60, 255], 12.0, true);
            }
        }
        if max > 0 {
            let (th, ty) = rewards::thumb(row, max);
            let hot = pointer.hover == Some(RHot::Bar) || pointer.held == Some(RHot::Bar);
            let radius = RSCROLL.width() * 0.5;
            canvas.round_fill(RSCROLL, radius, [30, 50, 120, 90]);
            let thumb = Rect { x0: RSCROLL.x0 + 1.0, y0: ty, x1: RSCROLL.x1 - 1.0, y1: ty + th };
            canvas.round_gradient(thumb, 0.0, [255, 236, 160, 255], [214, 150, 40, 255]);
            canvas.round_stroke(thumb, radius, 1.0, if hot { [255; 4] } else { [150, 90, 10, 255] });
        }
        let _ = GRID;
        self.rewards.paint(canvas, Start { base: None, key: 0 })
    }

    /// A tab's tier name over its odds, centred: brown on the gold face, blue on the others; a long name shrinks.
    fn tab_labels(&mut self, canvas: &mut List, state: &State, font: &Font, i: i32, sel: bool) {
        let Some(tier) = state.tiers().get(i as usize) else { return };
        let r = super::rewards::tab_rect(i);
        let colour = if sel { [110, 50, 0, 255] } else { [25, 45, 120, 255] };
        let (cx, mid) = (r.centre()[0], r.centre()[1]);
        let (mut nfs, mut pfs) = (13.0f32, 12.0f32);
        let mut nw = self.text_width(font, &tier.name, nfs, true);
        let mut pw = self.text_width(font, &tier.pct, pfs, true);
        let fit = super::rewards::tab_fit(nw, pw);
        if fit < 1.0 {
            (nfs, pfs) = ((13.0 * fit).floor(), (12.0 * fit).floor());
            nw = self.text_width(font, &tier.name, nfs, true);
            pw = self.text_width(font, &tier.pct, pfs, true);
        }
        // ponytail: lifted 2 px: the rasterized lines carry their ascent above the glyphs, ImGui's don't.
        self.put_text(canvas, font, &tier.name, [(cx - nw * 0.5).floor(), (mid - nfs).floor() - 1.0], colour, nfs, true);
        self.put_text(canvas, font, &tier.pct, [(cx - pw * 0.5).floor(), mid.floor() - 2.0], colour, pfs, true);
    }
}
