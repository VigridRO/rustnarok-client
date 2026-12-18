//! Caravan's `tests/test_ui_model.cpp`, the parts of the model the Auto window uses.

use super::*;

fn page(name: &str) -> &'static SkillPage {
    SKILL_PAGES.iter().find(|page| page.name == name).unwrap()
}

fn kv(model: &mut Model, key: &str, value: i32) {
    model.kv.insert(key.into(), value);
}

#[test]
fn classifies_ok_and_rejected() {
    let o = classify_reply(&["[vgauto] ok escape_hp=30"]);
    assert_eq!((o.kind, o.field.as_str(), o.banner.as_str()), (ReplyKind::Ok, "escape_hp", ""));
    let o = classify_reply(&["[vgauto] ok skillslot.3=28"]);
    assert_eq!((o.kind, o.field.as_str()), (ReplyKind::Ok, "skillslot.3"));
    let o = classify_reply(&["[vgauto] rejected escape_hp"]);
    assert_eq!((o.kind, o.field.as_str(), o.banner.as_str()), (ReplyKind::Rejected, "escape_hp", "Not accepted: escape_hp"));
    assert_eq!(classify_reply(&["[vgauto] rejected skillslot.2"]).banner, "Not accepted: skillslot.2");
    assert_eq!(classify_reply(&["[vgauto] rejected townbuff"]).banner, "Town Buff is for VIP players");
    assert_eq!(classify_reply(&["[vgauto] rejected townsp"]).banner, "Town Buff is for VIP players");
    let o = classify_reply(&["[vgauto] rejected list (close the NPC dialog first)"]);
    assert_eq!((o.kind, o.banner.as_str(), o.field.as_str()), (ReplyKind::RejectedList, "Close the NPC dialog first", ""));
}

#[test]
fn classifies_start_busy_and_noise() {
    assert_eq!(classify_reply(&["[vgauto] started 1"]).kind, ReplyKind::Started);
    let failed = classify_reply(&["[vgauto] started 0"]);
    assert!(failed.kind == ReplyKind::StartFailed && !failed.banner.is_empty());
    assert_eq!(classify_reply(&["[vgauto] busy"]).kind, ReplyKind::Busy);
    assert_eq!(classify_reply(&["[vgauto] stopped"]).kind, ReplyKind::None);
    assert_eq!(classify_reply(&["[vgauto] unknown frob"]).kind, ReplyKind::None);
    assert_eq!(classify_reply::<&str>(&[]).kind, ReplyKind::None);
    assert_eq!(classify_reply(&["hello"]).kind, ReplyKind::None);
    let o = classify_reply(&["[vgauto] panel 1"]);
    assert!(o.kind == ReplyKind::PanelOpened && o.banner.is_empty());
    let o = classify_reply(&["[vgauto] panel 0"]);
    assert!(o.kind == ReplyKind::PanelFailed && !o.banner.is_empty());
}

#[test]
fn applies_a_get_dump() {
    let mut m = Model { banner: "keep me".into(), ..Model::default() };
    let o = m.apply(&[
        "[vgauto] running=1 mapok=1 target_mob=1002 target_count=2 fly=1 escape=0",
        "[vgauto] move_mode=1 idle=3 flyspeed=0 escape_hp=40 skillslot.1=28",
    ]);
    assert_eq!(o.kind, ReplyKind::None);
    assert_eq!((m.kv["running"], m.kv["target_mob"], m.kv["escape_hp"]), (1, 1002, 40));
    assert_eq!((m.kv["skillslot.1"], m.kv["idle"]), (28, 3));
    assert_eq!(m.banner, "keep me");
    assert_eq!(m.get("idle", 0, 0), 3);
    assert_eq!(m.get("skillslot", 0, 1), 28);
    assert_eq!(m.get("nothere", 7, 0), 7);
}

#[test]
fn a_reread_snaps_a_control_back() {
    let mut m = Model::default();
    kv(&mut m, "escape_hp", 50);
    m.apply(&["[vgauto] rejected escape_hp"]);
    assert_eq!(m.kv["escape_hp"], 50);
    m.apply(&["[vgauto] escape_hp=20"]);
    assert_eq!(m.kv["escape_hp"], 20);
}

#[test]
fn an_ok_echo_is_not_state() {
    let mut m = Model::default();
    assert_eq!(m.apply(&["[vgauto] ok target_toggle=1002"]).kind, ReplyKind::Ok);
    assert!(m.kv.is_empty());
}

#[test]
fn applies_lists_by_kind() {
    let mut m = Model::default();
    m.apply(&["[vgauto] list 9 1002:Poring:1", "[vgauto] list 9 1113:Drops:0", "[vgauto] list 9 end 2"]);
    assert_eq!(m.lists.len(), 1);
    assert_eq!(m.lists[&9], vec![Row::new(1002, "Poring", 1), Row::new(1113, "Drops", 0)]);
    assert!(m.kv.is_empty());
    m.apply(&["[vgauto] list 9 end 0"]);
    assert!(m.lists[&9].is_empty());
    m.apply(&["[vgauto] list 7 2:Poring:1002", "[vgauto] list 7 end 1"]);
    assert_eq!(m.lists[&7], vec![Row::new(2, "Poring", 1002)]);
    // A refused list keeps the old rows.
    let o = m.apply(&["[vgauto] rejected list (close the NPC dialog first)"]);
    assert_eq!(o.kind, ReplyKind::RejectedList);
    assert_eq!(m.lists[&7].len(), 1);
}

