//! The Gacha's pure helpers: the two machines, their bridge commands, the texts, the info line, the tier classes and
//! every reel-stop effect's numbers. Caravan's `core/ui_model` Gacha part (`ui_gacha_*`, `gacha_open_key`,
//! `ui_hash01`), which mirrors the DLL's `ui_gacha.cpp` and the approved preview (`reel_fx_preview.py`).

/// Which window art (and layout) a machine is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    Zeny,
    Mvp,
}

/// One machine the Gacha window can front. `key` is the bridge verb's machine word ("" none, "mvp").
#[derive(Debug, PartialEq, Eq)]
pub struct Machine {
    pub key: &'static str,
    /// Plural, as shown: "Zeny Notes", "MVP Coins".
    pub currency: &'static str,
    /// The NPC's name.
    pub title: &'static str,
    pub art: Art,
}

/// The first is the default for a push that names none.
pub static MACHINES: [Machine; 2] = [
    Machine { key: "", currency: "Zeny Notes", title: "Gacha Machine", art: Art::Zeny },
    Machine { key: "mvp", currency: "MVP Coins", title: "MVP Card Machine", art: Art::Mvp },
];

pub fn zeny() -> &'static Machine {
    &MACHINES[0]
}

pub fn mvp() -> &'static Machine {
    &MACHINES[1]
}

const GACHA_OPEN: &str = "[vgauto] gacha open";

/// The machine word after "[vgauto] gacha open" ("" for the bare line); None when the line is no open push or names a
/// machine this client doesn't know (`gacha_open_key`).
fn open_key(line: &str) -> Option<&str> {
    let rest = line.strip_prefix(GACHA_OPEN)?;
    if rest.is_empty() {
        return Some("");
    }
    let key = rest.strip_prefix(' ')?;
    MACHINES.iter().any(|machine| !key.is_empty() && key == machine.key).then_some(key)
}

/// A req_id 0 push that opens a machine: the player clicked its NPC (`ui_push_kind` == GachaOpen).
pub fn is_open_push(line: &str) -> bool {
    open_key(line).is_some()
}

/// The machine an open push is for; the Zeny machine for any other line (`ui_gacha_machine`).
pub fn machine(open_line: &str) -> &'static Machine {
    open_key(open_line).and_then(|key| MACHINES.iter().find(|machine| machine.key == key)).unwrap_or(zeny())
}

/// "gacha [<key> ]<verb>".
pub fn cmd(machine: &Machine, verb: &str) -> String {
    if machine.key.is_empty() { format!("gacha {verb}") } else { format!("gacha {} {verb}", machine.key) }
}

/// Can `coins` pay for `n` pulls at `price` each? A price below 1 counts as 1.
pub fn can_pull(coins: i32, price: i32, n: i32) -> bool {
    i64::from(coins) >= i64::from(price.max(1)) * i64::from(n)
}

/// "10 MVP Coins", "1 Zeny Note".
pub fn amount_text(machine: &Machine, n: i32) -> String {
    let name = machine.currency;
    let name = if n == 1 { name.strip_suffix('s').unwrap_or(name) } else { name };
    format!("{n} {name}")
}

/// The rewards panel's header.
pub fn price_line(machine: &Machine, price: i32) -> String {
    format!("{} = 1 pull.  Odds per pull are on each tab.", amount_text(machine, price.max(1)))
}

/// The text for a pull's `gacha pulled err=<n>` ("" for 0).
pub fn error_text(machine: &Machine, err: i32) -> String {
    match err {
        0 => String::new(),
        1 => "The machine is out of order.".into(),
        2 => format!("Stand next to the {} to pull.", machine.title),
        3 => format!("You don't have enough {}.", machine.currency),
        4 => "Your bag is too full or heavy for the prizes. Make room first - nothing was charged.".into(),
        5 => format!("The machine jammed - your {} were returned. Please tell a GM.", machine.currency),
        6 => "Close any open NPC dialog or shop first, then try again.".into(),
        8 => "Prizes from your last pull were waiting - here they are. Pull again when ready.".into(),
        _ => format!("Something went wrong (code {err}). Please tell a GM."),
    }
}

