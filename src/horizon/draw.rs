//! The reworked inventory window: drawing and the slot-mapping helpers.

use crate::core::{layout::Rect, Layout};
use mod_api::{
    ClientHost, DrawContext, GuiEntity, GuiEntityLook, GuiEntityView, ItemStack, MenuSlotBacking,
    MenuSlotKind,
};

/// The empty-slot background tint.
const SLOT_BG: u32 = 0x8800_0000;
/// The slot border tint.
const SLOT_BORDER: u32 = 0xFF3C_3C3C;
/// The reserved-tab text tint.
const RESERVED_TINT: u32 = 0xFF8A_8A8A;
/// The active tab underline.
const ACTIVE_LINE: u32 = 0xFF55_FFAA;
/// The diagnostics line tint.
const DIAG_TINT: u32 = 0xFF55_FFAA;

/// A player-menu slot as the layout sees it: the storage index and its
/// index in menu order (what `MenuRef::click` takes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MenuSlot {
    pub player_index: u32,
    pub menu_index: usize,
}

/// The player-menu storage-index → menu-order mapping, from `slot_kinds`.
pub(crate) fn slot_map(host: &dyn ClientHost, menu: &mod_api::MenuRef) -> Vec<MenuSlot> {
    menu.slot_kinds(host)
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .filter_map(|(menu_index, kind)| match kind {
            MenuSlotKind::Player(index) => Some(MenuSlot {
                player_index: index,
                menu_index,
            }),
            _ => None,
        })
        .collect()
}

/// The menu-order index of storage index `player_index`.
pub(crate) fn menu_index_of(map: &[MenuSlot], player_index: u32) -> Option<usize> {
    map.iter()
        .find(|slot| slot.player_index == player_index)
        .map(|slot| slot.menu_index)
}

/// The stacks by storage index. On the client the source is the underlying
/// menu: `slot_backing` answers `Player(index)` for the inventory menu in
/// full, and `slot` answers every such slot. The indexed server read is the
/// fallback (it answers nothing on a client).
pub(crate) fn inventory_map(host: &dyn ClientHost) -> Vec<(u32, Option<ItemStack>)> {
    let Some(player) = host.local_player() else {
        return Vec::new();
    };
    let menu = player
        .container_menu(host)
        .or_else(|| host.screen_menu());
    if let Some(menu) = &menu {
        if let Some(count) = menu.slot_count(host) {
            let mut out = Vec::new();
            for index in 0..count {
                if let Some(MenuSlotBacking::Player(storage)) = menu.slot_backing(host, index) {
                    match menu.slot(host, index) {
                        Some(Some(stack)) => out.push((storage as u32, Some(stack))),
                        Some(None) => out.push((storage as u32, None)),
                        None => {}
                    }
                }
            }
            if !out.is_empty() {
                return out;
            }
        }
    }
    player
        .inventory_slots(host)
        .map(|slots| {
            slots
                .into_iter()
                .map(|(index, stack)| (index, Some(stack)))
                .collect()
        })
        .unwrap_or_default()
}

/// The stack shown in storage index `player_index`.
pub(crate) fn stack_in(
    map: &[(u32, Option<ItemStack>)],
    player_index: u32,
) -> Option<&ItemStack> {
    map.iter()
        .find(|(index, _)| *index == player_index)
        .and_then(|(_, stack)| stack.as_ref())
}

/// The carried (cursor) stack, when a menu handle is available.
pub(crate) fn carried(host: &dyn ClientHost, menu: &mod_api::MenuRef) -> Option<ItemStack> {
    match menu.carried(host) {
        Some(Some(stack)) => Some(stack),
        _ => None,
    }
}

/// `fill` takes `[x, y, width, height]`; the layout speaks in corner rects.
/// This converts one to the other, the only place the two vocabularies meet.
fn wh(rect: Rect) -> [f32; 4] {
    [rect[0], rect[1], rect[2] - rect[0], rect[3] - rect[1]]
}

/// Draws one 16 px slot box with its stack.
fn draw_slot(draw: &mut dyn DrawContext, rect: Rect, stack: Option<&ItemStack>) {
    draw.fill(wh(rect), SLOT_BG);
    let [x0, y0, x1, y1] = rect;
    let w = x1 - x0;
    let h = y1 - y0;
    draw.fill([x0, y0, w, 1.0], SLOT_BORDER);
    draw.fill([x0, y1 - 1.0, w, 1.0], SLOT_BORDER);
    draw.fill([x0, y0, 1.0, h], SLOT_BORDER);
    draw.fill([x1 - 1.0, y0, 1.0, h], SLOT_BORDER);
    if let Some(stack) = stack {
        draw.gui_draw_item_with(stack, [x0, y0], None);
    }
}