#[test]
fn parses_rows_with_colons_and_resources() {
    let rows = parse_rows(["[vgauto] list 3 28:Heal:0:al_heal", "[vgauto] list 3 5:A:B:1", "[vgauto] list 3 6:Name", "[vgauto] list 3 end 3"], "list");
    assert_eq!(rows[0], Row { id: 28, name: "Heal".into(), flag: 0, res: "al_heal".into() });
    assert_eq!(rows[1], Row::new(5, "A:B", 1));
    assert_eq!(rows[2], Row::new(6, "Name", 0));
    assert_eq!(rows.len(), 3);
}

#[test]
fn set_texts() {
    assert_eq!(set_text("fly", 1, 0), "set fly 1");
    assert_eq!(set_text("escape_hp", 30, 0), "set escape_hp 30");
    assert_eq!(set_text("target_toggle", 1002, 0), "set target_toggle 1002");
    assert_eq!(set_text("target_clear", 0, 0), "set target_clear 0");
    assert_eq!(set_text("exclude_clear", 0, 3), "set exclude_clear 0 3");
    assert_eq!(set_text("skillslot", 83, 3), "set skillslot 83 3");
    assert_eq!(set_text("buffslot", 0, 16), "set buffslot 0 16");
    assert_eq!(set_text("buy_amount", 200, 6), "set buy_amount 200 6");
}

#[test]
fn escape_mapping() {
    assert_eq!([0, 1, 4, 5, -1].map(escape_hp_for_choice), [10, 20, 50, -1, -1]);
    for choice in 0..5 {
        assert_eq!(escape_choice_for_hp(escape_hp_for_choice(choice)), choice);
    }
    assert_eq!([35, 0, 60].map(escape_choice_for_hp), [-1, -1, -1]);
}

#[test]
fn status_line() {
    let mut m = Model::default();
    assert_eq!(m.status_line(), "Reading...");
    kv(&mut m, "running", 0);
    assert_eq!(m.status_line(), "Stopped");
    kv(&mut m, "running", 1);
    kv(&mut m, "mapok", 1);
    assert_eq!(m.status_line(), "Running - looking for a target");
    kv(&mut m, "target_mob", 1002);
    assert_eq!(m.status_line(), "Running - fighting a monster");
    m.lists.insert(list::MAPMOBS, vec![Row::new(1113, "Drops", 0), Row::new(1002, "Poring", 1)]);
    assert_eq!(m.status_line(), "Running - fighting Poring");
    kv(&mut m, "target_mob", 1031);
    assert_eq!(m.status_line(), "Running - fighting a monster");
    kv(&mut m, "target_mob", 1002);
    kv(&mut m, "target_count", 3);
    assert!(m.status_line().contains("Selected species: 3"));
    kv(&mut m, "mapok", 0);
    assert!(m.status_line().contains("cannot work on this map"));
    kv(&mut m, "running", 0);
    assert!(m.status_line().starts_with("Stopped - Auto cannot run"));
}

#[test]
fn skill_pages_match_the_panel() {
    assert_eq!(SKILL_PAGES.len(), 5);
    let attack = page("Attack");
    assert_eq!((attack.slots, attack.slot_list, attack.pick_a, attack.pick_b, attack.module), (8, 3, 0, 1, Some("skill")));
    let prep = page("Preparation");
    assert!(prep.slots == 3 && prep.slot_list == 8 && prep.module.is_none() && prep.needs_profile);
    let buffs = page("Buffs");
    assert!(buffs.slots == 16 && buffs.slot_list == 4 && buffs.pick_a == 2 && buffs.pick_b == -1 && buffs.lv_field == "bufflv");
    let ap = page("AP Skill");
    assert!(ap.slots == 3 && ap.slot_list == 20 && ap.pick_a == 21 && ap.slot_field == "apslot");
    let cc = page("Crowd Control");
    assert!(cc.slots == 4 && cc.slot_list == 16 && cc.module == Some("cc") && cc.lv_field == "cclv");
    assert!(SKILL_PAGES.iter().all(|page| (1..=16).contains(&page.slots)));
}

fn fill_attack_list(m: &mut Model) {
    m.apply(&["[vgauto] list 3 28:Heal:0:al_heal", "[vgauto] list 3 0:[Empty]:0:", "[vgauto] list 3 83:Meteor Storm:1:wz_meteor", "[vgauto] list 3 end 3"]);
}

#[test]
fn slot_view_maps_row_n_to_slot_n() {
    let mut m = Model::default();
    let a = page("Attack");
    for (key, value) in [("skillslot.1", 28), ("skilllv.1", 5), ("skillslot.2", 0), ("skillslot.3", 83), ("skilllv.3", 0)] {
        kv(&mut m, key, value);
    }
    fill_attack_list(&mut m);
    let s1 = slot_view(&m, a, 1);
    assert!(s1.filled && !s1.pending && s1.skill_id == 28 && s1.level == 5);
    assert!(s1.name == "Heal" && s1.res == "al_heal" && !s1.ground);
    let s2 = slot_view(&m, a, 2);
    assert!(!s2.filled && !s2.pending && s2.skill_id == 0 && s2.name.is_empty());
    let s3 = slot_view(&m, a, 3);
    assert!(s3.filled && s3.ground && s3.res == "wz_meteor" && s3.level == 0);
    assert!(!slot_view(&m, a, 0).filled);
    assert!(!slot_view(&m, a, 9).filled);
}

