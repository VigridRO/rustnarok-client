//! Vigrid's Gacha window: the Zeny Note Gacha Machine and the MVP Card Machine, opened by the bridge's
//! `[vgauto] gacha open[ mvp]` push when the player clicks a machine's NPC (rathena-vigrid's
//! `npc/custom/vigrid_gacha.txt`, `vigrid_mvp_gacha.txt`). A port of Caravan's `Port/vigrid` Gacha (its
//! `core/gacha_*` and `windows/UIVigridGacha*Wnd`), itself a port of the DLL's `ui_gacha.cpp`.
// ponytail: the window isn't wired in yet; this stage is the pure core and its tests.
#![allow(dead_code)]

#[cfg(test)]
mod fixtures;
mod layout;
mod model;
mod popup;
mod replay;
mod rewards;
mod state;
#[cfg(test)]
mod tests;
