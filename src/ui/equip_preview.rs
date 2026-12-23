//! The Equip Preview window (Glass): the player's figure on a round stage in headgear and garments picked with the item
//! window's PREVIEW button. Only shown: nothing goes to the server and the player's real look doesn't change.

use rustnarok_client::lua::ItemInfo;
use rustnarok_client::text::Font;

use crate::actor::Look;
use crate::glass::{self, MUTED, TEXT};
use crate::iteminfo::Shown;
use crate::render::Sprite;
use crate::window::{Frame, TitleHit};
use crate::{Layer, contains, offset, screen, shop};

type Rect = [f32; 4];

pub const SIZE: [f32; 2] = [300.0, 372.0];
const STAGE: Rect = [14.0, 46.0, glass::PREVIEW_STAGE[0], glass::PREVIEW_STAGE[1]];
/// Where the figure's feet are: the middle of the stage's ring.
const FEET: [f32; 2] = [150.0, 46.0 + glass::PREVIEW_FEET_Y];
/// Turning left, then right.
const TURN: [Rect; 2] = [[24.0, 148.0, 28.0, 28.0], [248.0, 148.0, 28.0, 28.0]];
/// The eight ways to face, on a ring round this point, and the size of one's dot and place to click.
const DIAL: [f32; 2] = [150.0, 287.0];
const DIAL_RADII: [f32; 2] = [27.0, 9.0];
const DOT: f32 = 8.0;
const FACING_Y: f32 = 303.0;
const FOOT_Y: f32 = 328.0;
const CLEAR: Rect = [196.0, 335.0, 88.0, 25.0];
/// By RO's direction, which goes round from the south by the west.
const FACING: [&str; 8] = ["FRONT", "FRONT LEFT", "LEFT", "BACK LEFT", "BACK", "BACK RIGHT", "RIGHT", "FRONT RIGHT"];

/// Where headgear and garments go: ordinary, then as costumes.
const PLACES: [(&str, [u32; 2]); 4] = [("upper", [0x0100, 0x0400]), ("mid", [0x0200, 0x0800]), ("lower", [0x0001, 0x1000]), ("garment", [0x0004, 0x2000])];

/// A piece tried on: the item, where it goes, and the view it shows as.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub item: u32,
    pub location: u32,
    pub view: u16,
}