#[test]
fn a_stale_slot_row_is_pending_not_wrong() {
    let mut m = Model::default();
    let a = page("Attack");
    fill_attack_list(&mut m);
    kv(&mut m, "skillslot.1", 83);
    let v = slot_view(&m, a, 1);
    assert!(v.filled && v.pending && v.name == "..." && v.res.is_empty() && v.skill_id == 83);
    kv(&mut m, "skillslot.2", 28);
    assert!(slot_view(&m, a, 2).pending);
    kv(&mut m, "skillslot.3", 0);
    let c = slot_view(&m, a, 3);
    assert!(!c.filled && !c.pending);
    let mut none = Model::default();
    kv(&mut none, "skillslot.1", 28);
    assert!(slot_view(&none, a, 1).pending);
}

#[test]
fn unlearned_slots_and_other_pages() {
    let mut m = Model::default();
    kv(&mut m, "buffslot.2", 34);
    kv(&mut m, "bufflv.2", 3);
    m.apply(&["[vgauto] list 4 0:[Empty]:0:", "[vgauto] list 4 34:[Unlearned]:0:al_blessing", "[vgauto] list 4 end 2"]);
    let v = slot_view(&m, page("Buffs"), 2);
    assert!(v.filled && v.unlearned && v.level == 3 && !v.pending && v.name == "[Unlearned]");
    m.apply(&["[vgauto] list 4 0:[Empty]:0:", "[vgauto] list 4 34:[Unlearned] Blessing:0:al_blessing", "[vgauto] list 4 end 2"]);
    let v = slot_view(&m, page("Buffs"), 2);
    assert!(v.filled && v.unlearned && v.name == "Blessing");
    kv(&mut m, "skillslot.2", 34);
    assert!(slot_view(&m, page("Attack"), 2).pending);
}

#[test]
fn slot_holding_finds_the_slot() {
    let mut m = Model::default();
    let a = page("Attack");
    kv(&mut m, "skillslot.1", 28);
    kv(&mut m, "skillslot.5", 83);
    assert_eq!([83, 28, 99, 0].map(|skill| slot_holding(&m, a, skill)), [5, 1, 0, 0]);
    assert_eq!(slot_holding(&m, page("Buffs"), 83), 0);
}

#[test]
fn merges_the_picker() {
    let row = |id, name: &str, res: &str, flag| Row { id, name: name.into(), flag, res: res.into() };
    let t = vec![row(5, "Bash", "sm_bash", 0), row(7, "Magnum", "sm_magnum", 0)];
    let g = vec![row(83, "Meteor", "wz_meteor", 1), row(5, "Bash again", "", 1), row(0, "[Empty]", "", 1)];
    let m = merge_picker(&t, &g);
    assert_eq!(m.len(), 3);
    assert!(m[0].id == 5 && !m[0].ground && m[0].res == "sm_bash");
    assert!(m[1].id == 7 && !m[1].ground);
    assert!(m[2].id == 83 && m[2].ground && m[2].name == "Meteor");
    assert!(merge_picker(&[], &[]).is_empty());
    assert_eq!(merge_picker(&t, &[]).len(), 2);
    let ground = merge_picker(&[], &g);
    assert!(ground.len() == 2 && ground[0].ground);
}

#[test]
fn name_matching() {
    assert!(name_matches("Meteor Storm", ""));
    assert!(name_matches("Meteor Storm", "storm"));
    assert!(name_matches("Meteor Storm", "TEOR S"));
    assert!(!name_matches("Meteor Storm", "bash"));
    assert!(!name_matches("Bash", "Bash!"));
    assert!(name_matches("", "") && !name_matches("", "a"));
}

#[test]
fn learned_levels_from_lv_replies() {
    let mut m = Model::default();
    assert_eq!(m.learned_level(28), -1);
    assert_eq!(m.apply(&["[vgauto] lv 28=10"]).kind, ReplyKind::None);
    assert_eq!(m.learned_level(28), 10);
    assert!(m.kv.is_empty());
    m.apply(&["[vgauto] lv 83=0"]);
    assert_eq!(m.learned_level(83), 0);
    m.apply(&["[vgauto] lv 28=7"]);
    assert_eq!(m.learned_level(28), 7);
    m.apply(&["[vgauto] usage lv <skill_id>", "[vgauto] lv x=1", "[vgauto] lv 5=", "[vgauto] lv 0=3"]);
    assert!(m.learned.len() == 2 && m.kv.is_empty());
}

#[test]
fn levels() {
    assert_eq!([(5, 10), (11, 10), (-3, 10), (4, 0), (4, -1)].map(|(level, learned)| clamp_level(level, learned)), [5, 10, 0, 0, 0]);
    assert_eq!([0, 1, 10, -1].map(level_label), ["Auto", "Lv 1", "Lv 10", "Auto"]);
}

#[test]
fn sold_replies() {
    let mut m = Model::default();
    let o = m.apply(&["[vgauto] sold 3 1234567", "[vgauto] ok sell_now=1"]);
    assert!(o.kind == ReplyKind::Ok && o.field == "sell_now");
    assert_eq!((m.sold_seq, m.sold_stacks, m.sold_zeny), (1, 3, 1234567));
    assert!(m.kv.is_empty());
    m.apply(&["[vgauto] sold 0 0", "[vgauto] ok sell_now=1"]);
    assert_eq!((m.sold_seq, m.sold_stacks, m.sold_zeny), (2, 0, 0));
    m.apply(&["[vgauto] sold x 5", "[vgauto] sold 1", "[vgauto] sold 1 2 3"]);
    assert_eq!(m.sold_seq, 2);
    let o = classify_reply(&["[vgauto] rejected sell_now"]);
    assert_eq!(o.banner, "Can't sell while trading or running a shop");
    assert_eq!(sold_text(0, 0), "Nothing to sell - no Sell List item in your bag.");
    assert_eq!(sold_text(3, 1234567), "Sold 3 item stack(s) for 1,234,567 zeny.");
    assert_eq!([0, 999, 1000, 100_000, -1500].map(group_digits), ["0", "999", "1,000", "100,000", "-1,500"]);
}

