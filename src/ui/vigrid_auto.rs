//! Vigrid's Auto window: the settings of the server-side auto-play, in nine tabs under Vigrid's banner. Caravan's
//! `UIVigridAutoWnd` and its tab builders; every rule (requests, refresh, parsing, wording) is the core's
//! (`crate::vigrid::auto_*`), and this file only lays it out and draws it.
//!
//! Opened by the Quick bar's Config button and the server's `[vgauto] open` push (`@auto`). Like the Database window
//! it is one list of parts (`vigrid_paint`) built every frame from the session, so drawing, clicks and the test
//! driver's targets agree. A tab is a column of rows (`Row`) that scrolls a row at a time, as Caravan's pages do.
//!
//! ponytail: Caravan lays the window out in the DLL's pixels with a 26 px title bar; here the game's 17 px title bar
//! moves everything up by `SHIFT`. MVP Hunt and Offline say "Coming in the next update", as Caravan's do.

use std::collections::HashMap;

use rustnarok_client::grf::Grf;
use rustnarok_client::lua::ItemInfo;
use rustnarok_client::text::Font;

use crate::render::{Gpu, Texture};
use crate::vigrid::auto_layout::{self as lay, BANNER_H, BANNER_W, BANNER_X, PAD_X, ROW_W, SCROLL_W, TAB_H};
use crate::vigrid::auto_session::{AutoLog, Profiles, RowLocks, Session};
use crate::vigrid::db_client::Io;
use crate::vigrid::text_wrap::wrap_px;
use crate::vigrid::{Bridge, State};
use crate::vigrid_paint::*;
use crate::window::{Chrome, Frame, TITLE_HEIGHT, TitleHit};
use crate::{Layer, UI, inventory};

pub const WIDTH: f32 = lay::W as f32;
/// How far up everything sits from Caravan's places: its title bar is 26 px, the game's 17.
const SHIFT: i32 = lay::BANNER_Y - (TITLE_HEIGHT as i32 + 6);
pub const HEIGHT: f32 = (lay::H - SHIFT) as f32;
const TITLE: &str = "Vigrid Auto";
const CONTENT_W: i32 = lay::W - 2 * PAD_X;
/// The body's rows start here (the body's border and padding).
const ROWS_X: i32 = PAD_X + lay::BODY_PAD_X;

const NAVY: u32 = 0x1F3A7A;
const TAB_TOP: u32 = 0xEDF2FB;
const MESSAGE_FILL: u32 = 0xFBE9E8;
const MESSAGE_TEXT: u32 = 0xA03A37;
const CROSSHAIR: u32 = 0xC8413C;
/// The colours only this window draws with, besides `vigrid_paint::SHARED`.
const OWN_COLORS: [u32; 5] = [NAVY, TAB_TOP, MESSAGE_FILL, MESSAGE_TEXT, CROSSHAIR];

/// The tabs in Caravan's order, with their icon (an item's; 0 draws the crosshair).
pub const TABS: [(&str, u32); 9] = [
    ("Basic", 601),
    ("Target", 0),
    ("Skill", 1550),
    ("Recovery", 501),
    ("Items", 12016),
    ("Loot", 7444),
    ("Sell & Store", 603),
    ("MVP Hunt", 12214),
    ("Offline", 19739),
];
// ponytail: Caravan's 24 px icons and 7 / 5 / 8 px padding, with labels it shrinks until they fit; the game's one
// font doesn't shrink, so the icons and padding do.
const TAB_ICON: i32 = 20;
const TAB_PAD_LEFT: i32 = 5;
const TAB_ICON_GAP: i32 = 4;
const TAB_PAD_RIGHT: i32 = 5;
const TAB_SPARE: i32 = 14;
const TAB_GAP: i32 = 2;
const TAB_DROP: i32 = 3;
const BANNER: &str = "data\\texture\\유저인터페이스\\vigrid\\banner.png";
const COMING: &str = "Coming in the next update";

/// What a click in the window does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Title(TitleHit),
    Tab(usize),
    Window,
}

