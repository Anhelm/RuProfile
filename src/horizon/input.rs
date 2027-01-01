//! Input routing: opening the screen, slot clicks, hotbar swaps, `E` to close.
//!
//! The screen-input hooks hand out a read-only host, but `MenuRef::click`
//! needs `&mut dyn ClientHost`: every interaction is therefore queued at
//! input time and submitted by the next client tick (one tick of latency,
//! same as vanilla's own click round-trip). The deferred close (the inventory
//! key) rides the same queue path.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::core::{press_action, ClickInput, Layout, MenuAction, SCREEN_ID};
use mod_api::{ClientHost, Flow, KeyAction, MenuClick, ScreenView};

/// The inventory key (`E`).
const INVENTORY_KEY: &str = "key.keyboard.e";

/// The last known window size, refreshed every frame by the render hook.
static WINDOW_SIZE: Mutex<[f32; 2]> = Mutex::new([854.0, 480.0]);
/// Menu clicks queued by the input hooks for the next tick.
static QUEUE: Mutex<Vec<MenuClick>> = Mutex::new(Vec::new());
/// `E` was pressed on the screen: the next client tick closes it.
static CLOSE_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Notes the window size from the render pass.
pub(crate) fn note_size(size: [f32; 2]) {
    *WINDOW_SIZE.lock().unwrap_or_else(|e| e.into_inner()) = size;
}

/// Drains the queues into the live menu; the tick hook calls this.
pub(crate) fn flush(host: &mut dyn ClientHost) {
    if CLOSE_REQUESTED.swap(false, Ordering::Relaxed) {
        host.mod_screen_close(SCREEN_ID);
    }
    let clicks = std::mem::take(&mut *QUEUE.lock().unwrap_or_else(|e| e.into_inner()));
    if clicks.is_empty() {
        return;
    }
    let menu = host.screen_menu().or_else(|| host.local_player().and_then(|player| player.container_menu(host)));
    if let Some(menu) = menu {
        let _ = menu.click(host, &clicks);
    } else {
        println!("ruprofile[diag]: flush: no menu handle for {} click(s)", clicks.len());
    }
}

fn queue(click: MenuClick) {
    QUEUE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(click);
}

/// Whether the screen about to open is the vanilla player inventory (the
/// player's own, no container behind it).
pub(crate) fn vanilla_inventory(new: &ScreenView<'_>) -> Option<()> {
    if new.id == "inventory" && new.menu.is_none() && new.title.is_none() {
        Some(())
    } else {
        None
    }
}

/// A gameplay key press: `E` opens the reworked window, anything else passes
/// through.
pub(crate) fn game_key(host: &mut dyn ClientHost, event: &mut mod_api::InputKeyEvent<'_>) {
    if event.action != KeyAction::Press || event.key != INVENTORY_KEY || !host.playing() {
        return;
    }
    if host.mod_screen() == Some(SCREEN_ID) {
        return;
    }
    // The vanilla inventory never opens; our screen does instead.
    println!("ruprofile[diag]: E pressed -> mod_screen_open({SCREEN_ID})");
    host.mod_screen_open(SCREEN_ID);
}

/// Whether the mod screen is the one open.
fn is_open(host: &dyn ClientHost) -> bool {
    host.mod_screen() == Some(SCREEN_ID)
}

/// The layout, when the mod screen is up (no menu handle here: the queues
/// carry menu-order indices, resolved against the live menu at flush time).
fn layout(host: &dyn ClientHost) -> Option<Layout> {
    if !is_open(host) {
        return None;
    }
    let size = *WINDOW_SIZE.lock().unwrap_or_else(|e| e.into_inner());
    Some(Layout::new(size))
}

/// The player-menu storage-index в†’ menu-order mapping, from `slot_backing`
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

/// A mouse press on the screen: slot pickup or quick-move.
pub(crate) fn mouse_pressed(host: &dyn ClientHost, button: i32, shift: bool, at: [f32; 2]) -> Flow {
    let Some(layout) = layout(host) else {
        return Flow::Continue;
    };
    if !layout.inside(at) {
        return Flow::Continue;
    }
    if layout.tab_at(at).is_some() {
        // Reserved tabs do nothing yet (future versions); the active tab is
        // this screen itself.
        return Flow::Cancel;
    }
    let Some(player_index) = layout.slot_at(at) else {
        return Flow::Cancel;
    };
    let Some(menu_index) = menu_index_of(&slot_map(host), player_index) else {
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
    if let Some(action) = action {
        match action {
            MenuAction::Pickup { menu_index, left } => queue(MenuClick::Pickup {
                slot: Some(menu_index),
                button: if left {
                    mod_api::MouseButton::Left
                } else {
                    mod_api::MouseButton::Right
                },
            }),
            MenuAction::QuickMove { menu_index } => queue(MenuClick::QuickMove { slot: menu_index }),
            MenuAction::Swap { menu_index, hotbar } => queue(MenuClick::Swap {
                slot: menu_index,
                with: mod_api::SwapWith::Hotbar(hotbar),
            }),
            MenuAction::Throw { menu_index, whole_stack } => {
                queue(MenuClick::Throw { slot: menu_index, whole_stack })
            }
        }
    }
    Flow::Cancel
}

/// A mouse release: places a carried stack into the slot under the cursor
/// (vanilla's pick-up-then-place pattern).
pub(crate) fn mouse_released(host: &dyn ClientHost, button: i32, at: [f32; 2]) -> Flow {
    let Some(layout) = layout(host) else {
        return Flow::Continue;
    };
    let Some(player_index) = layout.slot_at(at) else {
        return Flow::Continue;
    };
    let Some(menu_index) = menu_index_of(&slot_map(host), player_index) else {
        return Flow::Continue;
    };
    queue(MenuClick::Pickup {
        slot: Some(menu_index),
        button: if button == 0 {
            mod_api::MouseButton::Left
        } else {
            mod_api::MouseButton::Right
        },
    });
    Flow::Continue
}

/// A key press on the screen: `E` closes (deferred), number keys swap the
/// hovered slot with a hotbar slot.
pub(crate) fn key_pressed(host: &dyn ClientHost, key: &str, at: [f32; 2]) -> Flow {
    let Some(layout) = layout(host) else {
        return Flow::Continue;
    };
    if key == INVENTORY_KEY {
        CLOSE_REQUESTED.store(true, Ordering::Relaxed);
        return Flow::Cancel;
    }
    let digit = key
        .strip_prefix("key.keyboard.")
        .and_then(|rest| rest.parse::<u8>().ok())
        .filter(|d| (1..=9).contains(d));
    let Some(digit) = digit else {
        return Flow::Continue;
    };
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
    Flow::Cancel
}

/// Typed characters: consumed while the screen is open (no text fields yet).
pub(crate) fn char_typed(_c: char) -> Flow {
    // The game only delivers typed characters while a screen is open; our
    // screen has no text fields, so swallow them to keep the game from
    // reacting.
    if SCREEN_OPEN.load(Ordering::Relaxed) {
        Flow::Cancel
    } else {
        Flow::Continue
    }
}

static SCREEN_OPEN: AtomicBool = AtomicBool::new(false);

/// Notes whether the mod screen is open (from the render hook).
pub(crate) fn note_open(open: bool) {
    SCREEN_OPEN.store(open, Ordering::Relaxed);
}