/// The text for a claim's `gacha claimed err=<n>`; err 0 is success even when nothing was left.
pub fn claim_error_text(err: i32) -> String {
    match err {
        0 => String::new(),
        4 => "Your bag is too full for your prizes. Make room - they are safe and wait for you.".into(),
        6 => "Close any open NPC dialog or shop, then reopen the machine.".into(),
        _ => format!("Claiming went wrong (code {err}). Your prizes are safe - please tell a GM."),
    }
}

/// The Gacha Points tooltip.
pub fn pity_tip(machine: &Machine, pity_at: i32) -> String {
    let prize = if machine.key.is_empty() { "costume" } else { "MVP card" };
    format!("Gacha Points: pulls since your last {prize}.\nAt {pity_at} the next pull is a guaranteed {prize}.")
}

/// C's `atoi`: an optional sign and the leading digits, 0 when there are none.
pub fn atoi(text: &str) -> i32 {
    let text = text.trim_start();
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => (-1i64, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let mut value = 0i64;
    for byte in digits.bytes().take_while(u8::is_ascii_digit) {
        value = (value * 10 + i64::from(byte - b'0')).min(i64::from(i32::MAX) + 1);
    }
    (sign * value).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// The integer after " <key>=" in `line`, or `default`.
pub fn kv_int(line: &str, key: &str, default: i32) -> i32 {
    let needle = format!(" {key}=");
    line.find(&needle).map_or(default, |at| atoi(&line[at + needle.len()..]))
}

/// The numbers of a "[vgauto] gacha notes=.. pity=.. pity_at=.. enabled=.. pending=.. price=.." line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Info {
    pub notes: i32,
    pub pity: i32,
    pub pity_at: i32,
    pub enabled: i32,
    pub pending: i32,
    pub price: i32,
}

impl Default for Info {
    fn default() -> Self {
        Self { notes: 0, pity: 0, pity_at: 100, enabled: 1, pending: 0, price: 1 }
    }
}

/// Reads an info line into `info` (missing keys keep their value; pending resets to 0 and price to 1). False, `info`
/// untouched, for any other line.
pub fn parse_info(line: &str, info: &mut Info) -> bool {
    if !line.starts_with("[vgauto] gacha notes=") && !line.starts_with("[vgauto] gacha enabled=") {
        return false;
    }
    let kv = format!(" {}", &line["[vgauto] gacha ".len()..]);
    info.notes = kv_int(&kv, "notes", info.notes);
    info.pity = kv_int(&kv, "pity", info.pity);
    info.pity_at = kv_int(&kv, "pity_at", info.pity_at);
    info.enabled = kv_int(&kv, "enabled", info.enabled);
    info.pending = kv_int(&kv, "pending", 0);
    info.price = kv_int(&kv, "price", 1).max(1);
    true
}

/// How rare a tier is, from its name (the same rule for both machines).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TierClass {
    Common,
    Uncommon,
    Rare,
    VeryRare,
    Quest,
    Costume,
}

pub fn tier_class(name: &str) -> TierClass {
    let has = |word: &str| name.contains(word);
    if has("Costume") {
        TierClass::Costume
    } else if has("Quest") {
        TierClass::Quest
    } else if has("Very") {
        TierClass::VeryRare
    } else if has("Rare") {
        TierClass::Rare
    } else if has("Uncommon") || has("MVP") {
        TierClass::Uncommon
    } else {
        TierClass::Common
    }
}

// ---------------------------------------------------------------- reel-stop effects (the approved preview's numbers)

use std::f32::consts::{PI, TAU};

/// How long after the third reel stops anything is still drawn.
pub const FX_END_S: f32 = 2.5;
/// The jackpot's sparkle rain: this many flares.
pub const FX_RAIN: i32 = 110;

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

/// 0..1 from a small integer hash, for steady pseudo-random spots (the preview's h01).
pub fn hash01(a: i32, b: i32) -> f32 {
    let h = (a as u32).wrapping_mul(374_761_393).wrapping_add((b as u32).wrapping_mul(668_265_263));
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65535.0
}

