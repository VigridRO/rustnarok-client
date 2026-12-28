//! The graphics settings, and the option images the Game Settings and Shortcut Settings windows share.

use std::path::{Path, PathBuf};

use rustnarok_client::grf::Grf;
use rustnarok_client::text::DEFAULT as DEFAULT_FONT;

use crate::UI;
use crate::render::{Gpu, Texture};

/// The Game Settings tabs' and pages' edge.
const OUTLINE: [u8; 4] = [0xCE, 0xCE, 0xCE, 0xFF];
/// The sizes the Extras' UI scale can be set to, the smallest interface first: the rows of the 4:3 screen the
/// interface is as large as on, 1920×1440 down to the classic 1024×768 (`crate::canvas`).
pub const UI_SIZES: [u16; 6] = [1440, 1200, 1050, 960, 864, 768];

/// The UI size `by` steps after `rows` (a bigger interface is a step up), stopping at the ends.
pub fn ui_size_stepped(rows: u16, by: isize) -> u16 {
    let last = UI_SIZES.len() - 1;
    let index = UI_SIZES.iter().position(|&size| size == rows).unwrap_or(last);
    UI_SIZES[(index as isize + by).clamp(0, last as isize) as usize]
}

/// Real-time HD graphics modes (`GraphicsSettings::hd_mode`): `0` = Classic, `1` = Crisp HD, `2` = Smooth HD.
pub const HD_MODES: [&str; 3] = ["Classic", "Crisp HD", "Smooth HD"];

/// Steps `hd_mode` by `by` wrapping across `HD_MODES`.
pub fn hd_mode_stepped(mode: u8, by: isize) -> u8 {
    (isize::from(mode.min(2)) + by).rem_euclid(HD_MODES.len() as isize) as u8
}

/// How strong the casting effects are (`cast_fx`), in percent, and what the settings call it.
pub const VFX_LEVELS: [(u8, &str); 4] = [(0, "Off"), (40, "Low"), (70, "Medium"), (100, "Full")];

/// The casting effects' next level down or up from `level`, stopping at the ends.
pub fn vfx_stepped(level: u8, by: isize) -> u8 {
    let at = VFX_LEVELS.iter().position(|&(each, _)| each >= level).unwrap_or(VFX_LEVELS.len() - 1);
    VFX_LEVELS[at.saturating_add_signed(by).min(VFX_LEVELS.len() - 1)].0
}

pub fn vfx_label(level: u8) -> &'static str {
    VFX_LEVELS.iter().find(|&&(each, _)| each == level).map_or("", |&(_, label)| label)
}