#[test]
fn bag_replies() {
    let mut m = Model::default();
    m.apply_bag(0, &["[vgauto] bag 0 501:Red Potion", "[vgauto] bag 0 504:White Potion", "[vgauto] bag 1 12345:Other Kind"]);
    assert_eq!(m.bags[&0], vec![Row::new(501, "Red Potion", 0), Row::new(504, "White Potion", 0)]);
    assert!(!m.bags.contains_key(&1));
    m.apply_bag::<&str>(1, &[]);
    assert!(m.bags[&1].is_empty());
    m.apply_bag(0, &["[vgauto] bag 0 501:Red Potion"]);
    assert_eq!(m.bags[&0].len(), 1);
    m.apply(&["[vgauto] bag 0 501:Red Potion", "[vgauto] fly=1"]);
    assert!(m.kv.len() == 1 && m.lists.is_empty());
}

#[test]
fn item_view_waits_for_the_list() {
    let mut m = Model::default();
    kv(&mut m, "hp_item", 501);
    kv(&mut m, "itemslot.2", 12345);
    kv(&mut m, "itemslot.3", 0);
    let v = item_view(&m, "hp_item", 0, 5, 0);
    assert!(v.filled && v.pending && v.name == "..." && v.id == 501);
    m.apply(&["[vgauto] list 5 504:White Potion:0", "[vgauto] list 5 0:[Empty]:0", "[vgauto] list 5 end 2"]);
    assert!(item_view(&m, "hp_item", 0, 5, 0).pending);
    kv(&mut m, "hp_item", 504);
    let v = item_view(&m, "hp_item", 0, 5, 0);
    assert!(v.filled && !v.pending && v.name == "White Potion");
    let e = item_view(&m, "itemslot", 3, 6, 2);
    assert!(!e.filled && !e.pending && e.id == 0);
    let e = item_view(&m, "itemslot", 2, 6, 1);
    assert!(e.filled && e.pending);
    assert!(item_view(&m, "hp_item", 0, 5, 7).pending);
}

#[test]
fn heal_view_names() {
    let mut m = Model::default();
    let v = heal_view(&m, "heal_skill", 12);
    assert!(v.id == 0 && v.name == "Auto (recommended)" && v.res.is_empty());
    kv(&mut m, "heal_skill", 28);
    let v = heal_view(&m, "heal_skill", 12);
    assert!(v.name == "Heal" && v.res.is_empty());
    m.apply(&["[vgauto] list 12 28:Heal:0:al_heal", "[vgauto] list 12 2051:Highness Heal:0:ab_highnessheal", "[vgauto] list 12 end 2"]);
    let v = heal_view(&m, "heal_skill", 12);
    assert!(v.name == "Heal" && v.res == "al_heal");
    kv(&mut m, "heal_skill", 5268);
    assert_eq!(heal_view(&m, "heal_skill", 12).name, "Reparatio");
    kv(&mut m, "heal_skill", 99999);
    assert_eq!(heal_view(&m, "heal_skill", 12).name, "Skill 99999");
    kv(&mut m, "support_heal_skill", 5278);
    assert_eq!(heal_view(&m, "support_heal_skill", 13).name, "Competentia");
}

#[test]
fn pickup_rarity_mapping() {
    assert_eq!(
        [(1, 0), (1, 55), (2, 55), (2, 100), (2, 0), (0, 0), (0, 50)].map(|(mode, rate)| Rarity::of(mode, rate)),
        [Rarity::All, Rarity::All, Rarity::Percent, Rarity::Percent, Rarity::Off, Rarity::Off, Rarity::Off]
    );
    assert_eq!(rarity_ops(Rarity::Off, 0), vec![op("pickup_rate", 0), op("pickup_mode", 2)]);
    assert_eq!(rarity_ops(Rarity::All, 0), vec![op("pickup_mode", 1)]);
    assert_eq!(rarity_ops(Rarity::Percent, 40), vec![op("pickup_rate", 40), op("pickup_mode", 2)]);
    assert_eq!(rarity_ops(Rarity::Percent, 0)[0].value, 1);
    assert_eq!(rarity_ops(Rarity::Percent, 500)[0].value, 100);
    assert_eq!([0, 25, 101].map(percent_start), [100, 25, 100]);
}

#[test]
fn loot_types_and_toggles() {
    let names = ["Healing", "Usable", "Etc", "Armor", "Weapon", "Card", "Pet Egg", "Pet Armor", "Ammo"];
    assert_eq!(LOOT_TYPES.map(|(name, _)| name), names);
    assert_eq!(LOOT_TYPES.map(|(_, bit)| bit), [0, 2, 3, 4, 5, 6, 7, 8, 10]);
    assert_eq!(LOOT_TYPES.iter().fold(0, |all, (_, bit)| all | 1 << bit), 0x5FD);
    assert!(!loot_on(0, 0) && loot_on(1, 0) && loot_on(1 << 10, 8) && !loot_on(1 << 10, 7) && !loot_on(1, 9));
    assert_eq!(loot_toggle_ops(2, 0, 1), vec![op("pickup_types", 4)]);
    assert_eq!(loot_toggle_ops(1, 4, 1), vec![op("pickup_types", 0)]);
    assert_eq!(loot_toggle_ops(2, 0x5FD, 8), vec![op("pickup_types", 0x1FD)]);
    assert_eq!(loot_toggle_ops(0, 0, 0), vec![op("pickup_rate", 0), op("pickup_mode", 2), op("pickup_types", 1)]);
    assert!(loot_toggle_ops(2, 0, 9).is_empty());
}