/// The effect level of a pull, from its best prize's tier name: 0 the plainest .. 4 the jackpot.
pub fn fx_level(machine: &Machine, name: &str) -> i32 {
    let mvp = machine.art == Art::Mvp;
    match tier_class(name) {
        TierClass::Costume => 4,
        TierClass::Quest => 3,
        TierClass::VeryRare => 3 + i32::from(mvp),
        TierClass::Rare => 2 + i32::from(mvp),
        TierClass::Uncommon => 1 + i32::from(mvp),
        TierClass::Common => i32::from(mvp && name.contains("Instance")),
    }
}

/// The pull's light colour (0xRRGGBB) by level: gold, sky blue, blue, purple, red.
pub fn fx_colour(level: i32) -> u32 {
    [0xffcf6a, 0x6fb8ff, 0x4f9dff, 0xc77dff, 0xff5a3c][level.clamp(0, 4) as usize]
}

/// Reel `reel`'s own light: the level's colour, but at level 0 the middle reel glows gold.
pub fn fx_reel_colour(level: i32, reel: usize) -> u32 {
    if level <= 0 && reel == 1 { 0xffe08a } else { fx_colour(level) }
}

/// What a light is tinted: white, gold, or the pull's own colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tint {
    #[default]
    White,
    Gold,
    Tier,
}

/// One soft light sprite: centre, size (px, its full width), alpha 0..1.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Light {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub alpha: f32,
    pub tint: Tint,
}

/// How much bigger a reel's effects are.
pub fn fx_big(level: i32, last: bool) -> f32 {
    1.0 + 0.35 * level as f32 + if last && level >= 3 { 0.6 } else { 0.0 }
}

pub fn bloom_alpha(level: i32, land: f32) -> f32 {
    if !(0.0..0.65).contains(&land) {
        return 0.0;
    }
    (1.0 - land / 0.65).powf(1.5) * (0.20 + 0.05 * level as f32)
}

pub fn bloom_size(level: i32, last: bool, land: f32, w: f32) -> f32 {
    w * (0.8 + 0.6 * clamp01(land / 0.3)) * fx_big(level, last)
}

/// The expanding ring (0.55 s): its radius and alpha, None once gone.
pub fn ring(level: i32, last: bool, land: f32, w: f32) -> Option<(f32, f32)> {
    (0.0..0.55).contains(&land).then(|| (w * (0.25 + 0.9 * (land / 0.55)) * fx_big(level, last), (1.0 - land / 0.55) * 0.7))
}

/// The diagonal shine (levels 2+, and the last reel always), 0.05..0.55 s: how far it swept (0..1) and its alpha.
pub fn shine(level: i32, last: bool, land: f32) -> Option<(f32, f32)> {
    if (level < 2 && !last) || !(land > 0.05 && land < 0.55) {
        return None;
    }
    let u = (land - 0.05) / 0.5;
    Some((u, (u * PI).sin() * 0.55))
}

pub fn burst_count(level: i32, last: bool) -> i32 {
    14 + 5 * level + if last && level >= 3 { 10 } else { 0 }
}

/// Flare `k` of the burst from a reel's centre (cx, cy); None once it died.
pub fn burst(reel: i32, k: i32, level: i32, land: f32, cx: f32, cy: f32, scale: f32) -> Option<Light> {
    let seed = reel * 97 + k * 13 + level * 7;
    let life = 0.85 + 0.6 * hash01(seed, 1);
    let u = land / life;
    if land < 0.0 || u >= 1.0 {
        return None;
    }
    let angle = hash01(seed, 2) * TAU;
    let v0 = (120.0 + 260.0 * hash01(seed, 3)) * scale * (1.0 + 0.25 * level as f32);
    let dist = v0 * (1.0 - (-4.0 * land).exp()) / 4.0;
    let twinkle = 0.65 + 0.35 * (land * 22.0 + seed as f32).sin();
    Some(Light {
        x: cx + angle.cos() * dist,
        y: cy + angle.sin() * dist + 45.0 * scale * land * land,
        alpha: clamp01((1.0 - u).powf(1.2) * twinkle),
        size: (20.0 + 34.0 * hash01(seed, 4)) * (1.0 + 0.18 * level as f32) * scale * 1.4,
        tint: [Tint::White, Tint::Gold, Tint::Tier][(k % 3) as usize],
    })
}

