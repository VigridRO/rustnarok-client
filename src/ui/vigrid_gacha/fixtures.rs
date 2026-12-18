//! The bridge's replies the tests feed the Gacha: Caravan's `fixtures/gacha/` (what rathena-vigrid's
//! `vigrid_auto_bridge_gacha` prints for the Zeny machine), one reply line per text line, without the end line.

use super::model;
use super::state::{Req, State};

pub const INFO: &str = "\
[vgauto] gacha notes=12 pity=37 pity_at=100 enabled=1 pending=0 price=1
[vgauto] gacha tier 0:Common:82%:11
[vgauto] gacha tier 1:Uncommon:8%:92
[vgauto] gacha tier 2:Rare:4.5%:10
[vgauto] gacha tier 3:Very rare:2.5%:6
[vgauto] gacha tier 4:Quest Points:2%:2
[vgauto] gacha tier 5:Costume:1%:43
[vgauto] gacha prize 0:607:3:Yggdrasil Berry
[vgauto] gacha prize 0:12016:5:Speed Potion
[vgauto] gacha prize 0:645:5:Concentration Potion
[vgauto] gacha prize 0:656:5:Awakening Potion
[vgauto] gacha prize 1:7619:5:Enriched Elunium
[vgauto] gacha prize 1:7620:5:Enriched Oridecon
[vgauto] gacha prize 1:6241:3:HD Elunium
[vgauto] gacha prize 2:12214:3:Convex Mirror
[vgauto] gacha prize 2:1000335:1:HD Etherium
[vgauto] gacha prize 3:12103:1:Bloody Branch
[vgauto] gacha prize 3:25733:1:Episode Skip Ticket
[vgauto] gacha prize 4:0:50:50 Quest Points
[vgauto] gacha prize 4:0:100:100 Quest Points
[vgauto] gacha prize 5:20626:1:2023 ROS Winning Prize Manteau
[vgauto] gacha prize 5:480505:1:2024 ROS Winner Wing
[vgauto] gacha prize 5:400309:1:Costume 20th Anniversary Hat";

pub const PULL1_COMMON: &str = "\
[vgauto] gacha rolled 0:607:3:0:Yggdrasil Berry
[vgauto] gacha pulled err=0 pity=38 notes=11";
pub const PULL1_UNCOMMON: &str = "\
[vgauto] gacha rolled 1:7619:5:0:Enriched Elunium
[vgauto] gacha pulled err=0 pity=38 notes=11";
pub const PULL1_RARE: &str = "\
[vgauto] gacha rolled 2:12214:3:0:Convex Mirror
[vgauto] gacha pulled err=0 pity=38 notes=11";
pub const PULL1_VERYRARE: &str = "\
[vgauto] gacha rolled 3:12103:1:0:Bloody Branch
[vgauto] gacha pulled err=0 pity=38 notes=11";
pub const PULL10_COSTUME: &str = "\
[vgauto] gacha rolled 0:607:3:0:Yggdrasil Berry
[vgauto] gacha rolled 0:645:5:0:Concentration Potion
[vgauto] gacha rolled 1:7619:5:0:Enriched Elunium
[vgauto] gacha rolled 0:12016:5:0:Speed Potion
[vgauto] gacha rolled 4:0:50:50:50 Quest Points
[vgauto] gacha rolled 0:656:5:0:Awakening Potion
[vgauto] gacha rolled 2:12214:3:0:Convex Mirror
[vgauto] gacha rolled 0:607:3:0:Yggdrasil Berry
[vgauto] gacha rolled 1:6241:3:0:HD Elunium
[vgauto] gacha rolled 5:400309:1:0:Costume 20th Anniversary Hat
[vgauto] gacha pulled err=0 pity=0 notes=2";
pub const PULL_ERR3: &str = "[vgauto] gacha pulled err=3 pity=37 notes=0";
pub const PULL_ERR8: &str = "[vgauto] gacha pulled err=8 pity=37 notes=12";
pub const CLAIM_OK: &str = "\
[vgauto] gacha granted 0:607:3:0:Yggdrasil Berry
[vgauto] gacha claimed err=0";
pub const CLAIM_ERR4: &str = "[vgauto] gacha claimed err=4";

pub fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

/// INFO's header and tiers with a row for every prize each tier counts (Caravan's `info_full.txt` holds the server's
/// real names; only the rows matter here). Tier 4's two are Quest Points.
pub fn info_full() -> String {
    let mut text: Vec<String> = INFO.lines().take(7).map(str::to_owned).collect();
    for (tier, count) in [(0, 11), (1, 92), (2, 10), (3, 6), (5, 43)] {
        text.extend((0..count).map(|k| format!("[vgauto] gacha prize {tier}:{}:1:Prize {tier}.{k}", 1000 + tier * 100 + k)));
    }
    text.push("[vgauto] gacha prize 4:0:50:50 Quest Points".into());
    text.push("[vgauto] gacha prize 4:0:100:100 Quest Points".into());
    text.join("\n")
}

/// `info_full` as an older server sent it: the costume tier with no rows.
pub fn info_mystery() -> String {
    info_full().lines().filter(|line| !line.starts_with("[vgauto] gacha prize 5:")).collect::<Vec<_>>().join("\n")
}

/// The Zeny machine, opened at 0 and answered with `info`.
pub fn opened(info: &str) -> State {
    let mut state = State::default();
    state.open(model::zeny(), 0.0);
    state.take_requests();
    state.on_reply(Req::Info, &lines(info), 0.1);
    state
}