#[test]
fn weight_buttons() {
    assert_eq!([50, 70, 80, 90, 60, 0].map(weight_button), [0, 1, 2, 3, -1, -1]);
    assert_eq!([0, 3, -1, 4].map(weight_for_button), [50, 90, -1, -1]);
}

#[test]
fn request_tracker_waits_for_its_own_reply() {
    let mut t = RequestTracker::default();
    assert!(!t.waiting(7));
    t.sent(0);
    assert!(t.len() == 0 && !t.waiting(0));
    t.sent(7);
    t.sent(8);
    t.done(5);
    assert!(t.waiting(7) && t.waiting(8));
    t.done(7);
    assert!(!t.waiting(7) && t.waiting(8));
    t.done(7);
    assert_eq!(t.len(), 1);
    t.clear();
    assert!(!t.waiting(8));
}

#[test]
fn itemlist_kinds_and_fields() {
    let (s, t) = (itemlist_kind(false), itemlist_kind(true));
    assert!(s.slot_field == "sellslot" && s.list_kind == 14 && s.inv_kind == 17 && s.off_field == "selloff");
    assert!(t.slot_field == "storeslot" && t.list_kind == 18 && t.inv_kind == 19 && t.off_field == "storeoff");
    assert_eq!(itemlist_field(false, "add"), "sell_add");
    assert_eq!(itemlist_field(true, "remove"), "store_remove");
    assert_eq!(itemlist_field(true, "clear"), "store_clear");
    assert_eq!(set_text(&itemlist_field(false, "disable"), 501, 0), "set sell_disable 501");
}

#[test]
fn itemlist_rows_from_kv_and_list() {
    let mut m = Model::default();
    for (key, value) in [("sell_slots", 30), ("sellslot.1", 501), ("sellslot.3", 909), ("sellslot.4", 777), ("selloff", 1 << 2)] {
        kv(&mut m, key, value);
    }
    let r = itemlist_rows(&m, false);
    assert_eq!(r.iter().map(|row| row.slot).collect::<Vec<_>>(), [1, 3, 4]);
    assert!(r[0].pending && r[0].name == "..." && r[0].on && !r[1].on);
    m.apply(&[
        "[vgauto] list 14 501:Red Potion:1",
        "[vgauto] list 14 0:[Empty]:0",
        "[vgauto] list 14 909:Jellopy:0",
        "[vgauto] list 14 777:[Invalid]:1",
        "[vgauto] list 14 end 4",
    ]);
    let r = itemlist_rows(&m, false);
    assert!(r[0].id == 501 && r[0].name == "Red Potion" && r[0].on && !r[0].pending);
    assert!(r[1].id == 909 && r[1].name == "Jellopy" && !r[1].on && !r[1].pending);
    assert!(r[2].id == 777 && r[2].invalid && !r[2].pending);
    kv(&mut m, "selloff", 0);
    let r = itemlist_rows(&m, false);
    assert!(r[1].on && r[1].pending && r[1].name == "Jellopy");
    m.apply(&["[vgauto] list 14 909:Jellopy:1"]);
    let r = itemlist_rows(&m, false);
    assert!(r.len() == 3 && r[0].pending);
    kv(&mut m, "sellslot.1", 0);
    let r = itemlist_rows(&m, false);
    assert!(r.len() == 2 && r[0].slot == 3);
    kv(&mut m, "sellslot.3", 1234);
    let r = itemlist_rows(&m, false);
    assert!(r[0].id == 1234 && r[0].pending && r[0].name == "...");
    assert!(itemlist_rows(&m, true).is_empty());
    kv(&mut m, "storeslot.2", 7);
    kv(&mut m, "storeoff", 2);
    let st = itemlist_rows(&m, true);
    assert!(st.len() == 1 && st[0].slot == 2 && !st[0].on);
    // Clicks don't edit the model: only the get after a remove moves kv.
    assert_eq!(set_text(&itemlist_field(false, "remove"), 501, 0), "set sell_remove 501");
}

#[test]
fn itemlist_rows_100_slots() {
    let mut m = Model::default();
    for (key, value) in [
        ("sell_slots", 100),
        ("sellslot.31", 501),
        ("sellslot.32", 502),
        ("sellslot.63", 503),
        ("sellslot.94", 504),
        ("sellslot.99", 505),
        ("sellslot.100", 506),
        ("selloff", 1 << 30),
        ("selloff2", 0),
        ("selloff3", 1),
        ("selloff4", 1 << 5),
    ] {
        kv(&mut m, key, value);
    }
    let r = itemlist_rows(&m, false);
    assert_eq!(r.iter().map(|row| (row.slot, row.on)).collect::<Vec<_>>(), [(31, false), (32, true), (63, false), (94, true), (99, false), (100, true)]);
    let mut lines: Vec<String> = (1..=100)
        .map(|slot| {
            let id = m.get("sellslot", 0, slot);
            let on = id != 0 && ![31, 63, 99].contains(&slot);
            let name = if id != 0 { format!("Item{slot}") } else { "[Empty]".into() };
            format!("[vgauto] list 14 {id}:{name}:{}", i32::from(on))
        })
        .collect();
    lines.push("[vgauto] list 14 end 100".into());
    m.apply(&lines);
    let r = itemlist_rows(&m, false);
    assert!(r.len() == 6 && r[4].name == "Item99" && !r[4].pending && !r[4].on);
    kv(&mut m, "selloff4", 0);
    let r = itemlist_rows(&m, false);
    assert!(r[4].on && r[4].pending);
    kv(&mut m, "sell_slots", 500);
    kv(&mut m, "sellslot.101", 777);
    assert_eq!(itemlist_rows(&m, false).len(), 6);
}

