//! The Gacha's art rectangles (Caravan's `core/gacha_layout.hpp`, from the DLL's `gacha_art.inc`): every number is in
//! the art's own pixels, which are the window's (the art is stored at window size and drawn 1:1).

use super::model::Art;

/// Left, top, right, bottom (right and bottom exclusive, as the DLL's float[4]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

const fn r(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect { x0, y0, x1, y1 }
}

impl Rect {
    /// ImRect::Contains: left and top in, right and bottom out.
    pub fn contains(&self, [x, y]: [f32; 2]) -> bool {
        x >= self.x0 && y >= self.y0 && x < self.x1 && y < self.y1
    }

    pub fn centre(&self) -> [f32; 2] {
        [(self.x0 + self.x1) * 0.5, (self.y0 + self.y1) * 0.5]
    }

    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f32 {
        self.y1 - self.y0
    }

    pub fn moved(&self, [dx, dy]: [f32; 2]) -> Rect {
        r(self.x0 + dx, self.y0 + dy, self.x1 + dx, self.y1 + dy)
    }

    pub fn array(&self) -> [f32; 4] {
        [self.x0, self.y0, self.x1, self.y1]
    }
}

// The prize popup.
pub const POPUP_W: f32 = 620.0;
pub const POPUP_H: f32 = 413.0;
pub const PINNER: Rect = r(97.0, 176.0, 523.0, 308.0);
pub const PCARDS: Rect = r(105.0, 180.0, 515.0, 283.0);
pub const PTEXT: Rect = r(121.0, 283.0, 499.0, 304.0);
pub const POK: Rect = r(233.0, 312.0, 387.0, 350.0);

// The Gacha Rewards panel.
pub const REWARDS_W: f32 = 760.0;
pub const REWARDS_H: f32 = 507.0;
pub const RCLOSE: Rect = r(702.0, 4.0, 753.0, 55.0);
pub const TAB0: Rect = r(98.0, 173.0, 177.0, 200.0);
pub const GRID: Rect = r(87.0, 223.0, 672.0, 434.0);
pub const RSCROLL: Rect = r(674.0, 225.0, 681.0, 432.0);
pub const RNOTE: Rect = r(181.0, 141.0, 579.0, 156.0);
pub const TAB_PITCH: f32 = 97.08;
/// The lit tab's gold plate; tab i is TAB0 (and this) moved right by i pitches.
pub const TABGOLD: Rect = r(94.0, 170.0, 181.0, 206.0);

/// A prize frame's two sizes (px of the PNG), and the part inside it that holds the item picture, as fractions.
pub const FRAME_PX: [f32; 2] = [44.0, 72.0];
pub const FRAME_IN: Rect = r(0.126, 0.154, 0.874, 0.840);

/// The PNGs, under the UI folder (`crate::UI`), in Vigrid's GRF.
pub const DIR: &str = "vigrid\\gacha\\";
pub const PNG_POPUP: &str = "popup.png";
pub const PNG_REWARDS: &str = "rewards.png";
pub const PNG_XBTN: &str = "gacha_xbtn.png";
pub const PNG_TABGOLD: &str = "gacha_tabgold.png";
pub const PNG_FRAME: [&str; 2] = ["gacha_frame44.png", "gacha_frame72.png"];
pub const PNG_FX: [&str; 4] = ["fx_orb.png", "fx_flare.png", "fx_streak.png", "fx_rays.png"];
/// The nine reel symbols: 7, cherries, star; each red, blue, purple.
pub const PNG_SYM: [&str; 9] = [
    "gacha_sym0.png",
    "gacha_sym1.png",
    "gacha_sym2.png",
    "gacha_sym3.png",
    "gacha_sym4.png",
    "gacha_sym5.png",
    "gacha_sym6.png",
    "gacha_sym7.png",
    "gacha_sym8.png",
];

/// One machine's window: its size, painted controls, reel windows, drum front and stats plate.
#[derive(Debug, PartialEq)]
pub struct Layout {
    pub w: f32,
    pub h: f32,
    /// Window px per art source px (sizes the reel-stop effects).
    pub scale: f32,
    /// A reel's height over one symbol cell.
    pub cell_div: f32,
    pub close: Rect,
    pub stats: Rect,
    pub notes: Rect,
    pub pity: Rect,
    pub bar: Rect,
    pub summon1: Rect,
    pub summon10: Rect,
    pub rodds: Rect,
    pub reel: [Rect; 3],
    /// The drum's front, drawn over the reels.
    pub over: Rect,
    pub art: &'static str,
    pub over_art: &'static str,
    /// The stats lines' font sizes.
    pub notes_px: f32,
    pub pity_px: f32,
    /// Shrink a stats line to its box when it is wider.
    pub fit: bool,
}