/// Draws the whole reworked window. Nothing early-returns: every stage draws
/// what it can, so a broken read shows up as a missing part, not an empty
/// window.
pub(crate) fn draw_window(draw: &mut dyn DrawContext, host: &dyn ClientHost, cursor: [f32; 2]) {
    let size = draw.size();
    let layout = Layout::new(size);
    let player = host.local_player();
    let inv = inventory_map(host);
    // The live menu, when the game gives us one (clicks need it; drawing
    // does not — the inventory is read directly above).
    let menu = player
        .as_ref()
        .and_then(|player| player.container_menu(host))
        .or_else(|| host.screen_menu());
    // A semi-transparent dim over the whole screen, vanilla-style: the world
    // stays visible (monsters included) behind the window. The vanilla
    // inventory rendered before this post hook; the dim keeps its visuals
    // from standing out, and the opaque panel underfill below hides the part
    // that matters (its slots and items, which sit inside our panel's area).
    draw.fill([0.0, 0.0, size[0], size[1]], 0x78_000000);
    // An opaque underfill slightly larger than the panel: the vanilla panel
    // and its slots hide under it even if draw_menu_background is
    // translucent, and it doubles as the panel's border.
    draw.fill(
        [
            layout.panel[0] - 8.0,
            layout.panel[1] - 8.0,
            layout.panel[2] - layout.panel[0] + 16.0,
            layout.panel[3] - layout.panel[1] + 16.0,
        ],
        0xFF_101014,
    );
    // The panel and the tab strip.
    draw.draw_menu_background(wh(layout.panel), false);
    for (index, tab) in layout.tabs.iter().enumerate() {
        let active = index == 0;
        draw.fill(wh(tab.rect), if active { 0xFF2B_2B2B } else { 0xFF1B_1B1B });
        if active {
            draw.fill(
                [tab.rect[0], tab.rect[3] - 2.0, tab.rect[2] - tab.rect[0], 2.0],
                ACTIVE_LINE,
            );
        }
        let label = if active {
            "Inventory"
        } else {
            crate::core::reserved_label()
        };
        let tint = if active { 0xFFEE_EEEE } else { RESERVED_TINT };
        let width = draw.text_width(label);
        let center = [
            (tab.rect[0] + tab.rect[2]) / 2.0 - width / 2.0,
            (tab.rect[1] + tab.rect[3]) / 2.0 - 5.0,
        ];
        draw.text(label, center, tint, true);
    }

    // The character preview, following the mouse like vanilla's.
    if let Some(player) = &player {
        let _ = draw.entity(
            &GuiEntity::Existing(player.entity()),
            GuiEntityView::new(layout.player_box, 30.0, 0.0625, GuiEntityLook::At(cursor)),
        );
    }

    // Equipment and inventory slots.
    for slot in &layout.slots {
        let stack = stack_in(&inv, slot.player_index);
        draw_slot(draw, slot.rect, stack);
    }

    // The carried stack at the cursor.
    if let Some(menu) = &menu {
        if let Some(stack) = carried(host, menu) {
            draw.gui_draw_item_with(&stack, [cursor[0] - 8.0, cursor[1] - 8.0], None);
        }
    }

    // The tooltip for the slot under the cursor (needs the menu for the name).
    let map = menu.as_ref().map(|menu| slot_map(host, menu));
    if let Some(menu) = &menu {
        if let Some(player_index) = layout.slot_at(cursor) {
            if let Some(menu_index) = menu_index_of(map.as_deref().unwrap_or(&[]), player_index) {
                if let Some(Some(stack)) = menu.slot(host, menu_index) {
                    if let Ok(name) = host.hover_name_text(&stack) {
                        let _ = draw.gui_tooltip(&[name], [cursor[0] + 12.0, cursor[1] - 8.0]);
                    }
                }
            }
        }
    }

    // Diagnostics last, so nothing paints over the line.
    diagnostics(draw, host, menu.as_ref(), &inv, size);
}

/// One-line diagnostics, printed once per screen open (and then every 300th
/// frame): what the game gave us, so a wrong-draw report can be pinned down.
/// The same line is drawn on the window itself, so the player can read it
/// without the launcher console.
fn diagnostics(
    draw: &mut dyn DrawContext,
    host: &dyn ClientHost,
    menu: Option<&mod_api::MenuRef>,
    inv: &[(u32, Option<ItemStack>)],
    size: [f32; 2],
) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static FRAME: AtomicU64 = AtomicU64::new(0);
    let frame = FRAME.fetch_add(1, Ordering::Relaxed);
    let _ = frame;
    let menu_state = match menu {
        Some(menu) => match menu.slot_kinds(host) {
            Some(kinds) => {
                let player_kinds = kinds
                    .iter()
                    .filter(|kind| matches!(kind, MenuSlotKind::Player(_)))
                    .count();
                format!("menu={} kinds={} player={}", kinds.len(), player_kinds, kinds.len())
            }
            None => "menu=Some(kinds=None)".to_owned(),
        },
        None => "menu=None".to_owned(),
    };
    let filled = inv.iter().filter(|(_, stack)| stack.is_some()).count();
    // Console output once per 100 frames (the launcher log would otherwise
    // flood); the on-screen line stays every frame.
    if frame % 100 == 0 {
        println!(
            "ruprofile[diag]: gui={:?} {} inv={} filled={}",
            size,
            menu_state,
            inv.len(),
            filled,
        );
    }
    let line = format!(
        "diag: gui {:.0}x{:.0} | {} | inv {} | filled {} | screen {:?}",
        size[0],
        size[1],
        menu_state,
        inv.len(),
        filled,
        host.mod_screen()
    );
    let _ = draw.text(&line, [6.0, 4.0], 0xFFFF_FFFF, true);
}