#[test]
fn itemlist_rows_on_an_old_server() {
    let mut m = Model::default();
    for (key, value) in [("sell_slots", 30), ("sellslot.30", 909), ("sellslot.31", 910), ("selloff", 1 << 29)] {
        kv(&mut m, key, value);
    }
    let r = itemlist_rows(&m, false);
    assert!(r.len() == 1 && r[0].slot == 30 && !r[0].on);
    m.kv.remove("sell_slots");
    assert_eq!(itemlist_rows(&m, false).len(), 1);
    for (key, value) in [("store_slots", 30), ("storeslot.30", 7), ("storeoff", 0), ("storeoff2", -1)] {
        kv(&mut m, key, value);
    }
    let st = itemlist_rows(&m, true);
    assert!(st.len() == 1 && st[0].on);
}

#[test]
fn reset_forgets_the_previous_character() {
    let mut m = Model::default();
    m.apply(&["[vgauto] running=1 skill=1 skillslot.1=5", "[vgauto] list 3 1:Bash:0:sm_bash", "[vgauto] list 3 end 1", "[vgauto] lv 5=10"]);
    m.apply_bag(0, &["[vgauto] bag 0 501:Red Potion"]);
    m.open = true;
    m.sold_seq = 4;
    assert!(m.loaded());
    m.reset();
    assert!(!m.loaded() && m.kv.is_empty() && m.lists.is_empty() && m.bags.is_empty() && m.learned.is_empty());
    assert_eq!(m.get("skill", -1, 0), -1);
    assert_eq!(m.status_line(), "Reading...");
    assert!(m.open && m.sold_seq == 4);
}

#[test]
fn loaded_only_by_a_get_dump() {
    let mut m = Model::default();
    m.apply(&["[vgauto] ok running=1"]);
    m.apply(&["[vgauto] list 9 1002:Poring:0", "[vgauto] list 9 end 1"]);
    m.apply(&["[vgauto] lv 6001=5"]);
    m.apply(&["[vgauto] busy"]);
    assert!(!m.loaded());
    m.apply(&["[vgauto] running=0 mapok=1 select=0"]);
    assert!(m.loaded());
}

#[test]
fn push_kinds() {
    assert_eq!(push_kind("[vgauto] open"), PushKind::Open);
    assert_eq!(push_kind("[vgauto] hello ok KoreTest"), PushKind::HelloOk);
    assert_eq!(push_kind("[vgauto] hello ok Name With Spaces"), PushKind::HelloOk);
    for other in ["[vgauto] hello refused", "[vgauto] opened", "[vgauto] hello okay", ""] {
        assert_eq!(push_kind(other), PushKind::Other);
    }
    assert_eq!(push_kind("[vgauto] db open"), PushKind::DbOpen);
}

#[test]
fn excluded_pending_until_the_list_matches() {
    let mut m = Model::default();
    assert!(m.excluded_pending());
    kv(&mut m, "excluded_count", 2);
    assert!(m.excluded_pending());
    m.apply(&["[vgauto] list 7 1:Poring:1002", "[vgauto] list 7 3:Drops:1113", "[vgauto] list 7 end 2"]);
    assert!(!m.excluded_pending());
    m.apply(&["[vgauto] excluded_count=1"]);
    assert!(m.excluded_pending());
    m.apply(&["[vgauto] list 7 3:Drops:1113", "[vgauto] list 7 end 1"]);
    assert!(!m.excluded_pending());
    m.apply(&["[vgauto] excluded_count=0"]);
    assert!(m.excluded_pending());
    m.apply(&["[vgauto] list 7 end 0"]);
    assert!(!m.excluded_pending());
}

#[test]
fn background_replies_raise_no_banner() {
    let mut m = Model::default();
    let o = m.apply(&["[vgauto] rejected list (close the NPC dialog first)"]);
    assert!(o.kind == ReplyKind::RejectedList && reply_banner(&o, false).is_empty() && m.lists.is_empty());
    let o = classify_reply(&["[vgauto] busy"]);
    assert!(reply_banner(&o, false).is_empty());
    assert_eq!(reply_banner(&o, true), "Too many requests - try again");
    let o = classify_reply(&["[vgauto] rejected escape_hp"]);
    assert_eq!(reply_banner(&o, true), "Not accepted: escape_hp");
    assert!(reply_banner(&o, false).is_empty());
    assert_eq!(reply_banner(&classify_reply(&["[vgauto] started 0"]), true), "Automation could not start here");
    let o = m.apply(&["[vgauto] running=1 mapok=1"]);
    assert!(reply_banner(&o, true).is_empty());
}