impl Hit {
    /// Its name among the test driver's targets.
    fn name(self) -> Option<String> {
        Some(match self {
            Self::Title(TitleHit::Close) => "vigrid_auto_close".into(),
            Self::Tab(i) => format!("vigrid_auto_tab_{i}"),
            Self::Title(_) | Self::Window => return None,
        })
    }
}

/// How a row draws in `[x, y, w, h]` (window px).
type PaintRow<'a> = Box<dyn Fn(&mut Parts<Hit>, [i32; 4]) + 'a>;

/// One row of a tab: its height, the room after it, and how it draws.
struct Row<'a> {
    h: i32,
    space: i32,
    paint: PaintRow<'a>,
}

impl<'a> Row<'a> {
    fn new(h: i32, space: i32, paint: impl Fn(&mut Parts<Hit>, [i32; 4]) + 'a) -> Self {
        Self { h, space, paint: Box::new(paint) }
    }
}

/// A grey hint across the row's width, wrapped.
fn hint_row<'a>(font: &Font, text: String) -> Row<'a> {
    let lines = wrap_px(&text, ROW_W, &|piece| font.width(piece).ceil() as i32);
    let h = lines.len().max(1) as i32 * SMALL_H;
    Row::new(h, lay::SPACING, move |p, [x, y, ..]| {
        for (i, line) in lines.iter().enumerate() {
            p.text(x, y + i as i32 * SMALL_H, line, HINT);
        }
    })
}

/// Where the tabs go across `total`: Caravan's `vg_main_tab_layout` (label widths plus the icon and padding, what's
/// left shared out up to 14 px each). Too little room shrinks every tab alike, in proportion.
fn tab_slots(label_widths: &[i32], total: i32) -> Vec<[i32; 2]> {
    let n = label_widths.len() as f64;
    let fixed = TAB_PAD_LEFT + TAB_ICON + TAB_ICON_GAP + TAB_PAD_RIGHT;
    let need: f64 = label_widths.iter().map(|&w| f64::from(fixed + w)).sum();
    let room = f64::from(total) - f64::from(TAB_GAP) * (n - 1.0);
    let (extra, scale) = if need <= room { ((room - need) / n, 1.0) } else { (0.0, room / need) };
    let mut x = 0.0_f64;
    label_widths
        .iter()
        .map(|&label| {
            let tw = (f64::from(fixed + label) * scale + extra.min(f64::from(TAB_SPARE))).max(40.0);
            let slot = [x.round() as i32, (x + tw).round() as i32 - x.round() as i32];
            x += tw + f64::from(TAB_GAP);
            slot
        })
        .collect()
}

pub struct Window {
    pub frame: Frame,
    pub session: Session,
    pub profiles: Profiles,
    pub log: AutoLog,
    pub locks: RowLocks,
    pub tab: usize,
    /// Each tab's first row shown.
    first: [usize; 9],
    log_epoch: u64,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            frame: Frame::new([140.0, 40.0], WIDTH),
            session: Session::default(),
            profiles: Profiles::default(),
            log: AutoLog::default(),
            locks: RowLocks::default(),
            tab: 0,
            first: [0; 9],
            log_epoch: 0,
        }
    }
}

impl Window {
    pub fn open(&mut self) {
        self.frame.open = true;
        self.frame.minimized = false;
    }

    pub fn close(&mut self) {
        self.frame.open = false;
    }

    /// The Quick bar's Config: closes an open window, else opens it.
    pub fn toggle(&mut self) {
        if self.frame.open { self.close() } else { self.open() }
    }

    pub fn covers(&self, cursor: [f32; 2]) -> bool {
        self.frame.local(cursor, HEIGHT).is_some()
    }

    /// A reply from the bridge that the Database didn't take: `[vgauto] open` opens the window, the Profiles' own go
    /// to them, the rest to the session.
    pub fn heard(&mut self, reply: &crate::vigrid::Reply, io: &mut dyn Io) {
        if reply.req_id == 0 && reply.lines.iter().any(|line| line == "[vgauto] open") {
            self.open();
        }
        if self.profiles.owns(reply.req_id) {
            self.profiles.on_reply(reply, &mut self.session, &mut self.log, io);
        } else {
            self.session.on_reply(reply, io.now());
        }
    }

