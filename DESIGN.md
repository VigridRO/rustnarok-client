---
name: Vigrid RO client
description: Vigrid's skin for rustnarok-client. Navy chrome with a gold hairline around light bodies, after the Vigrid homepage.
colors:
  ink: "#050B18"
  navy: "#0D1A2F"
  navy-lit: "#1C2E4F"
  navy-hover: "#24395F"
  gold: "#D7A957"
  gold-bright: "#F7E3AE"
  gold-deep: "#8A6222"
  gold-tint: "#FBF3E0"
  ice: "#A3F4FF"
  ice-deep: "#0E7C8C"
  danger: "#C4514F"
  success: "#2E9D57"
  text-on-dark: "#F3F5FA"
  muted: "#A7B2C5"
  dim: "#7F8DA6"
  body: "#F3F5FA"
  body-step: "#E4E9F1"
  surface: "#FFFFFF"
  strip: "#EEF1F6"
  track: "#E1E6EE"
  disabled-fill: "#E6E9EF"
  rule: "#C6CFDD"
  row-separator: "#DDE3EC"
  text-on-light: "#0D1A2F"
  hint: "#5F6C84"
typography:
  body:
    fontFamily: "Barlow, Tahoma"
    fontSize: "12px"
    lineHeight: "14px"
  title:
    fontFamily: "Barlow, Tahoma"
    fontSize: "12px"
    lineHeight: "14px"
rounded:
  none: "0px"
  chrome: "2px"
spacing:
  hairline: "1px"
  quick-gap: "4px"
  band: "6px"
components:
  title-bar:
    backgroundColor: "{colors.navy}"
    textColor: "{colors.gold-bright}"
    height: "17px"
  button-text:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.text-on-light}"
    rounded: "{rounded.chrome}"
    height: "20px"
  button-text-hover:
    backgroundColor: "{colors.gold-bright}"
    textColor: "{colors.text-on-light}"
  button-text-pressed:
    backgroundColor: "{colors.gold}"
    textColor: "{colors.text-on-light}"
  button-filled:
    backgroundColor: "{colors.navy}"
    textColor: "{colors.surface}"
    rounded: "{rounded.none}"
    height: "26px"
  button-filled-hover:
    backgroundColor: "{colors.navy-hover}"
    textColor: "{colors.surface}"
  switch-on:
    backgroundColor: "{colors.navy}"
    textColor: "{colors.surface}"
    width: "64px"
    height: "28px"
  switch-off:
    backgroundColor: "{colors.row-separator}"
    textColor: "{colors.text-on-light}"
  button-filled-disabled:
    backgroundColor: "{colors.muted}"
    textColor: "{colors.surface}"
  list-row-hover:
    backgroundColor: "{colors.gold-tint}"
    textColor: "{colors.text-on-light}"
  quick-tile:
    backgroundColor: "{colors.navy}"
    size: "44px"
  auto-status-panel:
    backgroundColor: "{colors.navy}"
    textColor: "{colors.text-on-dark}"
    width: "112px"
    height: "44px"
---

# Design System: Vigrid RO client

## Overview

**Creative North Star: "Night Watch"** (working name, not yet confirmed by the owner)

The Vigrid skin puts the homepage's identity on a native wgpu game client: dark navy chrome, a thin gold line along
every title bar, and light bodies inside it so the game's own dark text stays readable. Everything is a flat fill or a
1 px line, drawn in Rust (`examples/vigrid_skin.rs` for the skin bitmaps, `src/ui/vigrid_paint.rs` for the code-drawn
Vigrid windows). The renderer has no gradients, tints, rotation or rounded shapes, so the system is built from
rectangles.

It is calm on purpose. Players leave Auto running for hours, so only one colour, ice, means "something is running",
and it only appears for that.

**Key Characteristics:**
- Navy frame, light body.
- One gold hairline on top of every title bar; light-gold titles.
- Ice is used only for Auto running.
- Flat fills; depth only from 1 px lit and shade rows.
- One 12 px font (Barlow); bold is the font thickened by 1 px.

## Colors