#[test]
fn refused_lists_say_why_instead_of_loading() {
    let mut m = Model::default();
    assert_eq!(m.list_wait_text("Loading..."), "Loading...");
    m.apply(&["[vgauto] rejected list (close the NPC dialog first)"]);
    assert!(m.lists_blocked);
    assert_eq!(m.list_wait_text("Loading..."), "Close the NPC dialog to load this list.");
    m.apply(&["[vgauto] running=0"]);
    assert!(m.lists_blocked);
    m.apply(&["[vgauto] list 9 end 0"]);
    assert!(!m.lists_blocked);
    m.apply(&["[vgauto] rejected list (close the NPC dialog first)"]);
    m.reset();
    assert!(!m.lists_blocked);
}

#[test]
fn rate_pacer_bounds_requests() {
    let mut p = RatePacer::new(4.0, 4.0);
    let mut sent = 0;
    for frame in 0..60 {
        for _ in 0..16 {
            sent += i32::from(p.take(10.0 + f64::from(frame) / 60.0));
        }
    }
    assert!((4..=8).contains(&sent));
    let mut q = RatePacer::new(4.0, 4.0);
    let mut total = 0;
    for frame in 0..=240 {
        let t = f64::from(frame) / 60.0;
        for _ in 0..16 {
            total += i32::from(q.take(t));
        }
        assert!(total <= 4 + (t * 4.0) as i32 + 1);
    }
    assert!(total >= 16);
}

#[test]
fn rate_pacer_burst_and_refill() {
    let mut p = RatePacer::new(4.0, 4.0);
    for _ in 0..4 {
        assert!(p.take(1.0));
    }
    assert!(!p.take(1.0));
    assert!(!p.take(1.2));
    assert!(p.take(1.3));
    assert!(!p.take(1.3));
    assert!(!p.take(0.5));
    assert_eq!((0..10).filter(|_| p.take(100.0)).count(), 4);
    p.reset();
    assert!(p.take(0.0));
}

#[test]
fn learned_levels_survive_a_reopen_but_are_asked_again() {
    let mut m = Model::default();
    assert!(m.learned_wanted(28));
    m.apply(&["[vgauto] lv 28=10", "[vgauto] lv 34=5"]);
    assert!(!m.learned_wanted(28) && !m.learned_wanted(34));
    m.learned_mark_stale();
    assert_eq!(m.learned_level(28), 10);
    assert!(m.learned_wanted(28) && m.learned_wanted(34));
    m.apply(&["[vgauto] lv 28=11"]);
    assert!(!m.learned_wanted(28) && m.learned_level(28) == 11 && m.learned_wanted(34));
    m.apply(&["[vgauto] busy"]);
    assert!(m.learned_wanted(34));
    m.reset();
    assert!(m.learned.is_empty() && m.learned_stale.is_empty() && m.learned_wanted(28));
}

#[test]
fn selected_species_shows_other_maps() {
    let mut m = Model::default();
    assert!(m.selected_species().is_empty());
    assert_eq!(m.selected_on_map(), None);
    kv(&mut m, "target_count", 2);
    m.apply(&[
        "[vgauto] list 15 2:Poring:0",
        "[vgauto] list 15 3:Fabre:0",
        "[vgauto] list 15 end 2",
        "[vgauto] list 9 1063:Lunatic:0",
        "[vgauto] list 9 1007:Fabre:1",
        "[vgauto] list 9 end 2",
    ]);
    let v = m.selected_species();
    assert_eq!(v.len(), 2);
    assert!(v[0].slot == 2 && v[0].name == "Poring" && !v[0].on_map);
    assert!(v[1].slot == 3 && v[1].name == "Fabre" && v[1].on_map);
    assert_eq!(m.selected_on_map(), Some(1));
    assert!(!m.targets_pending());
    assert_eq!(set_text("target_clear", 0, v[0].slot), "set target_clear 0 2");
}

#[test]
fn selected_species_before_the_roster_is_read() {
    let mut m = Model::default();
    kv(&mut m, "target_count", 1);
    m.apply(&["[vgauto] list 15 1:Poring:0", "[vgauto] list 15 end 1"]);
    let v = m.selected_species();
    assert!(v.len() == 1 && v[0].on_map);
    assert_eq!(m.selected_on_map(), None);
    m.apply(&["[vgauto] list 9 1063:Lunatic:0", "[vgauto] list 9 end 1"]);
    assert!(!m.selected_species()[0].on_map);
    assert_eq!(m.selected_on_map(), Some(0));
    m.apply(&["[vgauto] list 9 end 0"]);
    assert_eq!(m.selected_on_map(), Some(0));
}

#[test]
fn selected_species_same_name_matched_once() {
    let mut m = Model::default();
    kv(&mut m, "target_count", 2);
    m.apply(&[
        "[vgauto] list 15 1:Poring:0",
        "[vgauto] list 15 4:Poring:0",
        "[vgauto] list 15 end 2",
        "[vgauto] list 9 1002:Poring:1",
        "[vgauto] list 9 end 1",
    ]);
    let v = m.selected_species();
    assert_eq!(v.iter().filter(|species| species.on_map).count(), 1);
}

#[test]
fn targets_pending_until_list_15_matches_the_count() {
    let mut m = Model::default();
    assert!(m.targets_pending());
    kv(&mut m, "target_count", 2);
    assert!(m.targets_pending());
    m.apply(&["[vgauto] list 15 2:Poring:0", "[vgauto] list 15 3:Fabre:0", "[vgauto] list 15 end 2"]);
    assert!(!m.targets_pending());
    m.apply(&["[vgauto] target_count=1"]);
    assert!(m.targets_pending());
    m.apply(&["[vgauto] list 15 3:Fabre:0", "[vgauto] list 15 end 1"]);
    assert!(!m.targets_pending());
    assert_eq!(m.selected_species()[0].slot, 3);
    m.apply(&["[vgauto] target_count=0"]);
    assert!(m.targets_pending());
    m.apply(&["[vgauto] list 15 end 0"]);
    assert!(!m.targets_pending() && m.selected_species().is_empty());
}

