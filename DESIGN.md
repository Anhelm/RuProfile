# RuProfile — design

A **client-side** mod that replaces Horizon's character/inventory window (the `E`/`У`
key) with a reworked layout: character preview, equipment slots, the full inventory,
and a tab bar with reserved space for future tabs. Third-party reference: the vanilla
inventory-with-sidebar look (curseforge `vanillainventory` screenshot).

## Platform pins (same build as the other Ru* mods)

| Item | Value |
|---|---|
| API contract | `api = "0.2"` |
| Game pin | `horizon = "32847fd831fbc510add5a2596e3350a8df2d0790"` |
| Mixins pin | `mixins = "4b21053b491513f3991272cca1898e39889de06c"` |
| Mod id | `ruprofile` (the screen id) |
| Side | client |

## How the replacement works

1. **`screen_opening`** — when the game is about to open the *player's own* inventory
   screen (`new.id == "inventory"`, `menu == None`, `title == None`, `slots == 36` —
   container screens, the creative screen and stations pass through untouched),
   answer `ScreenOpening::ModScreen`. The mod's own screen opens instead; Escape
   closes it (mod-screen standard behaviour).
2. **`screen_render_post`** — while `host.mod_screen() == Some("ruprofile")`, the mod
   draws the whole window with `DrawContext`:
   * `draw_menu_background` panel, a tab strip (one active tab + reserved tabs),
   * the **character preview** with `draw.entity(GuiEntity::Existing(player),
     GuiEntityView { look: At(mouse), size: 30, offset_y: 0.0625 })` — the same
     mouse-following render vanilla's inventory uses;
   * **equipment slots** (head, chest, legs, feet, offhand) and the 9×3 main
     inventory + hotbar, each drawn with `gui_draw_item_with`;
   * the carried stack at the cursor and vanilla-style tooltips via `gui_tooltip`.
3. **Input hooks** (`screen_mouse_button_pressed/released/dragged_pre`,
   `screen_key_pressed_pre`, `screen_char_typed_pre`) — while the screen is open they
   route the input back into the real inventory menu with `MenuRef::click`:
   `Pickup`, `QuickMove` (shift-click), `Swap` (number keys), `Throw` (Q). The server
   sees normal container clicks; prediction and corrections behave exactly as vanilla.
4. Pressing `E` on the screen closes it (vanilla parity).

## Slot mapping

`MenuRef::slot_kinds(host)` classifies the player menu's slots (works under a mod
screen replacing the inventory): `MenuSlotKind::Player(k)` gives the storage index —
main `9..=35`, hotbar `0..=8`, armour `36..=39` (feet→head), offhand `40`. The layout
maps those indices to screen boxes; clicks translate a box back to its menu order
index. The 2×2 crafting grid (menu slots `0..=4`) is intentionally not shown in v1
(crafting works as before through the crafting table); its slots stay hidden.

## Layout (GUI pixels, panel 300×200 centred)

```text
[ Inventory ] [ reserved ] [ reserved ]          ← tab strip above the panel
┌──────────────────────────────────────────┐
│ ┌────────┐ H                             │
│ │ player │ C   ┌── 9×3 main inventory ──┐│
│ │  (3D,  │ L   └────────────────────────┘│
│ │ follows│ F                             │
│ │ mouse) │ O   ┌── hotbar ──────────────┘│
│ └────────┘                               │
└──────────────────────────────────────────┘
```

* player box 72×150 on the left (`GuiEntityView`);
* equipment column beside it: head, chest, legs, feet, offhand (18 px pitch);
* 9×3 main grid and the hotbar on the right (18 px pitch, 16 px items);
* the tab strip keeps a third of its width unused so future tabs (quests, skills,
  cosmetics…) drop in without a re-layout.

## Future tabs (reserved)

The tab bar and the layout reserve the right half of the tab strip and a bottom
strip of the panel. New tabs plug in by adding a `Tab` variant and content blocks —
no geometry rework.

## Testing

Pure-layout core (`core/layout.rs`): panel/tabs geometry, player-index → box
mapping, hit tests (slot under the cursor, tab under the cursor), click → `MenuClick`
translation (button, shift, number keys), tooltip text choice. Everything unit
tested without a game; the drawing glue compiles against the SDK (`cargo check`).
