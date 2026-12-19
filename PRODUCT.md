# Product

<!-- impeccable:product-schema 1 -->

## Platform

desktop

A native Windows game client (Rust, winit + wgpu). Developed and tested on Linux/WSL; players run it on Windows PCs.
Not a web app: no browser, no CSS, no DOM.

## Users

Players of Vigrid RO, a Ragnarok Online private server based in Malaysia (ro.vigrid.my). Confirmed by Razi, 2026-12-19:

- They play on Windows PCs, many of them older or low-end machines.
- Many read Malay; the interface must work for Malay speakers and for mixed English/Malay text.
- Many leave Vigrid's server-side Auto running for hours (long AFK sessions), so its state has to read at a glance from
  across the room, and nothing should demand attention while it runs.

## Product Purpose

The client Vigrid players download to play Vigrid RO. rustnarok-client (a from-scratch Rust RO client, forked from
kindraywind/rustnarok-client) is to **replace Caravan** (a recompiled official 2026-02-19 Ragexe) as Vigrid's client
(Razi, 2026-12-19). The reason to switch: rustnarok's windows are code Vigrid owns, so Vigrid can have its own interface
instead of the official client's.

Success: players feel the client is Vigrid's own, more polished than the stock RO client, and it runs at least as well
as Caravan on their machines.

## Positioning

The only RO client with an interface designed around Vigrid's own systems (server-side Auto, the item/monster Database,
Gacha) and Vigrid's identity, instead of the official client with Vigrid windows bolted on.

## Operating Context

- Server: Vigrid's rathena fork, PACKETVER 20260219. Vigrid's own windows talk to the map server over the Vigrid bridge
  (packets 0x0F10/11/12, a key=value text protocol). Local staging: Docker `vigrid0219-*` at 127.0.0.1:7900.
- Game data: the player's Vigrid data folder (DATA.INI listing vigrid.grf, vigrid_ui.grf, data.grf, …). The stock
  windows' pictures come from the official data; Vigrid's from vigrid_ui.grf.
- Vigrid's windows: Quick bar (Start/Stop Auto, Config, Database), Auto (7 working tabs + MVP Hunt and Offline
  placeholders), Database, Gacha. Everything else is a stock RO window rebuilt in Rust (inventory, skills, chat, …).

## Capabilities and Constraints

- Renderer limits today: one 12 px font; sprites are a texture drawn at a place and size, with no part-of-texture
  drawing, tint, rotation, gradients or rounded shapes. Richer looks are painted on the CPU into a texture
  (`src/vigrid_paint.rs`, the Gacha's cached painter). Any new visual language must be buildable on that, or extend it.
- Performance is a hard constraint (low-end PCs): no per-frame CPU repaint of large areas; cache and repaint only what
  changed.
- Each new window is wired in at ~7 upstream files (see AGENTS.md "A new window").
- Upstream is someone else's repository: the Vigrid branch is never pushed there.
- Undecided: whether the redesign replaces the stock windows' pictures entirely or reskins them; how Malay text is
  supplied (data msgstringtable vs. client strings).

## Brand Commitments

- Name: **Vigrid RO**.
- The client follows the identity of the Vigrid homepage (/home/razi/vigrid-homepage), confirmed by Razi as binding
  2026-12-19: deep navy grounds (#050b18, #0a1120, #0d1a2f), gold (#d7a957, deep #8a6222, light #f7e3ae), an ice-blue
  accent (#a3f4ff), muted blue-greys (#97b5da, #7f8da6, #a7b2c5), a red (#c4514f); display face Cinzel, body face Barlow.
- Brand assets: /home/razi/vigrid-homepage/public/assets (logo.png, emblem.png, brand.png, atmosphere.png, hero.png),
  and Vigrid's in-game art in vigrid_ui.grf (the Auto window's banner, the Quick bar icons).

## Evidence on Hand

- Working Vigrid windows on branch `vigrid-quick-spike`, each seen working live against staging.
- Caravan's versions of the same windows (/home/razi/caravan, `Port/vigrid/`) as the behaviour reference.
- No player research, usage data or testimonials exist; do not invent them.

## Product Principles

1. Vigrid's, not Gravity's: every window should feel like part of one Vigrid product, the same one as the homepage.
2. Glanceable during AFK: Auto's state and the player's vitals read instantly and stay calm while nothing needs doing.
3. Runs on the weakest PC a player has: looks are never bought with frame time.
4. Familiar to RO players: windows keep the places, shortcuts and behaviour veterans expect; the look changes, the
   muscle memory doesn't.
5. Works in Malay and English without cramped or clipped text.

## Accessibility & Inclusion

- Text must stay legible on low-resolution screens and over busy map scenes (contrast against the world behind
  see-through panels).
- Status must not be told by colour alone (Auto on/off, buffs, warnings).