Deep navy and ink for chrome, gold for the identity line and what the pointer is on, cool slate for light grounds,
and ice kept back for one meaning.

### Primary
- **Ink** (`ink`): the title bar's bottom line, the skin titles' text shadow, the Quick bar's tile and panel frames.
- **Vigrid Navy** (`navy`): title bars, window frames, scroll arrows and thumbs, filled buttons, the Quick bar tiles
  and panel. On light bodies the same value is the text colour (`text-on-light`).
- **Lit Navy** (`navy-lit`): the title bar's second row, under the gold hairline.
- **Hover Navy** (`navy-hover`): the title buttons' hover disc; filled buttons, switches and links under the pointer.

### Secondary
- **Vigrid Gold** (`gold`): the 1 px hairline on top of every title bar and on the bar switch; a pressed text button;
  the scroll thumb's glint; the Quick panel's hairline while Auto is off.
- **Light Gold** (`gold-bright`): window titles, hovered title-button glyphs, hovered text buttons, the bar-switch
  digit, the hotkey bar's hover (at alpha 0xA0).
- **Deep Gold** (`gold-deep`): hovered and pressed button outlines; the Database's gold labels.
- **Gold Tint** (`gold-tint`): a list row or light button under the pointer.

### Tertiary
- **Ice** (`ice`): Auto running, and nothing else. The Quick panel's 6 px band, filled mark and "Auto on" line.
- **Deep Ice** (`ice-deep`): the same meaning on light bodies, where ice would not read (the Auto window's Log status
  line while running).
- **Danger** (`danger`) and **Success** (`success`): result notes in the Auto and Database windows. The words carry
  the meaning; the colour backs them up.

### Neutral
- **Text on dark** (`text-on-dark`), **Muted** (`muted`), **Dim** (`dim`): text levels on navy. Dim also marks
  "can't run" and "connecting" on the Quick panel, and switched-off button outlines.
- **Body** (`body`), **Body step** (`body-step`), **Surface** (`surface`), **Strip** (`strip`): light grounds: the
  window body, a footer or tab ground, a panel or text button, a code-drawn scroll bar or band.
- **Track** (`track`), **Disabled fill** (`disabled-fill`): the skin's scroll track and a band's lower half; a
  switched-off text button.
- **Rule** (`rule`), **Row separator** (`row-separator`): 1 px lines on light grounds.
- **Text on light** (`text-on-light`), **Hint** (`hint`).

### Named Rules
**The Ice Means Running Rule.** Ice (and deep ice on light bodies) is used only for Auto running. No other state,
link, focus or decoration uses it.

**The Light Stays Light Rule.** `recolour` maps the game's greys onto the slate ramp by lightness and its blues onto
navy (dark) or a light slate blue (light). A light stock picture never turns dark, because the game's dark text is
drawn over it.

## Typography

**Body Font:** Barlow (with Tahoma and the system fonts behind it for missing glyphs)

**Character:** One plain sans at one size. The renderer has one font slot, so hierarchy comes from bold, colour and
placement, not size.

### Hierarchy
- **Title** (bold, 12 px): window titles in light gold on the navy bar with an ink shadow; section titles in navy.
- **Body** (regular, 12 px, 14 px line): everything else. Bold is the same face drawn again 1 px to the right.

Barlow is a player's font choice: its `.ttf` files go in `System/Font/` (gitignored), and the `graphics` settings file
keeps the font's name on line 2 and the skin's on line 3. Cinzel display titles are a known gap (see Do's and Don'ts).

## Layout

Windows keep the stock RO places, sizes and behaviour; the skin changes the look, not the layout. Skin pieces are
drawn at the stock sizes: 17 px title bars, 11 by 11 title buttons, text buttons in 6 by 20 pieces, 21 and 29 px
footers, 13 px scroll bars, the 10 by 26 hotkey-bar switch. Stretched pictures (the menu glass in `basic_info.rs`) are
cut into 8 px ends and a middle, so they stretch with sharp edges.

The Quick bar is a 112 by 44 px Auto status panel, then 44 px button tiles, 4 px apart.

## Elevation & Depth