#[derive(Clone, Debug, PartialEq)]
pub struct GraphicsSettings {
    pub effects_on: bool,
    /// The max-level aura in full (`/aura`), else simplified; and none at all (`/aura2`).
    pub aura: bool,
    pub aura_off: bool,
    pub quake: bool,
    /// /mineffect: lighter effects.
    pub min_effect: bool,
    /// Full screen (the Graphics page's screen mode).
    pub fullscreen: bool,
    /// The window opens maximised whichever way it was left (the Graphics page's Start maximized; `window_place`).
    pub start_maximized: bool,
    /// /fog: the map's depth fog.
    pub fog: bool,
    /// /mable: Spirit Marble's spirits drawn.
    pub mable: bool,
    /// The game's extended damage numbers (on at first): a million and up in thousands with K, a
    /// hundred million and up in millions with M; off, numbers stop at 999,999.
    pub extended_damage: bool,
    /// The game's Quick Slots (Control tab, on at first): the quick slot window shows.
    pub quick_slot: bool,
    /// This client's extras, none of them in the game and all off at first (the Extras tab): a monster's HP on its
    /// bar, its level after its name, the camera going out much further, an item's random options in its inventory
    /// name box, the seconds left on a cooling skill's hotkey, the exp bar's hover to a hundredth of a percent, a
    /// kill's base and job exp over where the monster died, the interface growing with the window (`crate::canvas`), and
    /// the frames a second and the map server's round trip in the bottom-right corner (`crate::meter`), W/A/S/D walking
    /// while battle mode's chat line is shut, the wheel picking the attack target, and a ring under that target.
    pub monster_hp: bool,
    pub monster_level: bool,
    pub far_zoom: bool,
    pub item_options: bool,
    pub cooldown_numbers: bool,
    pub exp_hundredths: bool,
    pub kill_exp: bool,
    pub ui_scale: bool,
    pub fps_ping: bool,
    pub wasd_walk: bool,
    pub wheel_target: bool,
    pub target_ring: bool,
    /// Which of the eight sets of navigation arrows lies on the ground (the Navigation window's picker), the first at
    /// first.
    pub navi_icons: u8,
    /// How large the UI scale makes the interface: one of `UI_SIZES`, the classic 768 rows (the largest) at first.
    pub ui_size: u16,
    /// The font the text is drawn in (Extras; `text::choices`), Tahoma at first.
    pub font: String,
    /// The UI skin (Basic's Skin): a folder's name under `Skin`, empty for the basic look (at first).
    pub skin: String,
    /// Real-time 3D HD graphics mode (`0` = Classic, `1` = Crisp HD, `2` = Smooth HD, default `2`).
    pub hd_mode: u8,
    /// The Equipment window's Damage tab: how damage numbers look (`actor::DAMAGE_LOOKS`), and which way they fly.
    pub damage_look: u8,
    pub damage_side: u8,
    /// Vigrid's casting effects: how strong (`VFX_LEVELS`), and without pulses and bursts of light.
    pub vfx_intensity: u8,
    pub reduce_flash: bool,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            effects_on: true,
            aura: true,
            aura_off: false,
            quake: true,
            min_effect: false,
            fullscreen: false,
            start_maximized: false,
            fog: true,
            mable: true,
            extended_damage: true,
            quick_slot: true,
            monster_hp: false,
            monster_level: false,
            far_zoom: false,
            item_options: false,
            cooldown_numbers: false,
            exp_hundredths: false,
            kill_exp: false,
            ui_scale: false,
            fps_ping: false,
            wasd_walk: false,
            wheel_target: false,
            target_ring: false,
            navi_icons: 1,
            ui_size: 768,
            font: DEFAULT_FONT.into(),
            skin: crate::window::GLASS_SKIN.into(),
            hd_mode: 2,
            damage_look: 0,
            damage_side: 0,
            vfx_intensity: 100,
            reduce_flash: false,
        }
    }
}

impl GraphicsSettings {
    /// The rows the canvas is fitted to, with the Extras' UI scale on (`crate::canvas`).
    pub fn ui_rows(&self) -> Option<f32> {
        self.ui_scale.then_some(f32::from(self.ui_size))
    }

    fn path() -> Option<PathBuf> {
        crate::settings_path("graphics")
    }

    pub fn load() -> Self {
        Self::path().map_or_else(Self::default, |path| Self::load_from(&path))
    }

    /// Saved for next time; not by clients driven over the control socket (scenarios) unless given their own folder.
    pub fn save(&self) {
        let own_folder = std::env::var_os("RUSTNAROK_CLIENT_SETTINGS").is_some_and(|folder| !folder.is_empty());
        if let Some(path) = Self::path().filter(|_| own_folder || !crate::control::driven()) {
            self.save_to(&path);
        }
    }

    pub fn load_from(path: &Path) -> Self {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        // The switches, the UI size, the navigation's arrow set and the switches added after those (the damage numbers' the last), then the font's name and the skin's, each on a line
        // of its own. (A file from when a switch followed the size reads as the first set.)
        let mut lines = text.split('\n');
        let (switches, font, skin_line, hd) = (lines.next().unwrap_or(""), lines.next().unwrap_or(""), lines.next(), lines.next().unwrap_or(""));
        let mut words = switches.split_whitespace();
        let mut next = |default: bool| words.next().map_or(default, |value| value != "0");
        Self {
            effects_on: next(true),
            aura: next(true),
            aura_off: next(false),
            quake: next(true),
            min_effect: next(false),
            fullscreen: next(false),
            fog: next(true),
            mable: next(true),
            monster_hp: next(false),
            monster_level: next(false),
            far_zoom: next(false),
            item_options: next(false),
            cooldown_numbers: next(false),
            extended_damage: next(true),
            quick_slot: next(true),
            exp_hundredths: next(false),
            kill_exp: next(false),
            ui_scale: next(false),
            ui_size: words.next().and_then(|rows| rows.parse().ok()).filter(|rows| UI_SIZES.contains(rows)).unwrap_or(768),
            navi_icons: words.next().and_then(|set| set.parse().ok()).filter(|set| (1..=8).contains(set)).unwrap_or(1),
            fps_ping: words.next().is_some_and(|value| value != "0"),
            wasd_walk: words.next().is_some_and(|value| value != "0"),
            wheel_target: words.next().is_some_and(|value| value != "0"),
            target_ring: words.next().is_some_and(|value| value != "0"),
            start_maximized: words.next().is_some_and(|value| value != "0"),
            damage_look: words.next().and_then(|look| look.parse().ok()).filter(|look| (0..4).contains(look)).unwrap_or(0),
            damage_side: words.next().and_then(|side| side.parse().ok()).filter(|side| (0..4).contains(side)).unwrap_or(0),
            vfx_intensity: words.next().and_then(|level| level.parse().ok()).filter(|level| VFX_LEVELS.iter().any(|(each, _)| each == level)).unwrap_or(100),
            reduce_flash: words.next().is_some_and(|value| value != "0"),
            font: Some(font.trim()).filter(|font| !font.is_empty()).unwrap_or(DEFAULT_FONT).to_owned(),
            skin: skin_line.map_or_else(|| crate::window::GLASS_SKIN.to_owned(), |skin| skin.trim_end_matches('\r').to_owned()),
            hd_mode: hd.trim().parse::<u8>().ok().filter(|&m| m < HD_MODES.len() as u8).unwrap_or(2),
        }
    }