pub fn twinkle_count(level: i32) -> i32 {
    2 + i32::from(level >= 2)
}

/// Twinkle `k` lingering on a stopped reel in `rect` (x0, y0, x1, y1); alpha 0 between flashes.
pub fn twinkle(reel: i32, k: i32, land: f32, rect: [f32; 4], scale: f32) -> Light {
    let per = 0.9 + 0.25 * k as f32;
    let uu = land.max(0.0) / per + hash01(reel * 5 + k, 7);
    let cycle = uu.floor() as i32;
    let lit = ((uu - cycle as f32) * PI).sin();
    let [x0, y0, x1, y1] = rect;
    Light {
        x: x0 + (x1 - x0) * (0.15 + 0.7 * hash01(reel * 11 + k, cycle)),
        y: y0 + (y1 - y0) * (0.2 + 0.6 * hash01(reel * 13 + k + 101, cycle)),
        size: 26.0 * scale * 1.4 * (0.5 + 0.5 * lit),
        alpha: if land < 0.0 { 0.0 } else { lit * lit * 0.9 },
        tint: Tint::White,
    }
}

/// The rays behind the machine (levels 3+) after the third reel: their alpha (0 none).
pub fn rays_alpha(level: i32, land3: f32) -> f32 {
    if level < 3 || land3 <= 0.0 {
        return 0.0;
    }
    let fade = if land3 < 1.6 { 1.0 } else { clamp01(1.0 - (land3 - 1.6) / 0.8) };
    clamp01(land3 / 0.25) * if level >= 4 { 0.9 } else { 0.6 } * fade
}

/// The rays' turn (radians).
pub fn rays_turn(land3: f32) -> f32 {
    land3 * 0.6
}

/// The jackpot (level 4) glow pulse: 1 when the third reel stops, 0 at 0.9 s.
pub fn pulse(level: i32, land3: f32) -> f32 {
    if level < 4 || land3 < 0.0 { 0.0 } else { clamp01(1.0 - land3 / 0.9) }
}