impl Piece {
    /// The item as a piece to try on: an identified headgear or garment with a look. Where it goes is the item's own
    /// location, else (a link doesn't say it) what its text gives as its position.
    pub fn of(shown: &Shown, info: &ItemInfo, position: Option<&str>) -> Option<Self> {
        let all = PLACES.iter().fold(0, |all, (_, [own, costume])| all | own | costume);
        let said = || {
            let words = position.unwrap_or_default().to_lowercase();
            PLACES.iter().filter(|(name, _)| words.contains(name)).fold(0, |at, (_, places)| at | places[usize::from(info.costume)])
        };
        let location = if shown.location != 0 { shown.location & all } else { said() };
        let view = u16::try_from(info.class_num).ok()?;
        (shown.identified && view != 0 && location != 0).then_some(Self { item: shown.item, location, view })
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Hit {
    Title(TitleHit),
    /// A turn arrow: true left.
    Turn(bool),
    /// A dot of the dial: that way.
    Face(u8),
    Clear,
    Window,
}

pub struct Window {
    pub frame: Frame,
    /// What's tried on, the latest first.
    pieces: Vec<Piece>,
    /// RO's direction, 0 the front.
    pub direction: u8,
    /// The screen is too narrow for it and the compare window too, so that one doesn't show.
    pub alone: bool,
}

fn dot_at(direction: u8) -> Rect {
    let (sin, cos) = (f32::from(direction) * std::f32::consts::FRAC_PI_4).sin_cos();
    [(DIAL[0] - sin * DIAL_RADII[0] - DOT * 0.5).round(), (DIAL[1] + cos * DIAL_RADII[1] - DOT * 0.5).round(), DOT, DOT]
}

impl Window {
    /// Opens with nothing tried on; `settle` gives it its place.
    pub fn new() -> Self {
        let mut frame = Frame::new([0.0; 2], SIZE[0]);
        frame.open = true;
        Self { frame, pieces: Vec::new(), direction: 0, alone: false }
    }

    /// Goes beside the item window, and the compare window with it: `from` and `to` are the edges of what they take up.
    /// On their left when there is room, else on their right. False when neither side has room.
    pub fn settle(&mut self, [from, to]: [f32; 2], y: f32) -> bool {
        let [across, down] = screen();
        let left = if from >= SIZE[0] { from - SIZE[0] } else { to };
        self.frame.position = [left.min(across - SIZE[0]).max(0.0), y.min(down - SIZE[1]).max(0.0)];
        left + SIZE[0] <= across
    }

    /// Whether it lies over any of a window.
    pub fn covers(&self, [x, y, width, height]: Rect) -> bool {
        let [own_x, own_y] = self.frame.position;
        own_x < x + width && x < own_x + SIZE[0] && own_y < y + height && y < own_y + SIZE[1]
    }

    /// Puts a piece on, in place of what is in its slots, or takes it off again.
    pub fn toggle(&mut self, piece: Piece) {
        let had = self.has(piece.item);
        self.pieces.retain(|other| other.item != piece.item && (had || other.location & piece.location == 0));
        if !had {
            self.pieces.insert(0, piece);
        }
    }

    pub fn has(&self, item: u32) -> bool {
        self.pieces.iter().any(|piece| piece.item == item)
    }

    pub fn items(&self) -> Vec<u32> {
        self.pieces.iter().map(|piece| piece.item).collect()
    }

    /// `base` in the pieces, over what it wears itself (`own`: where, view).
    pub fn look(&self, base: &Look, own: &[(u32, u16)]) -> Look {
        shop::dressed(base, self.pieces.iter().map(|piece| (piece.location, piece.view)), own)
    }

    pub fn feet(&self) -> [f32; 2] {
        self.frame.at(FEET)
    }

    fn controls() -> impl Iterator<Item = (Hit, String, Rect)> {
        let turns = [(Hit::Turn(true), "preview_turn_left".to_owned(), TURN[0]), (Hit::Turn(false), "preview_turn_right".to_owned(), TURN[1])];
        let dots = (0..8).map(|way| (Hit::Face(way), format!("preview_face_{way}"), dot_at(way)));
        turns.into_iter().chain(dots).chain([(Hit::Clear, "preview_clear".to_owned(), CLEAR)])
    }

    pub fn hit(&self, cursor: [f32; 2]) -> Option<Hit> {
        let local = offset(cursor, self.frame.position.map(|value| -value));
        if !contains([0.0; 2], SIZE, local) {
            return None;
        }
        Some(match glass::tech_title_hit(SIZE[0], local) {
            Some(TitleHit::Close) => Hit::Title(TitleHit::Close),
            Some(_) => Hit::Title(TitleHit::Title),
            None => Self::controls().find(|(_, _, [x, y, w, h])| contains([*x, *y], [*w, *h], local)).map_or(Hit::Window, |(hit, ..)| hit),
        })
    }

    /// A click; true when the window closes.
    pub fn click(&mut self, hit: Hit) -> bool {
        match hit {
            Hit::Title(TitleHit::Close) => return true,
            // RO's directions go counterclockwise from south: turning left is one more.
            Hit::Turn(left) => self.direction = (self.direction + if left { 1 } else { 7 }) % 8,
            Hit::Face(way) => self.direction = way,
            Hit::Clear => self.pieces.clear(),
            Hit::Title(_) | Hit::Window => {}
        }
        false
    }

    /// Its buttons on screen, for the test driver.
    pub fn button_boxes(&self) -> Vec<(String, Rect)> {
        let place = |[x, y, w, h]: Rect| {
            let [x, y] = self.frame.at([x, y]);
            [x, y, w, h]
        };
        Self::controls().map(|(_, name, area)| (name, place(area))).collect()
    }

    /// The window, with the figure's sprites (posed by the caller at `feet`) on the stage.
    pub fn draw<'a>(&self, layer: &mut Layer<'a>, glass: &'a glass::Assets, font: &Font, figure: Vec<Sprite<'a>>, pointer: [f32; 2]) {
        const TITLE: &str = "EQUIP PREVIEW";
        let at = |x: f32, y: f32| self.frame.at([x, y]);
        let hit = self.hit(pointer);
        glass.tech.draw_closing_frame(layer, glass, self.frame.position, SIZE, TITLE, font.ui_bold_width(TITLE), pointer);
        glass.item_card.draw_corners(layer, self.frame.position, SIZE);

        layer.sprites.push((&glass.item_card.stage, at(STAGE[0], STAGE[1]), [STAGE[2], STAGE[3]]));
        // Wings and tall hats reach past the stage: cut there.
        let [x, y] = at(STAGE[0] + 1.0, STAGE[1] + 1.0);
        layer.clipped(Some([x, y, STAGE[2] - 2.0, STAGE[3] - 2.0])).sprites.extend(figure);
        layer.clipped(None);
        for (arrow, left) in [true, false].into_iter().enumerate() {
            let [x, y, w, h] = TURN[arrow];
            layer.sprites.push((&glass.item_card.turn[arrow][usize::from(hit == Some(Hit::Turn(left)))], at(x, y), [w, h]));
        }
        for way in 0..8 {
            let [x, y, w, h] = dot_at(way);
            let lit = way == self.direction || hit == Some(Hit::Face(way));
            layer.sprites.push((&glass.item_card.dots[usize::from(lit)], at(x, y), [w, h]));
        }
        let facing = FACING[usize::from(self.direction % 8)];
        let place = glass::centred_text(font, at(STAGE[0], FACING_Y - 1.0), [STAGE[2], font.line_height()], facing, false);
        glass::shadowed(layer, facing.to_owned(), place, MUTED, false);

        layer.sprites.push((&glass.tech.rule_line, at(16.0, FOOT_Y), [SIZE[0] - 32.0, 1.0]));
        let [x, y, w, h] = CLEAR;
        let text_y = y + ((h - font.line_height()) * 0.5).floor();
        let count = self.pieces.len();
        layer.sprites.push((&glass.item_card.dots[usize::from(count > 0)], at(16.0, y + ((h - DOT) * 0.5).floor()), [DOT; 2]));
        let words = format!("{count} {} Previewed", if count == 1 { "Item" } else { "Items" });
        glass::shadowed(layer, words, at(30.0, text_y), if count > 0 { TEXT } else { MUTED }, false);
        glass.tech.btn_secondary[usize::from(count > 0 && hit == Some(Hit::Clear))].draw(layer, at(x, y), [w, h]);
        let icon = &glass.item_card.reset;
        layer.sprites.push((icon, at(x + 15.0, y + ((h - icon.size[1]) * 0.5).floor()), icon.size));
        glass::shadowed(layer, "CLEAR".to_owned(), at(x + 33.0, text_y), if count > 0 { TEXT } else { glass::DISABLED }, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(item: u32, location: u32) -> Piece {
        Piece { item, location, view: item as u16 }
    }

    #[test]
    fn a_piece_takes_its_slots_and_comes_off_again() {
        let mut window = Window::new();
        window.toggle(piece(1, 0x0C00));
        window.toggle(piece(2, 0x2000));
        assert_eq!(window.items(), [2, 1]);
        // One in the first's lower slot takes the whole of it off.
        window.toggle(piece(3, 0x0800));
        assert_eq!(window.items(), [3, 2]);
        let look = window.look(&Look::default(), &[(0x0400, 9)]);
        assert_eq!((look.head_top, look.head_mid, look.robe), (9, 3, 2));
        window.toggle(piece(3, 0x0800));
        assert_eq!((window.items(), window.has(3)), (vec![2], false));
        assert!(!window.click(Hit::Clear) && window.items().is_empty());
    }

    #[test]
    fn knows_where_an_item_goes() {
        let info = ItemInfo { class_num: 77, costume: true, ..Default::default() };
        let mut shown = Shown::of_link(5, 0, [0; 4], false, &std::collections::HashMap::new());
        let at = |shown: &Shown, info: &ItemInfo, position| Piece::of(shown, info, position).map(|piece| piece.location);
        assert_eq!(at(&shown, &info, Some("Upper, Middle")), Some(0x0C00));
        assert_eq!(at(&shown, &ItemInfo { costume: false, ..info.clone() }, Some("Lower")), Some(0x0001));
        assert_eq!((at(&shown, &info, None), at(&shown, &ItemInfo::default(), Some("Upper"))), (None, None));
        shown.location = 0x2000;
        assert_eq!(at(&shown, &info, None), Some(0x2000));
        // A weapon has a look, but not one to try on here.
        shown.location = 0x0002;
        assert_eq!(at(&shown, &info, None), None);
    }

    #[test]
    fn opens_beside_the_item_window_and_turns() {
        let across = screen()[0];
        let mut window = Window::new();
        assert!(window.settle([400.0, 840.0], 50.0));
        assert_eq!(window.frame.position, [100.0, 50.0]);
        assert!(!window.covers([400.0, 50.0, 440.0, 400.0]) && window.covers([399.0, 50.0, 440.0, 400.0]));
        // No room on the left: on the right, when that has it.
        assert!(window.settle([0.0, across - SIZE[0]], 50.0));
        assert_eq!(window.frame.position, [across - SIZE[0], 50.0]);
        assert!(!window.settle([100.0, across - 100.0], 50.0));
        window.settle([400.0, 840.0], 50.0);
        for (name, [x, y, w, h]) in window.button_boxes() {
            let hit = window.hit([x + w * 0.5, y + h * 0.5]).unwrap();
            assert!(!matches!(hit, Hit::Window | Hit::Title(_)), "{name}: {hit:?}");
        }
        window.click(Hit::Turn(false));
        assert_eq!(window.direction, 7);
        window.click(Hit::Turn(true));
        window.click(Hit::Turn(true));
        assert_eq!((window.direction, FACING[1]), (1, "FRONT LEFT"));
        window.click(Hit::Face(4));
        assert_eq!(window.direction, 4);
        assert!(window.click(Hit::Title(TitleHit::Close)));
    }
}