    pub fn save_to(&self, path: &Path) {
        let text = [
            self.effects_on,
            self.aura,
            self.aura_off,
            self.quake,
            self.min_effect,
            self.fullscreen,
            self.fog,
            self.mable,
            self.monster_hp,
            self.monster_level,
            self.far_zoom,
            self.item_options,
            self.cooldown_numbers,
            self.extended_damage,
            self.quick_slot,
            self.exp_hundredths,
            self.kill_exp,
            self.ui_scale,
        ]
        .map(|on| if on { "1" } else { "0" })
        .join(" ")
            + " "
            + &self.ui_size.to_string()
            + " "
            + &self.navi_icons.to_string()
            + &[self.fps_ping, self.wasd_walk, self.wheel_target, self.target_ring, self.start_maximized].map(|on| if on { " 1" } else { " 0" }).concat()
            + &format!(" {} {} {} {}", self.damage_look, self.damage_side, self.vfx_intensity, u8::from(self.reduce_flash))
            + "\n"
            + &self.font
            + "\n"
            + &self.skin
            + "\n"
            + &self.hd_mode.to_string();
        let _ = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(path, text));
    }
}

pub struct Assets {
    pub check: [Texture; 2],
    pub arrows: [Texture; 2],
    pub track: Texture,
    /// The thumb's left end, middle and right end.
    pub thumb: [Texture; 3],
    /// The Game Settings tabs' and pages' #CECECE edge.
    pub outline: Texture,
}

