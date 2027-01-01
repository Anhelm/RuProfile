//! Input routing over the open vanilla inventory: slot clicks, hotbar swaps.
//!
//! The vanilla inventory screen is open natively (its menu is live), so the
//! `screen_*_pre` hooks fire over it: a press inside one of the drawn slot
//! boxes is cancelled and re-queued as the container click of the player slot
//! that box displays, submitted by the next client tick through
//! `screen_menu()` — the live menu, whose clicks the game accepts.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use crate::core::{press_action, ClickInput, Layout, MenuAction};
use mod_api::{ClientHost, Flow, MenuClick};

/// Menu clicks queued by the input hooks for the next tick.
static QUEUE: Mutex<Vec<MenuClick>> = Mutex::new(Vec::new());
/// Monotonic click tag, echoed in the diag line.
static CLICK_TAG: AtomicU64 = AtomicU64::new(0);

/// The last known window size, refreshed every frame by the render hook.
static WINDOW_SIZE: Mutex<[f32; 2]> = Mutex::new([854.0, 480.0]);

/// Notes the window size from the render pass.
pub(crate) fn note_size(size: [f32; 2]) {
    *WINDOW_SIZE.lock().unwrap_or_else(|e| e.into_inner()) = size;
}

/// Prints a diagnostic line only when it differs from the previous one (the
/// diag log would otherwise flood once per frame).
fn note(line: &str) {
    let mut last = LAST_DIAG.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_deref() != Some(line) {
        println!("ruprofile[click]: {line}");
        *last = Some(line.to_owned());
    }
}

static LAST_DIAG: Mutex<Option<String>> = Mutex::new(None);

/// Drains the queue into the live inventory menu; the tick hook calls this.
pub(crate) fn flush(host: &mut dyn ClientHost) {
    let clicks = std::mem::take(&mut *QUEUE.lock().unwrap_or_else(|e| e.into_inner()));
    if clicks.is_empty() {
        return;
    }
    let Some(menu) = host.screen_menu() else {
        note(&format!(
            "flush: no live menu for {} click(s) (the inventory screen closed)",
            clicks.len()
        ));
        return;
    };
    let result = menu.click(host, &clicks);
    let carried = menu.carried(host).map(|c| c.is_some()).unwrap_or(false);
    note(&format!(
        "flush: submitted {} click(s) result={} carried={}",
        clicks.len(),
        result,
        carried
    ));
}

fn queue(click: MenuClick) {
    QUEUE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(click);
}

/// The layout of the drawn window (the caller checked the open screen id).
fn layout() -> Layout {
    let size = *WINDOW_SIZE.lock().unwrap_or_else(|e| e.into_inner());
    Layout::new(size)
}

/// The player-menu storage-index → menu-order mapping, from `slot_backing`
/// (`slot_kinds` answers `None` for the inventory menu on a client; the
/// backing read is documented to answer the inventory menu in full there).
fn slot_map(host: &dyn ClientHost) -> Vec<(u32, usize)> {
    let Some(player) = host.local_player() else {
        return Vec::new();
    };
    let Some(menu) = player.container_menu(host) else {
        return Vec::new();
    };
    let count = menu.slot_count(host).unwrap_or(0);
    let mut out = Vec::new();
    for menu_index in 0..count {
        if let Some(mod_api::MenuSlotBacking::Player(index)) = menu.slot_backing(host, menu_index) {
            out.push((index as u32, menu_index));
        }
    }
    out
}

fn menu_index_of(map: &[(u32, usize)], player_index: u32) -> Option<usize> {
    map.iter()
        .find(|(index, _)| *index == player_index)
        .map(|(_, menu_index)| *menu_index)
}

/// A mouse press over the open inventory: slot pickup or quick-move. The
/// vanilla handling of this press is cancelled either way: inside the window
/// the mapped click replaces it, and dead zones of the panel stay dead so the
/// hidden vanilla slots never react.
pub(crate) fn mouse_pressed(host: &dyn ClientHost, button: i32, shift: bool, at: [f32; 2]) -> Flow {
    let layout = layout();
    // The opaque backdrop covers the whole screen, so every press is ours:
    // inside the panel it maps to a slot (or a dead zone), outside the panel
    // it is a dead zone too. Nothing reaches the hidden vanilla slots.
    if !layout.inside(at) {
        return Flow::Cancel;
    }
    if layout.tab_at(at).is_some() {
        // Reserved tabs do nothing yet (future versions); the active tab is
        // this screen itself.
        return Flow::Cancel;
    }
    let Some(player_index) = layout.slot_at(at) else {
        // A dead zone of the panel: swallow it so the hidden vanilla slots
        // under the panel never act.
        return Flow::Cancel;
    };
    let Some(menu_index) = menu_index_of(&slot_map(host), player_index) else {
        note(&format!(
            "click skip: no menu index for player slot {player_index}"
        ));
        return Flow::Cancel;
    };
    let action = press_action(
        player_index,
        menu_index,
        ClickInput {
            button: if button < 0 { 255 } else { button as u8 },
            shift,
        },
        None,
    );
    let tag = CLICK_TAG.fetch_add(1, Ordering::Relaxed);
    if let Some(action) = action {
        match action {
            MenuAction::Pickup { menu_index, left } => {
                queue(MenuClick::Pickup {
                    slot: Some(menu_index),
                    button: if left {
                        mod_api::MouseButton::Left
                    } else {
                        mod_api::MouseButton::Right
                    },
                });
                note(&format!(
                    "click #{tag} queued: Pickup menu_idx={menu_index} player_idx={player_index} {}{}",
                    if left { "left" } else { "right" },
                    if shift { " shift" } else { "" }
                ));
            }
            MenuAction::QuickMove { menu_index } => {
                queue(MenuClick::QuickMove { slot: menu_index });
                note(&format!(
                    "click #{tag} queued: QuickMove menu_idx={menu_index} player_idx={player_index}"
                ));
            }
            MenuAction::Swap { menu_index, hotbar } => {
                queue(MenuClick::Swap {
                    slot: menu_index,
                    with: mod_api::SwapWith::Hotbar(hotbar),
                });
                note(&format!(
                    "click #{tag} queued: Swap menu_idx={menu_index} with hotbar {hotbar}"
                ));
            }
            MenuAction::Throw { menu_index, whole_stack } => {
                queue(MenuClick::Throw { slot: menu_index, whole_stack });
                note(&format!(
                    "click #{tag} queued: Throw menu_idx={menu_index} whole={whole_stack}"
                ));
            }
        }
    }
    Flow::Cancel
}

/// A key press over the open inventory: number keys swap the hovered slot
/// with a hotbar slot; `E` and everything else passes through (the vanilla
/// screen closes itself).
pub(crate) fn key_pressed(host: &dyn ClientHost, key: &str, at: [f32; 2]) -> Flow {
    let digit = key
        .strip_prefix("key.keyboard.")
        .and_then(|rest| rest.parse::<u8>().ok())
        .filter(|d| (1..=9).contains(d));
    let Some(digit) = digit else {
        return Flow::Continue;
    };
    let layout = layout();
    let Some(player_index) = layout.slot_at(at) else {
        return Flow::Continue;
    };
    let Some(menu_index) = menu_index_of(&slot_map(host), player_index) else {
        return Flow::Continue;
    };
    queue(MenuClick::Swap {
        slot: menu_index,
        with: mod_api::SwapWith::Hotbar(digit - 1),
    });
    note(&format!(
        "queued: Swap menu_idx={menu_index} with hotbar {}",
        digit - 1
    ));
    Flow::Cancel
}