    /// Every tick, after the replies: the session's refresh while open, the Profiles, the Log, what the shown tab
    /// reads.
    pub fn tick(&mut self, ready: bool, io: &mut dyn Io) {
        self.session.on_bridge_state(ready);
        self.session.tick(self.frame.open, io);
        if self.session.take_close_request() {
            self.close();
        }
        if self.session.epoch() != self.log_epoch {
            self.log_epoch = self.session.epoch();
            self.locks.clear();
        }
        self.profiles.tick(&self.session, io);
        self.log.observe(&self.session);
        let session = &self.session;
        let now = io.now();
        self.locks.release(|id| session.get_waiting(id), now);
    }

    fn layout(&self, state: State) -> lay::Layout {
        lay::layout(!self.session.banner().is_empty(), lay::connection_text(state).is_some())
    }

    /// The rows of the shown tab.
    fn rows<'a>(&'a self, font: &Font) -> Vec<Row<'a>> {
        vec![hint_row(font, COMING.into())]
    }

    /// The page's room: from the body's top padding to its bottom padding.
    fn page(layout: &lay::Layout) -> [i32; 2] {
        let top = layout.body_y - SHIFT + lay::BODY_PAD_Y;
        [top, layout.body_bottom - SHIFT - lay::BODY_PAD_Y - top]
    }

    /// Every part, in window px, in drawing order.
    fn parts(&self, font: &Font, state: State, pointer: [f32; 2]) -> Vec<Part<Hit>> {
        let mut p = Parts::new(font, pointer);
        let y = |dll: i32| dll - SHIFT;
        // The window's own background under the client's title bar.
        let top = TITLE_HEIGHT as i32;
        p.framed([0, top - 1, lay::W, HEIGHT as i32 - top + 1], WINDOW_BG, BORDER);
        // The banner art 1:1 inside its border (a grey box when the GRF has none).
        p.fill(BANNER_X - 1, y(lay::BANNER_Y) - 1, BANNER_W + 2, BANNER_H + 2, BORDER);
        p.image([BANNER_X, y(lay::BANNER_Y), BANNER_W, BANNER_H], BANNER.into());
        let layout = self.layout(state);
        if !self.session.banner().is_empty() {
            let rect = [PAD_X, y(layout.strip_y), CONTENT_W, lay::strip_h()];
            p.framed(rect, MESSAGE_FILL, DANGER);
            let text = p.fit(self.session.banner(), CONTENT_W - 24);
            p.text(PAD_X + 12, y(layout.strip_y) + (lay::strip_h() - SMALL_H) / 2 + 1, &text, MESSAGE_TEXT);
        }
        if let Some(text) = lay::connection_text(state) {
            p.text(PAD_X, y(layout.line_y), text, DANGER);
        }
        // The body: white with the border, the tabs on its top edge.
        let body_y = y(layout.body_y);
        p.framed([PAD_X, body_y, CONTENT_W, layout.body_bottom - layout.body_y], PANEL, BORDER);
        self.tabs(&mut p, y(layout.tab_y));
        let [page_top, page_h] = Self::page(&layout);
        let rows = self.rows(font);
        let heights: Vec<i32> = rows.iter().map(|row| row.h + row.space).collect();
        let first = self.first[self.tab];
        let laid = lay::layout_rows(&heights, &heights, &vec![0; rows.len()], &vec![true; rows.len()], first, page_h);
        for (row, &at) in rows.iter().zip(&laid.y) {
            if at >= 0 {
                (row.paint)(&mut p, [ROWS_X, page_top + at, ROW_W, row.h]);
            }
        }
        if laid.max_first > 0 {
            let shown = laid.y.iter().filter(|&&at| at >= 0).count().max(1);
            p.scroll_bar(ROWS_X + ROW_W, page_top, SCROLL_W, page_h, first.min(laid.max_first), shown, laid.max_first + shown);
        }
        p.parts
    }

    fn tabs(&self, p: &mut Parts<Hit>, tab_y: i32) {
        let labels: Vec<i32> = TABS.iter().map(|(label, _)| p.bold_width(label)).collect();
        for (i, ([x, w], (label, icon))) in tab_slots(&labels, CONTENT_W).into_iter().zip(TABS).enumerate() {
            let (x, selected) = (PAD_X + x, i == self.tab);
            let face = if selected { 0 } else { TAB_DROP };
            let rect = [x, tab_y + face, w, TAB_H - face + 1];
            if selected {
                p.fill(x, tab_y, w, TAB_H + 1, PANEL);
                p.fill(x, tab_y, w, 3, ACCENT);
                p.fill(x, tab_y, 1, TAB_H, BORDER);
                p.fill(x + w - 1, tab_y, 1, TAB_H, BORDER);
            } else {
                p.framed([x, tab_y + face, w, TAB_H - face], if p.hovered(rect) { TAB_TOP } else { TAB_BOTTOM }, BORDER);
                p.hit(rect, Hit::Tab(i), None);
            }
            let content = TAB_PAD_LEFT + TAB_ICON + TAB_ICON_GAP + labels[i] + TAB_PAD_RIGHT;
            let icon_x = x + TAB_PAD_LEFT + ((w - content) / 2).max(0);
            let icon_y = tab_y + (face + TAB_H) / 2 - TAB_ICON / 2;
            if icon == 0 {
                crosshair(p, icon_x + TAB_ICON / 2, icon_y + TAB_ICON / 2);
            } else {
                p.icon(icon_x, icon_y, TAB_ICON, icon);
            }
            let label_x = icon_x + TAB_ICON + TAB_ICON_GAP;
            let shown = p.fit(label, x + w - label_x - 1);
            p.bold(label_x, tab_y + (face + TAB_H) / 2 - SMALL_H / 2, &shown, if selected { NAVY } else { TEXT });
        }
    }

    pub fn hit(&self, cursor: [f32; 2], font: &Font, state: State) -> Option<Hit> {
        let local = self.frame.local(cursor, HEIGHT)?;
        if let Some(hit) = self.frame.title_hit(local) {
            return Some(Hit::Title(hit));
        }
        if self.frame.minimized {
            return Some(Hit::Window);
        }
        Some(hit_at(&self.parts(font, state, local), local).unwrap_or(Hit::Window))
    }

    /// The hover text under the pointer, if any.
    pub fn tip_at(&self, cursor: [f32; 2], font: &Font, state: State) -> Option<String> {
        let local = self.frame.local(cursor, HEIGHT).filter(|_| !self.frame.minimized)?;
        tip_at(self.parts(font, state, local), local)
    }

    /// A click on `hit`.
    pub fn click(&mut self, hit: Hit, _io: &mut dyn Io) {
        match hit {
            Hit::Title(TitleHit::Close) => self.close(),
            Hit::Title(title) => self.frame.click_title(title),
            Hit::Tab(tab) => self.tab = tab,
            Hit::Window => {}
        }
    }

    /// The wheel over the window: the body scrolls a row a notch.
    pub fn wheel(&mut self, cursor: [f32; 2], rows: i32, font: &Font, state: State) {
        if self.frame.local(cursor, HEIGHT).is_none() || self.frame.minimized {
            return;
        }
        let layout = self.layout(state);
        let [_, page_h] = Self::page(&layout);
        let rows_now = self.rows(font);
        let heights: Vec<i32> = rows_now.iter().map(|row| row.h + row.space).collect();
        let max = lay::layout_rows(&heights, &heights, &vec![0; heights.len()], &vec![true; heights.len()], 0, page_h).max_first;
        drop(rows_now);
        let first = &mut self.first[self.tab];
        *first = (*first as i32 + rows).clamp(0, max as i32) as usize;
    }

    /// The icons the window shows now (GRF paths), so they're loaded before it's drawn.
    pub fn icon_paths(&self, font: &Font, items: &HashMap<u32, ItemInfo>, state: State) -> Vec<String> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        self.parts(font, state, [-1.0; 2])
            .into_iter()
            .filter_map(|part| match part.look {
                Some(Look::Icon(item)) => items.get(&item).map(|info| inventory::icon_path(info, true)),
                Some(Look::Image(path)) => Some(path),
                _ => None,
            })
            .collect()
    }

    /// The click targets, for the test driver: (name, [x, y, width, height] on screen).
    pub fn targets(&self, font: &Font, state: State) -> Vec<(String, [f32; 4])> {
        if !self.frame.open || self.frame.minimized {
            return Vec::new();
        }
        let [x0, y0] = self.frame.position;
        let close = self.frame.close_button();
        let mut targets = vec![("vigrid_auto_close".to_owned(), [x0 + close[0], y0 + close[1], 11.0, 11.0])];
        for part in self.parts(font, state, [-1.0; 2]) {
            if let Some(name) = part.hit.and_then(Hit::name) {
                let [x, y, w, h] = part.rect;
                targets.push((name, [x0 + x as f32, y0 + y as f32, w as f32, h as f32]));
            }
        }
        targets
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(
        &self,
        layer: &mut Layer<'a>,
        chrome: &'a Chrome,
        assets: &'a Assets,
        icons: &'a HashMap<String, Option<Texture>>,
        items: &HashMap<u32, ItemInfo>,
        font: &Font,
        state: State,
        pointer: [f32; 2],
    ) {
        if !self.frame.open {
            return;
        }
        title_bar(layer, &self.frame, WIDTH, TITLE, chrome, &assets.colors, assets.badge.as_ref(), pointer);
        if self.frame.minimized {
            return;
        }
        let [x0, y0] = self.frame.position;
        let parts = self.parts(font, state, [pointer[0] - x0, pointer[1] - y0]);
        paint(layer, parts, [x0, y0], &assets.colors, icons, items, |layer| {
            layer.esc(crate::escape::WindowId::VigridAuto);
        });
    }
}