pub static ZENY: Layout = Layout {
    w: 720.0,
    h: 480.0,
    scale: 0.4688,
    cell_div: 1.7,
    close: r(584.0, 24.0, 642.0, 84.0),
    stats: r(49.0, 21.0, 226.0, 79.0),
    notes: r(83.0, 32.0, 217.0, 49.0),
    pity: r(57.0, 50.0, 217.0, 63.0),
    bar: r(69.0, 65.0, 205.0, 74.0),
    summon1: r(136.0, 359.0, 329.0, 415.0),
    summon10: r(392.0, 359.0, 586.0, 415.0),
    rodds: r(295.0, 423.0, 426.0, 452.0),
    reel: [r(228.0, 213.0, 299.0, 305.0), r(320.0, 213.0, 400.0, 305.0), r(421.0, 213.0, 492.0, 305.0)],
    over: r(228.0, 213.0, 492.0, 304.0),
    art: "machine.png",
    over_art: "machine_over.png",
    notes_px: 17.0,
    pity_px: 14.5,
    fit: false,
};

pub static MVP: Layout = Layout {
    w: 900.0,
    h: 372.0,
    scale: 0.4615,
    cell_div: 1.45,
    close: r(755.0, 30.0, 805.0, 81.0),
    stats: r(155.0, 14.0, 325.0, 67.0),
    notes: r(196.0, 21.0, 314.0, 41.0),
    pity: r(172.0, 41.0, 305.0, 54.0),
    bar: r(172.0, 54.0, 305.0, 63.0),
    summon1: r(259.0, 282.0, 418.0, 330.0),
    summon10: r(477.0, 282.0, 641.0, 330.0),
    rodds: r(383.0, 332.0, 516.0, 360.0),
    reel: [r(323.0, 156.0, 392.0, 241.0), r(414.0, 156.0, 487.0, 241.0), r(510.0, 156.0, 582.0, 241.0)],
    over: r(323.0, 156.0, 582.0, 241.0),
    art: "mvp_machine.png",
    over_art: "mvp_over.png",
    notes_px: 17.0,
    pity_px: 13.0,
    fit: true,
};

pub fn layout(art: Art) -> &'static Layout {
    match art {
        Art::Zeny => &ZENY,
        Art::Mvp => &MVP,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zeny_rects() {
        let z = layout(Art::Zeny);
        assert_eq!((z.w, z.h), (720.0, 480.0));
        assert_eq!(z.summon1, r(136.0, 359.0, 329.0, 415.0));
        assert_eq!(z.summon10, r(392.0, 359.0, 586.0, 415.0));
        assert_eq!(z.reel[0], r(228.0, 213.0, 299.0, 305.0));
        assert_eq!(z.close, r(584.0, 24.0, 642.0, 84.0));
        assert_eq!((z.cell_div, z.notes_px, z.pity_px, z.fit), (1.7, 17.0, 14.5, false));
    }

    #[test]
    fn mvp_rects_differ() {
        let (z, m) = (layout(Art::Zeny), layout(Art::Mvp));
        assert!(!std::ptr::eq(z, m));
        assert_eq!((m.w, m.h), (900.0, 372.0));
        assert_eq!(m.summon1, r(259.0, 282.0, 418.0, 330.0));
        assert_ne!(m.summon1, z.summon1);
        assert_eq!(m.reel[2], r(510.0, 156.0, 582.0, 241.0));
        assert_eq!(m.over, r(323.0, 156.0, 582.0, 241.0));
        assert_eq!((m.cell_div, m.pity_px, m.fit), (1.45, 13.0, true));
    }

    #[test]
    fn art_names() {
        assert_eq!((ZENY.art, ZENY.over_art, MVP.art, MVP.over_art), ("machine.png", "machine_over.png", "mvp_machine.png", "mvp_over.png"));
        assert_eq!((PNG_POPUP, PNG_SYM[8], PNG_FX[3]), ("popup.png", "gacha_sym8.png", "fx_rays.png"));
        assert_eq!(DIR, "vigrid\\gacha\\");
    }

    #[test]
    fn popup_and_rewards() {
        assert_eq!((POPUP_W, POPUP_H), (620.0, 413.0));
        assert_eq!(POK, r(233.0, 312.0, 387.0, 350.0));
        assert_eq!((REWARDS_W, REWARDS_H), (760.0, 507.0));
        assert_eq!(RCLOSE, r(702.0, 4.0, 753.0, 55.0));
        assert_eq!(GRID, r(87.0, 223.0, 672.0, 434.0));
        assert_eq!(TABGOLD, r(94.0, 170.0, 181.0, 206.0));
        assert_eq!(TAB_PITCH, 97.08);
        assert_eq!(FRAME_PX, [44.0, 72.0]);
    }
}