Flat. No box shadows and no gradients; the skin's titles keep a 1 px ink text shadow (the code-drawn bar has none). Depth comes only from 1 px rows: the lit row under a title bar's hairline, the ink
line under it, a text button's shade row. Where Caravan had a gradient (the Auto window's section bands), the build
uses two flat fills (`strip` over `track`).

## Shapes

Rectangles. The only rounding is a 2 px corner keyed out of skin chrome (title bar ends, text buttons, footers, scroll
arrows and thumb ends). Everything drawn in code has square corners, including the code-drawn title bar.

## Components

### Title bar
17 px navy, a 1 px gold hairline on the top row, then a lit row, then 1 px ink at the bottom; the title in bold light
gold (with an ink text shadow on the skin's bars). The skin's bars round their top corners and turn the hairline down the curve. The code-drawn
bar (`vigrid_paint::title_bar`) is the same navy, hairline and title, square-cornered, without the lit row or shadow. Title buttons are muted glyphs;
under the pointer they turn light gold on a hover-navy disc.

### Buttons
- **Text button (skin):** white with a navy outline and a rule shade row; hover light gold with a deep-gold outline;
  pressed gold; disabled `disabled-fill` with a dim outline. Labels stay the game's dark text.
- **Filled button (code-drawn):** navy, white label; `navy-hover` under the pointer; disabled muted.
- **Links:** navy, underlined; `navy-hover` under the pointer.

### Switch (Auto window)
64 by 28 px. ON: navy fill (`navy-hover` under the pointer), bold white "ON", a white 22 px knob on the right. OFF: `row-separator` fill, a 1 px navy outline, bold navy
"OFF", the knob on the left. The word and knob side say the state, not only the colour.

### Scroll bars
Light track between rules, navy arrows with a light 2 px chevron, a navy thumb with a 3 px gold glint at each end.

### Auto status panel (signature)
Left of the Quick bar's buttons, so Auto's state reads from across the room. A navy panel in a 1 px ink frame, two
lines (state, then time or reason in muted):
- **On:** a 6 px ice band across the top, a filled 10 px ice square, "Auto on" in ice, then the run time ("42m").
- **Off:** a 1 px gold hairline, a hollow dim square, "Auto off" in text-on-dark, "Ready".
- **Can't run here / connecting:** a 1 px dim hairline, a hollow dim square, the lines in muted.

The panel only drags. The buttons sit on navy tiles in ink frames so the bar reads as one strip; their pictures are
Vigrid's own art from `vigrid_ui.grf`.

## Do's and Don'ts

### Do:
- **Do** frame windows in navy around a light body, and give every title bar the 1 px gold hairline and a light-gold
  title.
- **Do** tell every state in words or shape as well as colour (filled vs hollow mark, ON/OFF text, knob side).
- **Do** keep ice for Auto running; use deep ice for the same meaning on light grounds.
- **Do** produce the skin with `cargo run --release --example vigrid_skin -- Skin/Vigrid --from <DATA.INI>`. `Skin/`
  and `System/` are gitignored: no game data in git.
- **Do** leave the Gacha window (its own hand-painted navy and gold machine, pixel-tested), the chat box and in-game
  art as they are.

### Don't:
- **Don't** use ice or deep ice for anything but Auto running.
- **Don't** add gradients or bevels in code-drawn pieces; use flat fills and 1 px rows. The Gacha's own painter
  (rounded gradients) is the exception and stays its own world.
- **Don't** let a recolour turn a light ground dark under the game's dark text.
- **Don't** draw new UI with system display faces in place of Cinzel; titles stay Barlow bold until the renderer has a
  second font slot.

The Quick bar's Stop and Config icons are gilded by the skin build (`gild_quick_icons` in `examples/vigrid_skin.rs`):
Stop's red glow and swords and Config's bright-blue ring become the homepage gold at their own lightness, so nothing
red or bright blue sits on screen through a healthy Auto session and ice stays the bar's only cool accent. Start stays
green (ready, press to go). Approved by the owner on 2026-12-19 from the client's own screenshots.

Open, not yet in the system: the status panel's fixed 112 px width (needs sizing from its strings when Malay text
lands); Cinzel titles.