/// The Target tab's icon: a red ring with four arms (Caravan's `vg_crosshair`, square here).
fn crosshair(p: &mut Parts<Hit>, cx: i32, cy: i32) {
    let r = 11;
    p.outline(cx - 7, cy - 7, 14, 14, CROSSHAIR);
    p.fill(cx - r, cy - 1, r - 3, 2, CROSSHAIR);
    p.fill(cx + 3, cy - 1, r - 3, 2, CROSSHAIR);
    p.fill(cx - 1, cy - r, 2, r - 3, CROSSHAIR);
    p.fill(cx - 1, cy + 3, 2, r - 3, CROSSHAIR);
    p.fill(cx - 1, cy - 1, 2, 2, CROSSHAIR);
}

/// The bridge's state as the window shows it (no bridge: retrying).
pub fn bridge_state(bridge: Option<&Bridge>) -> State {
    bridge.map_or(State::Connecting, Bridge::state)
}

pub struct Assets {
    colors: HashMap<u32, Texture>,
    /// The title bar's badge, if the GRF has it.
    badge: Option<Texture>,
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let colors = colors(gpu, &[&SHARED[..], &OWN_COLORS[..]].concat());
        let badge = gpu.try_load_texture(grf, &format!("{UI}vigrid\\db_badge.png"), true).ok();
        Self { colors, badge }
    }
}