impl Assets {
    pub fn load(gpu: &Gpu, grf: &Grf) -> Self {
        let image = |name: &str| gpu.load_texture(grf, &format!("{UI}{name}.bmp"), false);
        Self {
            check: ["checkbox_0", "checkbox_1"].map(image),
            arrows: ["scroll1left", "scroll1right"].map(image),
            track: image("scroll1mid"),
            thumb: ["scroll1bar_left", "scroll1bar_mid", "scroll1bar_right"].map(image),
            outline: gpu.solid(OUTLINE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_settings(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("rustnarok-options-{}-{name}.txt", std::process::id()))
    }

    #[test]
    fn graphics_settings_round_trip() {
        let path = temp_settings("graphics");
        let _ = std::fs::remove_file(&path);
        let settings = GraphicsSettings {
            effects_on: false,
            aura: false,
            aura_off: true,
            quake: false,
            min_effect: true,
            fullscreen: true,
            start_maximized: true,
            fog: false,
            mable: false,
            monster_hp: true,
            monster_level: true,
            far_zoom: true,
            item_options: true,
            cooldown_numbers: true,
            extended_damage: false,
            quick_slot: false,
            exp_hundredths: true,
            kill_exp: true,
            ui_scale: true,
            fps_ping: true,
            wasd_walk: true,
            wheel_target: true,
            target_ring: true,
            navi_icons: 5,
            ui_size: 960,
            font: "MS Gothic (Japan)".into(),
            skin: "Blue sky".into(),
            hd_mode: 1,
            damage_look: 2,
            damage_side: 3,
            vfx_intensity: 40,
            reduce_flash: true,
        };
        settings.save_to(&path);
        assert_eq!(GraphicsSettings::load_from(&path), settings);
        // Explicit Classic skin ("") round-trips without reverting to Glass.
        let classic = GraphicsSettings { skin: String::new(), ..GraphicsSettings::default() };
        classic.save_to(&path);
        assert_eq!(GraphicsSettings::load_from(&path).skin, "");
        // An older file with only the effects switch keeps the aura's and quake's defaults.
        std::fs::write(&path, "0").unwrap();
        assert_eq!(GraphicsSettings::load_from(&path), GraphicsSettings { effects_on: false, ..GraphicsSettings::default() });
        // A file from before the font choice draws in Tahoma.
        std::fs::write(&path, "1 1 0 1 0 0 1 1 1 0 0 0 0 1 1").unwrap();
        assert_eq!(GraphicsSettings::load_from(&path), GraphicsSettings { monster_hp: true, ..GraphicsSettings::default() });
        // One from before the UI size (the switch alone) keeps the classic 768 rows; a size not on the list does too.
        std::fs::write(&path, "1 1 0 1 0 0 1 1 0 0 0 0 0 1 1 0 0 1\nTahoma").unwrap();
        assert_eq!(GraphicsSettings::load_from(&path), GraphicsSettings { ui_scale: true, ..GraphicsSettings::default() });
        std::fs::write(&path, "1 1 0 1 0 0 1 1 0 0 0 0 0 1 1 0 0 1 900\nTahoma").unwrap();
        assert_eq!(GraphicsSettings::load_from(&path).ui_size, 768);
        // One from when a switch followed the size: the first arrow set.
        std::fs::write(&path, "1 1 0 1 0 0 1 1 0 0 0 0 0 1 1 0 0 1 960 1\nTahoma").unwrap();
        assert_eq!(GraphicsSettings::load_from(&path), GraphicsSettings { ui_scale: true, ui_size: 960, ..GraphicsSettings::default() });
        // FPS and ping come after the arrow set: off in a file from before them, on with a 1 there.
        std::fs::write(&path, "1 1 0 1 0 0 1 1 0 0 0 0 0 1 1 0 0 0 768 5\nTahoma").unwrap();
        assert!(!GraphicsSettings::load_from(&path).fps_ping);
        std::fs::write(&path, "1 1 0 1 0 0 1 1 0 0 0 0 0 1 1 0 0 0 768 5 1\nTahoma").unwrap();
        assert_eq!(GraphicsSettings::load_from(&path), GraphicsSettings { navi_icons: 5, fps_ping: true, ..GraphicsSettings::default() });
        // WASD walking, the wheel's target and the target ring follow it, off in a file from before them.
        std::fs::write(&path, "1 1 0 1 0 0 1 1 0 0 0 0 0 1 1 0 0 0 768 5 1 0 1 1\nTahoma").unwrap();
        assert_eq!(
            GraphicsSettings::load_from(&path),
            GraphicsSettings { navi_icons: 5, fps_ping: true, wheel_target: true, target_ring: true, ..GraphicsSettings::default() }
        );
        // The casting effects are full in a file from before them, or with a level that isn't one.
        std::fs::write(&path, "1 1 0 1 0 0 1 1 0 0 0 0 0 1 1 0 0 0 768 1 0 0 0 0 0 0 0 55 1\nTahoma").unwrap();
        assert_eq!(GraphicsSettings::load_from(&path), GraphicsSettings { reduce_flash: true, ..GraphicsSettings::default() });
        assert_eq!([(100, 1), (100, -1), (40, -1), (0, -1)].map(|(level, by)| vfx_stepped(level, by)), [100, 70, 0, 0]);
        // Start maximized follows them, off in a file from before it.
        std::fs::write(&path, "1 1 0 1 0 0 1 1 0 0 0 0 0 1 1 0 0 0 768 1 0 0 0 0 1\nTahoma").unwrap();
        assert_eq!(GraphicsSettings::load_from(&path), GraphicsSettings { start_maximized: true, ..GraphicsSettings::default() });
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn ui_sizes_step_up_to_the_classic_768_rows_and_stop_at_the_ends() {
        assert_eq!(ui_size_stepped(768, -1), 864);
        assert_eq!(ui_size_stepped(864, 1), 768);
        assert_eq!(ui_size_stepped(768, 1), 768, "the largest interface");
        assert_eq!(ui_size_stepped(1440, -1), 1440, "the smallest");
        assert_eq!(ui_size_stepped(1050, -1), 1200);
        // Off, no rows; on, the size's.
        let on = GraphicsSettings { ui_scale: true, ui_size: 960, ..GraphicsSettings::default() };
        assert_eq!((GraphicsSettings::default().ui_rows(), on.ui_rows()), (None, Some(960.0)));
    }
}
