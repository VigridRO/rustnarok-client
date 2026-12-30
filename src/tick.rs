//! The game's tick: what moves on between frames besides the drawing. It runs right before each frame is drawn.

use super::*;

impl App {
    /// The game's work at `now` that needs no GPU: sounds, companions, saved window places, units that leave, hits that
    /// land, and the player's walk. Drawing reads what this leaves.
    pub(crate) fn tick(&mut self, now: Instant) {
        let Scene::Game(game) = &mut self.scene else { return };
        let (grf, messages, audio) = (&self.grf, &self.messages, &mut self.audio);
        // The quick slot window shows while the Control tab's Quick Slots switch is on.
        game.hotkeys.quick_window.open = self.graphics.quick_slot;
        // A window that opened goes to the front of the Esc order the frame it shows, as the game puts it there when made.
        game.sync_esc();
        // Vigrid's replies and pushes, to the windows that asked or that a push opens.
        // The Database's pushes first (a new session forgets it, `db open` opens it), then its own replies.
        let db = &mut game.vigrid_db;
        let gacha_now = vigrid_gacha::secs(crate::control::now());
        if let Some(bridge) = &game.vigrid {
            for reply in bridge.take_replies() {
                let push = (reply.req_id == 0).then(|| reply.lines.first().map(String::as_str)).flatten().unwrap_or_default();
                if push.starts_with("[vgauto] hello ok") {
                    db.client.new_session(vigrid_db::now_ms());
                    db.close();
                    db.gallery.forget();
                } else if push == "[vgauto] db open" {
                    db.open();
                } else if game.minimap_window.folk.heard(reply.req_id, &reply.lines, vigrid_db::now_ms()) {
                    continue;
                } else if db.client.owns(reply.req_id) {
                    db.client.on_reply(reply.req_id, &reply.lines, vigrid_db::now_ms());
                    continue;
                }
                // The Auto window's: `[vgauto] open`, its Profiles, and every settings reply, whoever asked.
                game.vigrid_auto.heard(&reply, &mut vigrid_db::BridgeIo(Some(bridge)));
                game.vigrid_quick.heard(&reply);
                game.vigrid_gacha.heard(&reply, gacha_now);
            }
        }
        let ready = game.vigrid.as_ref().is_some_and(|bridge| bridge.state() == vigrid::State::Ready);
        let mut io = vigrid_db::BridgeIo(game.vigrid.as_ref());
        db.client.on_bridge_state(ready, &mut io);
        // The NPCs on the big minimap.
        let shown = &mut game.minimap_window;
        let map = shown.map().to_owned();
        let people = || {
            let map = navigation::navi_map(&self.navi_tables, &map);
            self.navi_tables.npcs.iter().filter(|npc| npc.map == map).map(|npc| (npc.name.clone(), npc.cell.map(i32::from))).collect()
        };
        shown.folk.tick(shown.frame.open.then_some(&map), people, &mut io);
        let me = || {
            let value = |id: u16| game.status.get(&id).copied().unwrap_or(0);
            // As the Status window reads them: base, then bonus.
            let both = |id: u16| value(id) + value(id | net::STATUS_BONUS);
            let [atk, atk2, matk1, matk2, def, def2, mdef, mdef2, hit, flee, flee2] = std::array::from_fn(|place| value(net::STATUS_ATK + place as u16));
            vigrid_db::Me {
                name: game.me.name.clone(),
                map: game.map.clone(),
                job: self.pc_job_names.get(&game.me.job).cloned().unwrap_or_default(),
                level: value(net::STATUS_BASE_LEVEL),
                job_level: value(net::STATUS_JOB_LEVEL),
                exp: [value(net::STATUS_BASE_EXP), value(net::STATUS_NEXT_BASE_EXP)],
                hp: [value(net::STATUS_HP), value(net::STATUS_MAX_HP)],
                sp: [value(net::STATUS_SP), value(net::STATUS_MAX_SP)],
                stats: std::array::from_fn(|place| both(net::STATUS_STR + place as u16)),
                atk: [atk, atk2],
                matk: [matk2, matk1],
                def: [def, def2],
                mdef: [mdef, mdef2],
                hit,
                flee: [flee, flee2],
                zeny: value(net::STATUS_ZENY),
                worn: game
                    .inventory
                    .items
                    .iter()
                    .filter(|item| item.worn & (equipment::GENERAL_PIECES | equipment::COSTUME_PIECES) != 0)
                    .map(|item| vigrid_db::Worn { item: item.clone(), slots: self.items.get(&item.id).map_or(0, |info| info.slots) })
                    .collect(),
                costumes: game.equipment.costumes_shown,
                gear_open: game.equipment.in_view(),
                targets: game.vigrid_auto.target_list(),
            }
        };
        db.sync(me, &self.map_names, &mut io);
        db.client.tick(db.frame.open, &mut io);
        game.vigrid_auto.tick(ready, &mut io);
        game.vigrid_auto.name_maps(|map| vigrid_db::art::map_title(&self.navi_tables, &self.map_names, map));
        // Offline Farm has the character: the game's own connection is gone.
        self.quitting |= game.vigrid_auto.offline.closing.is_some();
        if db.frame.open {
            db.gallery.dress(game.player.look.as_ref());
            db.gallery.list(&self.navi_tables);
            for (&id, unit) in game.units.iter().filter(|(_, unit)| matches!(unit.kind, NPC | NPC_MOB_SPRITE)) {
                db.gallery.meet(id, vigrid_db::art::figure_of(unit.kind, unit.job));
            }
        }
        db.refresh(&self.font, &self.items, |map| vigrid_db::art::place(&self.navi_tables, &self.map_names, grf, map));
        game.vigrid_quick.sync(game.vigrid.as_ref(), db.client.support() != vigrid::db_client::Support::No);
        game.vigrid_gacha.pump(game.vigrid.as_ref(), gacha_now);
        // Names go out one a frame each, as the game asks them: a burst can get a client dropped by a server.
        if let Some(id) = game.unit_names.pump(now) {
            let _ = game.session.ask_name(id);
        }
        if let Some(id) = game.char_name_queue.pump(now) {
            let _ = game.session.ask_char_name(id);
        }
        game.poll_booking();
        game.miss_guide_npc(&self.navi_tables, now);
        // The makers of forged and brewed items anywhere on screen: each one's name asked for once, as the game does.
        let shown = (game.inventory.items.iter().chain(&game.cart.items).chain(&game.storage.items))
            .chain(game.trade.iter().flat_map(|trade| trade.items.iter().flatten()))
            .chain(game.my_shop.iter().flat_map(|shop| shop.goods.iter().map(|good| &good.item)))
            .chain(game.shop.iter().flat_map(|shop| shop.offers.iter().filter_map(|offer| offer.whole.as_ref())))
            .chain(game.mail.letter.iter().flat_map(|letter| &letter.items));
        let found = game.catalog.iter().flat_map(|catalog| catalog.rows.iter().map(|row| &row.cards));
        let makers: Vec<u32> =
            shown.map(|item| &item.cards).chain(found).filter_map(inventory::maker).filter(|maker| !game.char_names.contains_key(maker)).collect();
        for maker in makers {
            game.char_name_queue.want(maker);
        }
        // The refine window's hammering: its sounds as the frames pass, and at its end the result's sound and chat line.
        let zeny = game.status.get(&net::STATUS_ZENY).copied().unwrap_or(0).max(0) as u32;
        let carried = &game.inventory.items;
        let carried_of = |id: u32| carried.iter().filter(|item| item.id == id).map(|item| u32::from(item.amount)).sum::<u32>();
        let cues = game.refine.as_mut().map(|window| window.advance(control::now(), carried_of, zeny)).unwrap_or_default();
        for cue in cues {
            match cue {
                refine::Cue::Sound(file) => {
                    if let Some(audio) = audio.as_mut() {
                        audio.play(grf, file, 1.0);
                    }
                }
                refine::Cue::Chat(id) => game.chat_line(messages.get(id).cloned().unwrap_or_default(), CHAT_ITEM),
            }
        }
        // A grade try's result: its line once the result has played out, the window emptied.
        if let Some(result) = game.grade.as_mut().and_then(|window| window.result_due(control::now()))
            && let Some(&id) = grade::RESULT_LINES.get(result as usize)
        {
            game.chat_line(messages.get(id).cloned().unwrap_or_default(), grade::RESULT_COLOR);
        }
        // The map's ambient sounds, each on its cycle.
        if let Some(audio) = audio.as_mut() {
            let at = actor::world_xz(game.player.position(now));
            for (file, volume) in game.world.ambient.due(at, now) {
                audio.play(grf, &file, volume);
            }
        }
        // The mercenary and the homunculus follow the player unless told otherwise.
        if let Some(id) = game.mercenary.as_ref().map(|hired| hired.id) {
            game.follow_player(id, false, now);
        }
        if let Some(id) = game.homunculus_id {
            game.follow_player(id, true, now);
        }
        // Our pet left standing may say so.
        if let Some(actor) = game.pet_id.and_then(|id| game.units.get(&id))
            && game.pet_idle.due(actor.moving(), now)
            && crate::effects::pick(0, 3) == 0
            && let Some(hunger) = game.pet.as_ref().map(|pet| pet.hunger)
        {
            game.pet_talk(pet::ACT_STAND, hunger);
        }

        // Windows under one of the basic info window's group that collapsed or expanded follow it; where the windows
        // were left is kept for next time.
        game.follow_collapses();
        game.settle_compare();
        game.save_places();
        game.save_small_windows();

        // Bodies that finished dying leave; hits that land make their target flinch.
        game.units.retain(|_, actor| actor.remove_at.is_none_or(|at| at > now));
        // A hit's sound when it lands, at the target.
        let mut hit_sounds = Vec::new();
        for damage in &mut game.damages {
            if damage.start <= now
                && let Some(source) = damage.source.take()
            {
                let target = damage.target.map_or(Some(&game.player), |id| game.units.get(&id));
                let attacker = if source == game.account_id { Some(&game.player) } else { game.units.get(&source) };
                if let Some(target) = target {
                    let lineage = (target.kind == PLAYER).then(|| self.skill_trees.lineage(target.job));
                    let weapon = attacker.and_then(|actor| actor.look.as_ref()).map(|look| self.look_tables.weapon_type(look.weapon));
                    let roll = damage.start.duration_since(game.entered).subsec_nanos() >> 8;
                    let at = target.position(now);
                    let me = game.player.position(now);
                    hit_sounds.push((hit_sound(lineage.as_deref(), weapon, roll), heard(f32::hypot(at[0] - me[0], at[1] - me[1]))));
                }
            }
            if damage.start <= now && damage.flinch.is_some() {
                let motion = damage.flinch.take();
                let target = match damage.target {
                    None => Some(&mut game.player),
                    Some(id) => game.units.get_mut(&id),
                };
                // The flinch stops a walk once its step is done and gets a sitting player up.
                if let Some(target) =
                    target.filter(|target| target.remove_at.is_none() && !target.dead && actor::flinches(target.kind, target.animation(now).0))
                    && let Some(motion) = motion
                {
                    let (_, flinch, _) = actor::combat_actions(target.kind);
                    target.flinch(flinch, now, motion);
                    target.stop_after_step();
                    target.sitting = false;
                    target.stand_ready();
                }
            }
        }
        game.damages.retain(|damage| now < damage.start || now.duration_since(damage.start).as_secs_f32() < damage.kind.duration(damage.amount));
        if let Some(audio) = audio {
            for (sound, volume) in hit_sounds {
                audio.play(grf, &sound, volume);
            }
        }

        // The player walks, and what goes with it follows.
        let walking = game.player.moving();
        game.player.casting = game.casts.contains_key(&None);
        // The test driver's clock can run back on a resume after a step: walks never see a frame earlier than the last,
        // so only a change of the server's clock moves them back.
        let walk_now = now.max(game.walk_clock);
        game.walk_clock = walk_now;
        let player_cell = game.player.update(walk_now);
        game.player.step_companions(actor::world_xz(player_cell), now);
        if walking
            && !game.player.moving()
            && let Some((_, arrived)) = &mut game.pending
        {
            *arrived = Some(now);
        }
    }
}