/// What the test driver's `state` says about the window.
pub fn state(window: &Window) -> serde_json::Value {
    let session = &window.session;
    serde_json::json!({
        "open": window.frame.open,
        "tab": TABS[window.tab].0,
        "connected": session.connected(),
        "banner": session.banner(),
        "status": session.model.status_line(),
        "kv": session.model.kv,
        "log": window.log.entries().iter().map(|entry| format!("{} {}|{}", entry.when, entry.text, entry.mob)).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_fill_the_width() {
        let slots = tab_slots(&[30; 9], CONTENT_W);
        assert_eq!(slots.len(), 9);
        let [x, w] = slots[8];
        assert!(x + w <= CONTENT_W);
        assert!(slots.windows(2).all(|pair| pair[1][0] == pair[0][0] + pair[0][1] + TAB_GAP || pair[1][0] == pair[0][0] + pair[0][1] + TAB_GAP + 1));
    }

    #[test]
    fn colours_are_in_the_palette() {
        let palette = [&SHARED[..], &OWN_COLORS[..]].concat();
        for color in [NAVY, TAB_TOP, MESSAGE_FILL, MESSAGE_TEXT, CROSSHAIR, WINDOW_BG, PANEL, BORDER, TEXT, HINT, DANGER, ACCENT, TAB_BOTTOM] {
            assert!(palette.contains(&color), "{color:06X}");
        }
    }
}