/// Flare `k` of the jackpot's sparkle rain over a `w` x `h` window, while it falls.
pub fn rain(k: i32, land3: f32, w: f32, h: f32, scale: f32) -> Option<Light> {
    let start = 0.05 + 0.9 * hash01(k, 21);
    let u = (land3 - start) / 1.4;
    if !(u > 0.0 && u < 1.0) {
        return None;
    }
    Some(Light {
        x: w * (0.2 + 0.6 * hash01(k, 22)) + 37.5 * scale * (land3 * 3.0 + k as f32).sin(),
        y: h * (-0.05 + u),
        size: (16.0 + 22.0 * hash01(k, 23)) * scale * 1.4,
        alpha: clamp01((u * PI).sin() * (0.6 + 0.4 * (land3 * 18.0 + k as f32).sin())),
        tint: if k % 2 != 0 { Tint::White } else { Tint::Gold },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32, eps: f32) -> bool {
        a > b - eps && a < b + eps
    }

    #[test]
    fn machine_from_open_line() {
        let (z, m) = (machine("[vgauto] gacha open"), machine("[vgauto] gacha open mvp"));
        assert_eq!((z.currency, z.key), ("Zeny Notes", ""));
        assert_eq!((m.currency, m.key), ("MVP Coins", "mvp"));
        assert!(std::ptr::eq(machine("[vgauto] gacha open frob"), z));
        assert!(std::ptr::eq(machine(""), z));
        assert_eq!(z.art, Art::Zeny);
        assert_eq!(m.art, Art::Mvp);
    }

    #[test]
    fn cmd_prefix() {
        assert_eq!(cmd(zeny(), "info"), "gacha info");
        assert_eq!(cmd(zeny(), "pull 10"), "gacha pull 10");
        assert_eq!(cmd(mvp(), "pull 1"), "gacha mvp pull 1");
        assert_eq!(cmd(mvp(), "claim"), "gacha mvp claim");
    }

    #[test]
    fn can_pull_counts_the_price() {
        assert!(can_pull(10, 10, 1) && !can_pull(9, 10, 1));
        assert!(!can_pull(99, 10, 10) && can_pull(100, 10, 10));
        assert!(can_pull(10, 1, 10) && !can_pull(9, 1, 10));
        assert!(can_pull(1, 0, 1) && !can_pull(0, 0, 1));
    }

    #[test]
    fn push_open_line() {
        assert!(is_open_push("[vgauto] gacha open"));
        assert!(is_open_push("[vgauto] gacha open mvp"));
        assert!(!is_open_push("[vgauto] gacha open frob"));
        assert!(!is_open_push("[vgauto] gacha opened"));
        assert!(!is_open_push("[vgauto] gacha notes=1"));
    }

    #[test]
    fn currency_and_error_texts() {
        assert_eq!(amount_text(zeny(), 1), "1 Zeny Note");
        assert_eq!(amount_text(zeny(), 10), "10 Zeny Notes");
        assert_eq!(amount_text(mvp(), 1), "1 MVP Coin");
        assert_eq!(price_line(zeny(), 1), "1 Zeny Note = 1 pull.  Odds per pull are on each tab.");
        assert_eq!(price_line(mvp(), 10), "10 MVP Coins = 1 pull.  Odds per pull are on each tab.");
        assert_eq!(error_text(zeny(), 3), "You don't have enough Zeny Notes.");
        assert_eq!(error_text(mvp(), 3), "You don't have enough MVP Coins.");
        assert!(error_text(mvp(), 5).contains("MVP Coins") && !error_text(mvp(), 5).contains("Zeny"));
        assert!(error_text(mvp(), 2).contains(mvp().title));
        assert!(error_text(mvp(), 0).is_empty());
        assert!(error_text(mvp(), 77).contains("77"));
        assert!(claim_error_text(0).is_empty() && !claim_error_text(4).is_empty());
        assert!(pity_tip(zeny(), 100).contains("costume") && pity_tip(zeny(), 100).contains("100"));
        assert!(pity_tip(mvp(), 10).contains("MVP card") && !pity_tip(mvp(), 10).contains("costume"));
    }

    #[test]
    fn info_line() {
        let mut i = Info::default();
        assert!(i.price == 1 && i.pity_at == 100 && i.enabled == 1);
        assert!(parse_info("[vgauto] gacha notes=120 pity=4 pity_at=10 enabled=1 pending=2 price=10", &mut i));
        assert_eq!(i, Info { notes: 120, pity: 4, pity_at: 10, enabled: 1, pending: 2, price: 10 });
        assert!(parse_info("[vgauto] gacha notes=5 pity=0 pity_at=100 enabled=1 pending=0", &mut i));
        assert!(i.notes == 5 && i.price == 1 && i.pending == 0);
        assert!(parse_info("[vgauto] gacha enabled=0 notes=3", &mut i));
        assert!(i.enabled == 0 && i.notes == 3);
        let keep = i;
        assert!(!parse_info("[vgauto] gacha tier 0:Mini-boss:60%:91", &mut i));
        assert!(!parse_info("[vgauto] gacha prize 0:4047:1:Poring Card", &mut i));
        assert_eq!(i, keep);
        parse_info("[vgauto] gacha notes=1 pity=0 pity_at=10 enabled=1 pending=0 price=-4", &mut i);
        assert_eq!(i.price, 1);
        assert_eq!((atoi("12abc"), atoi("-3"), atoi("x"), atoi("")), (12, -3, 0, 0));
    }

    #[test]
    fn tier_classes_on_both_machines() {
        use TierClass::*;
        for (name, class) in [
            ("Common", Common),
            ("Uncommon", Uncommon),
            ("Rare", Rare),
            ("Very rare", VeryRare),
            ("Quest Points", Quest),
            ("Costume", Costume),
            ("Mini-boss", Common),
            ("Instance", Common),
            ("MVP", Uncommon),
            ("Rare MVP", Rare),
            ("Very rare MVP", VeryRare),
            ("", Common),
        ] {
            assert_eq!(tier_class(name), class, "{name}");
        }
    }

    #[test]
    fn fx_hash_is_the_previews() {
        assert!(near(hash01(1, 2), 0.903_807_1, 1e-6));
        assert!(near(hash01(164, 3), 0.915_816, 1e-6));
    }

    #[test]
    fn fx_level_by_machine() {
        let levels = [("Mini-boss", 0), ("Instance", 1), ("MVP", 2), ("Rare MVP", 3), ("Very rare MVP", 4), ("", 0)];
        for (name, level) in levels {
            assert_eq!(fx_level(mvp(), name), level, "mvp {name}");
        }
        let levels = [("Common", 0), ("Uncommon", 1), ("Rare", 2), ("Very rare", 3), ("Quest Points", 3), ("Costume", 4), ("", 0)];
        for (name, level) in levels {
            assert_eq!(fx_level(zeny(), name), level, "zeny {name}");
        }
    }

    #[test]
    fn fx_colour_follows_the_preview() {
        assert_eq!([0, 1, 2, 3, 4, -1, 9].map(fx_colour), [0xffcf6a, 0x6fb8ff, 0x4f9dff, 0xc77dff, 0xff5a3c, 0xffcf6a, 0xff5a3c]);
        assert_eq!(fx_reel_colour(0, 1), 0xffe08a);
        assert_eq!(fx_reel_colour(0, 0), 0xffcf6a);
        assert_eq!(fx_reel_colour(4, 1), 0xff5a3c);
        assert_eq!(fx_reel_colour(2, 1), 0x4f9dff);
    }

    #[test]
    fn fx_bloom_and_ring() {
        assert!(near(bloom_alpha(0, 0.0), 0.20, 1e-3));
        assert!(near(bloom_alpha(4, 0.0), 0.40, 1e-3));
        assert!(bloom_alpha(2, 0.3) < bloom_alpha(2, 0.1));
        assert_eq!(bloom_alpha(2, 0.65), 0.0);
        assert_eq!(bloom_alpha(2, -0.1), 0.0);
        assert!(near(fx_big(0, true), 1.0, 1e-3) && near(fx_big(4, false), 2.4, 1e-3));
        assert!(near(fx_big(4, true), 3.0, 1e-3) && near(fx_big(2, true), 1.7, 1e-3));
        assert!(near(bloom_size(0, false, 0.0, 100.0), 80.0, 1e-3));
        assert!(near(bloom_size(0, false, 0.3, 100.0), 140.0, 1e-3));
        assert!(near(bloom_size(0, false, 1.0, 100.0), 140.0, 1e-3));
        let (r, a) = ring(0, false, 0.0, 100.0).unwrap();
        assert!(near(r, 25.0, 1e-3) && near(a, 0.7, 1e-3));
        let (r, a) = ring(0, false, 0.275, 100.0).unwrap();
        assert!(near(r, 70.0, 1e-3) && near(a, 0.35, 1e-3));
        assert!(ring(0, false, 0.55, 100.0).is_none() && ring(0, false, -0.01, 100.0).is_none());
    }

    #[test]
    fn fx_shine_levels() {
        assert!(shine(1, false, 0.3).is_none());
        let (u, a) = shine(1, true, 0.3).unwrap();
        assert!(near(u, 0.5, 1e-3) && near(a, 0.55, 1e-3));
        assert!(shine(2, false, 0.3).is_some());
        assert!(shine(4, true, 0.05).is_none() && shine(4, true, 0.55).is_none());
    }

    #[test]
    fn fx_burst() {
        assert_eq!([burst_count(0, false), burst_count(2, true), burst_count(3, false), burst_count(4, true)], [14, 24, 29, 44]);
        let l = burst(1, 3, 4, 0.3, 100.0, 50.0, 0.5).unwrap();
        assert!(near(l.x, 37.4972, 2e-3) && near(l.y, 54.7623, 2e-3), "{l:?}");
        assert!(near(l.size, 33.3478, 2e-3) && near(l.alpha, 0.671_678, 1e-4), "{l:?}");
        assert_eq!(l.tint, Tint::White);
        assert_eq!(burst(1, 4, 4, 0.3, 100.0, 50.0, 0.5).unwrap().tint, Tint::Gold);
        assert_eq!(burst(1, 5, 4, 0.3, 100.0, 50.0, 0.5).unwrap().tint, Tint::Tier);
        for k in 0..44 {
            let l = burst(2, k, 4, 0.0, 10.0, 20.0, 1.0).unwrap();
            assert!(near(l.x, 10.0, 1e-3) && near(l.y, 20.0, 1e-3));
            assert!(burst(2, k, 4, -0.01, 10.0, 20.0, 1.0).is_none());
            assert!(burst(2, k, 4, 1.45, 10.0, 20.0, 1.0).is_none());
            let mut t = 0.1f32;
            while t < 1.45 {
                if let Some(l) = burst(2, k, 4, t, 0.0, 0.0, 1.0) {
                    let max_d = 380.0 * 2.0 / 4.0 + 45.0 * t * t;
                    assert!(l.x * l.x + l.y * l.y <= max_d * max_d + 1.0);
                    assert!((0.0..=1.0).contains(&l.alpha));
                }
                t += 0.1;
            }
        }
    }

    #[test]
    fn fx_twinkle() {
        assert_eq!((twinkle_count(1), twinkle_count(2)), (2, 3));
        let rect = [10.0, 20.0, 110.0, 140.0];
        let l = twinkle(2, 1, 0.7, rect, 0.5);
        assert!(near(l.x, 72.8331, 2e-3) && near(l.y, 88.3810, 2e-3), "{l:?}");
        assert!(near(l.size, 11.8608, 2e-3) && near(l.alpha, 0.082_839_3, 1e-4), "{l:?}");
        let mut t = 0.0f32;
        while t < 3.0 {
            let q = twinkle(0, 2, t, rect, 1.0);
            assert!(q.x >= 10.0 && q.x <= 110.0 && q.y >= 20.0 && q.y <= 140.0);
            assert!(q.alpha >= 0.0 && q.alpha <= 0.9 + 1e-4);
            t += 0.07;
        }
    }

    #[test]
    fn fx_rays_timeline() {
        for level in 0..3 {
            assert_eq!(rays_alpha(level, 1.0), 0.0);
        }
        assert_eq!(rays_alpha(3, -0.1), 0.0);
        assert!(near(rays_alpha(3, 0.125), 0.3, 1e-3));
        assert!(near(rays_alpha(3, 1.0), 0.6, 1e-3));
        assert!(near(rays_alpha(4, 1.0), 0.9, 1e-3));
        assert!(near(rays_alpha(4, 1.6), 0.9, 1e-3));
        assert!(near(rays_alpha(4, 2.0), 0.45, 1e-3));
        assert_eq!(rays_alpha(4, 2.4), 0.0);
        assert!(near(rays_turn(2.0), 1.2, 1e-3));
    }

    #[test]
    fn fx_jackpot_pulse_and_rain() {
        assert_eq!(pulse(3, 0.0), 0.0);
        assert!(near(pulse(4, 0.0), 1.0, 1e-3) && near(pulse(4, 0.45), 0.5, 1e-3));
        assert_eq!(pulse(4, 0.9), 0.0);
        assert_eq!(pulse(4, -0.1), 0.0);
        let l = rain(5, 0.8, 900.0, 372.0, 0.5).unwrap();
        assert!(near(l.x, 669.2509, 0.01) && near(l.y, 8.3832, 0.01), "{l:?}");
        assert!(near(l.size, 18.8839, 2e-3) && near(l.alpha, 0.182_812, 1e-4), "{l:?}");
        assert_eq!(l.tint, Tint::White);
        assert!(rain(5, 0.69, 900.0, 372.0, 0.5).is_none());
        assert!(rain(5, 2.1, 900.0, 372.0, 0.5).is_none());
        for k in 0..FX_RAIN {
            assert!(rain(k, 0.0, 900.0, 372.0, 0.5).is_none());
            assert!(rain(k, 2.4, 900.0, 372.0, 0.5).is_none());
            if let Some(l) = rain(k, 1.0, 900.0, 372.0, 0.5) {
                assert!(l.x >= 900.0 * 0.2 - 19.0 && l.x <= 900.0 * 0.8 + 19.0);
                assert_eq!(l.tint, if k % 2 != 0 { Tint::White } else { Tint::Gold });
            }
        }
    }
}