#[test]
fn autobuy_hint_and_slot_zero_keys() {
    assert_eq!(autobuy_hint(0, 50, 200), "not sold by the Tool Dealer");
    assert_eq!(autobuy_hint(0, 0, 0), "not sold by the Tool Dealer");
    assert_eq!(autobuy_hint(100, 0, 200), "Off");
    assert_eq!(autobuy_hint(100, 50, 0), "Off");
    assert_eq!(autobuy_hint(100, -1, 200), "Off");
    assert_eq!(autobuy_hint(100, 50, 200), "Below 50, buy 200 (20,000z)");
    assert_eq!(autobuy_hint(50, 10, 3), "Below 10, buy 3 (150z)");
    assert_eq!(autobuy_hint(2_000_000, 1, 500), "Below 1, buy 500 (1,000,000,000z)");
    assert_eq!(autobuy_hint(100, 50, 900), "Below 50, buy 500 (50,000z)");
    let mut m = Model::default();
    m.apply(&["[vgauto] running=0 buy_below.0=50 buy_amount.0=200 buy_price.0=100 buy_below.6=7 hp_item=501"]);
    assert_eq!(m.get("buy_below", -1, 0), 50);
    assert_eq!(m.get("buy_amount", -1, 0), 200);
    assert_eq!(m.get("buy_price", -1, 0), 100);
    assert_eq!(m.get("buy_below", -1, 6), 7);
    assert_eq!(m.get("buy_below", -1, 3), -1);
    assert_eq!(m.get("hp_item", -1, 0), 501);
    kv(&mut m, "hp_item", 502);
    kv(&mut m, "hp_item.0", 9);
    assert_eq!(m.get("hp_item", -1, 0), 502);
    assert_eq!(set_text("buy_below", 50, 0), "set buy_below 50");
}

#[test]
fn parses_profiles() {
    let p = parse_profile_line("[vgauto] profile slot=3 used=1 saved=1794700000 name=clock zeny farm").unwrap();
    assert!(p.slot == 3 && p.used && p.saved == 1794700000 && p.name == "clock zeny farm");
    let p = parse_profile_line("[vgauto] profile slot=5 used=0 saved=0 name=").unwrap();
    assert!(p.slot == 5 && !p.used && p.saved == 0 && p.name.is_empty());
    for bad in [
        "[vgauto] profile slot=9 used=1 saved=1 name=x",
        "[vgauto] profile slot=0 used=1 saved=1 name=x",
        "[vgauto] profile slot=2 used=1 saved=1",
        "[vgauto] profile slot=2 used=7 saved=1 name=x",
        "[vgauto] profile ok save slot=2",
    ] {
        assert_eq!(parse_profile_line(bad), None, "{bad}");
    }
    let r = parse_profile_result("[vgauto] profile ok load slot=2").unwrap();
    assert!(r.ok && r.op == "load" && r.slot == 2);
    let r = parse_profile_result("[vgauto] profile refused hunt").unwrap();
    assert!(!r.ok && r.code == "hunt");
    assert_eq!(parse_profile_result("[vgauto] profile slot=1 used=0 saved=0 name="), None);
    assert_eq!(profile_refuse_text("hunt"), "Stop the MVP Hunt first.");
    assert_eq!(profile_refuse_text("empty"), "That slot is empty.");
    assert_eq!(profile_refuse_text("name"), "Names are 1-24 letters, digits, spaces or - _ . ( ) ' #.");
    assert_eq!(profile_refuse_text("db"), "That profile could not be read or saved.");
    assert!(profile_name_ok("  Farm 1 ") && !profile_name_ok("a|b") && !profile_name_ok("   "));
    assert!(profile_name_ok(&"y".repeat(24)) && !profile_name_ok(&"y".repeat(25)));
}

#[test]
fn profile_list_replies() {
    let mut five: Vec<String> = (1..=5).map(|i| format!("[vgauto] profile slot={i} used=0 saved=0 name=")).collect();
    five.push("[vgauto] end".into());
    let (kind, rows) = profile_list_reply(&five);
    assert!(kind == ProfileListKind::Rows && rows.len() == 5 && rows[4].slot == 5);
    assert_eq!(profile_list_reply(&["[vgauto] unknown profile", "[vgauto] end"]).0, ProfileListKind::Unsupported);
    assert_eq!(profile_list_reply(&["[vgauto] busy", "[vgauto] end"]).0, ProfileListKind::Busy);
    let (kind, rows) = profile_list_reply(&["[vgauto] profile refused db", "[vgauto] end"]);
    assert!(kind == ProfileListKind::Other && rows.is_empty());
    assert_eq!(profile_list_reply(&five[..4]).0, ProfileListKind::Other);
    let mut dup = five.clone();
    dup[4] = dup[0].clone();
    assert_eq!(profile_list_reply(&dup).0, ProfileListKind::Other);
}

#[test]
fn parses_ints_strictly() {
    assert_eq!(parse_int("12"), Some(12));
    assert_eq!(parse_int("-5"), Some(-5));
    assert_eq!(parse_int("+3"), None);
    assert_eq!(parse_int("99999999999"), None);
    assert_eq!(parse_int(""), None);
    assert_eq!(parse_int("-"), None);
}
