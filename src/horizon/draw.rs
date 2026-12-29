//! The reworked inventory window: drawing and the slot-mapping helpers.

use crate::core::{layout::Rect, Layout};
use mod_api::{
    ClientHost, DrawContext, GuiEntity, GuiEntityLook, GuiEntityView, ItemStack, MenuSlotKind,
    Text,
};

/// The empty-slot background tint.
const SLOT_BG: u32 = 0x8800_0000;
/// The slot border tint.
const SLOT_BORDER: u32 = 0xFF3C_3C3C;
/// The reserved-tab text tint.
const RESERVED_TINT: u32 = 0xFF8A_8A8A;
/// The active tab underline.
const ACTIVE_LINE: u32 = 0xFF55_FFAA;

/// A player-menu slot as the layout sees it: the storage index and its
/// index in menu order (what `MenuRef::click` takes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MenuSlot {
    pub player_index: u32,
    pub menu_index: usize,
}

/// The player-menu storage-index в†’ menu-order mapping, from `slot_kinds`
/// (which answers under a mod screen replacing the inventory).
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

/// The stack in storage index `player_index`, via the mapping.
pub(crate) fn stack_at(
    host: &dyn ClientHost,
    menu: &mod_api::MenuRef,
    map: &[MenuSlot],
    player_index: u32,
) -> Option<Option<ItemStack>> {
    let menu_index = menu_index_of(map, player_index)?;
    menu.slot(host, menu_index)
}

/// The carried (cursor) stack.
pub(crate) fn carried(host: &dyn ClientHost, menu: &mod_api::MenuRef) -> Option<ItemStack> {
    match menu.carried(host) {
        Some(Some(stack)) => Some(stack),
        _ => None,
    }
}

/// Draws one 16 px slot box with its stack.
fn draw_slot(draw: &mut dyn DrawContext, rect: Rect, stack: Option<&ItemStack>) {
    draw.fill(rect, SLOT_BG);
    let [x0, y0, x1, y1] = rect;
    draw.fill([x0, y0, x1, y0 + 1.0], SLOT_BORDER);
    draw.fill([x0, y1 - 1.0, x1, y1], SLOT_BORDER);
    draw.fill([x0, y0, x0 + 1.0, y1], SLOT_BORDER);
    draw.fill([x1 - 1.0, y0, x1, y1], SLOT_BORDER);
    if let Some(stack) = stack {
        draw.gui_draw_item_with(stack, [x0, y0], None);
    }
}

/// Draws the whole reworked window.
pub(crate) fn draw_window(
    draw: &mut dyn DrawContext,
    host: &dyn ClientHost,
    cursor: [f32; 2],
) {
    let size = draw.size();
    let layout = Layout::new(size);
    let Some(player) = host.local_player() else { return };
    let Some(menu) = player.container_menu(host) else { return };
    let map = slot_map(host, &menu);
    diagnostics(draw, host, &menu, &map, size);

    // The panel and the tab strip.
    draw.draw_menu_background(layout.panel, false);
    for (index, tab) in layout.tabs.iter().enumerate() {
        let active = index == 0;
        draw.fill(tab.rect, if active { 0xFF2B_2B2B } else { 0xFF1B_1B1B });
        if active {
            draw.fill(
                [tab.rect[0], tab.rect[3] - 2.0, tab.rect[2], tab.rect[3]],
                ACTIVE_LINE,
            );
        }
        let label = if active { "Inventory" } else { crate::core::reserved_label() };
        let tint = if active { 0xFFEE_EEEE } else { RESERVED_TINT };
        let width = draw.text_width(label);
        let center = [
            (tab.rect[0] + tab.rect[2]) / 2.0 - width / 2.0,
            (tab.rect[1] + tab.rect[3]) / 2.0 - 5.0,
        ];
        draw.text(label, center, tint, true);
    }

    // The character preview, following the mouse like vanilla's.
    let _ = draw.entity(
        &GuiEntity::Existing(player.entity()),
        GuiEntityView::new(layout.player_box, 30.0, 0.0625, GuiEntityLook::At(cursor)),
    );

    // Equipment and inventory slots.
    for slot in &layout.slots {
        let stack = stack_at(host, &menu, &map, slot.player_index);
        draw_slot(draw, slot.rect, stack.as_ref().and_then(|s| s.as_ref()));
    }

    // The carried stack at the cursor.
    if let Some(stack) = carried(host, &menu) {
        draw.gui_draw_item_with(&stack, [cursor[0] - 8.0, cursor[1] - 8.0], None);
    }

    // The tooltip for the slot under the cursor.
    if let Some(player_index) = layout.slot_at(cursor) {
        if let Some(lines) = tooltip_for(host, &menu, &map, player_index) {
            let _ = draw.gui_tooltip(&lines, [cursor[0] + 12.0, cursor[1] - 8.0]);
        }
    }
}

/// One-line diagnostics, printed once per screen open (and then every 300th
/// frame): what the game gave us, so a wrong-draw report can be pinned down.
fn diagnostics(
    draw: &mut dyn DrawContext,
    host: &dyn ClientHost,
    menu: &mod_api::MenuRef,
    map: &[MenuSlot],
    size: [f32; 2],
) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static FRAME: AtomicU64 = AtomicU64::new(0);
    let frame = FRAME.fetch_add(1, Ordering::Relaxed);
    if frame != 0 && frame % 300 != 1 {
        return;
    }
    let kinds = menu.slot_kinds(host).unwrap_or_default();
    let player_kinds = kinds
        .iter()
        .filter(|kind| matches!(kind, mod_api::MenuSlotKind::Player(_)))
        .count();
    let filled = map
        .iter()
        .filter_map(|slot| menu.slot(host, slot.menu_index))
        .filter(|stack| stack.is_some())
        .count();
    println!(
        "ruprofile[diag]: gui={:?} kinds={} player_kinds={} map={} filled={} playing={} screen={:?}",
        size,
        kinds.len(),
        player_kinds,
        map.len(),
        filled,
        host.playing(),
        host.mod_screen(),
    );
}

/// The tooltip lines for the slot under the cursor.
fn tooltip_for(
    host: &dyn ClientHost,
    menu: &mod_api::MenuRef,
    map: &[MenuSlot],
    player_index: u32,
) -> Option<Vec<Text>> {
    let stack = stack_at(host, menu, map, player_index)??;
    let name = host.hover_name_text(&stack).ok()?;
    Some(vec![name])
}
