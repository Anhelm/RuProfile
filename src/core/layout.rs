//! RuProfile core: the layout engine вЂ” pure geometry and input translation,
//! unit-tested without the game. Drawing and hooks live in [`crate::horizon`].

/// The screen the mod draws (the mod screen id).
pub const SCREEN_ID: &str = "ruprofile";

/// A rectangle `[x0, y0, x1, y1]` in GUI pixels.
pub type Rect = [f32; 4];

/// Whether `p` is inside `r` (inclusive of x0/y0, exclusive of x1/y1).
pub fn in_rect(r: Rect, p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[0] < r[2] && p[1] >= r[1] && p[1] < r[3]
}

/// The panel's rect for a screen of `[width, height]`: centred, 300Г—200.
pub fn panel_rect(size: [f32; 2]) -> Rect {
    let [w, h] = size;
    let pw = 300.0;
    let ph = 200.0;
    let x0 = ((w - pw) / 2.0).floor();
    let y0 = ((h - ph) / 2.0).floor();
    [x0, y0, x0 + pw, y0 + ph]
}

/// One tab in the strip above the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tab {
    pub rect: Rect,
    /// Reserved tabs answer `false`: the glue ignores their clicks.
    pub reserved: bool,
}

/// The tab strip: the active inventory tab plus reserved slots, above the panel.
pub fn tabs(panel: Rect) -> Vec<Tab> {
    let width = 64.0;
    let height = 20.0;
    let gap = 4.0;
    let y1 = panel[1];
    let y0 = y1 - height;
    let x0 = panel[0] + 6.0;
    (0..4)
        .map(|index| Tab {
            rect: [x0 + index as f32 * (width + gap), y0, x0 + index as f32 * (width + gap) + width, y1],
            reserved: index != 0,
        })
        .collect()
}

/// One equipment cell: which storage index it shows and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlotBox {
    /// The storage index (`ENTITY_ITEMS`): main `9..=35`, hotbar `0..=8`,
    /// armour `36..=39` (feetв†’head), offhand `40`.
    pub player_index: u32,
    pub rect: Rect,
}

/// The whole layout: every box the screen shows, for a panel position.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub panel: Rect,
    pub tabs: Vec<Tab>,
    /// The character preview's box.
    pub player_box: Rect,
    /// Equipment + inventory boxes.
    pub slots: Vec<SlotBox>,
}

impl Layout {
    /// Builds the layout for a screen of `size`.
    pub fn new(size: [f32; 2]) -> Self {
        let panel = panel_rect(size);
        let tabs = tabs(panel);
        // Character preview on the left.
        let player_box = [panel[0] + 8.0, panel[1] + 34.0, panel[0] + 80.0, panel[1] + 184.0];
        // Equipment column beside the character: head, chest, legs, feet, offhand.
        let armor_x = panel[0] + 88.0;
        let mut slots = Vec::new();
        for (row, player_index) in [39u32, 38, 37, 36, 40].into_iter().enumerate() {
            let y = panel[1] + 34.0 + row as f32 * 20.0;
            slots.push(SlotBox {
                player_index,
                rect: [armor_x, y, armor_x + 16.0, y + 16.0],
            });
        }
        // Main inventory 9Г—3 and the hotbar on the right.
        let grid_x = panel[0] + 118.0;
        let grid_y = panel[1] + 34.0;
        for row in 0..3 {
            for col in 0..9 {
                let player_index = 9 + row * 9 + col;
                let x = grid_x + col as f32 * 18.0;
                let y = grid_y + row as f32 * 18.0;
                slots.push(SlotBox {
                    player_index,
                    rect: [x, y, x + 16.0, y + 16.0],
                });
            }
        }
        let hotbar_y = grid_y + 3.0 * 18.0 + 10.0;
        for col in 0..9 {
            let x = grid_x + col as f32 * 18.0;
            slots.push(SlotBox {
                player_index: col,
                rect: [x, hotbar_y, x + 16.0, hotbar_y + 16.0],
            });
        }
        Self {
            panel,
            tabs,
            player_box,
            slots,
        }
    }

    /// The box showing storage index `player_index`, if any.
    pub fn box_of(&self, player_index: u32) -> Option<Rect> {
        self.slots
            .iter()
            .find(|slot| slot.player_index == player_index)
            .map(|slot| slot.rect)
    }

    /// The slot under the cursor, if any.
    pub fn slot_at(&self, at: [f32; 2]) -> Option<u32> {
        self.slots
            .iter()
            .find(|slot| in_rect(slot.rect, at))
            .map(|slot| slot.player_index)
    }

    /// The tab under the cursor (None outside the strip).
    pub fn tab_at(&self, at: [f32; 2]) -> Option<usize> {
        self.tabs.iter().position(|tab| in_rect(tab.rect, at))
    }

    /// Whether the point is inside the panel (clicks outside fall through).
    pub fn inside(&self, at: [f32; 2]) -> bool {
        self.tabs.iter().any(|tab| in_rect(tab.rect, at)) || in_rect(self.panel, at)
    }
}

/// A click the input hooks saw, before translation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClickInput {
    pub button: u8,
    /// Whether a shift key was held.
    pub shift: bool,
}

/// Translates a click on the screen into the menu action the vanilla
/// inventory would run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotAction {
    /// Left/right click: pick up or place.
    Pickup { left: bool },
    /// Shift-click: move to the opposite inventory.
    QuickMove,
}

/// A menu-order click the glue submits through `MenuRef::click`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Pickup { menu_index: usize, left: bool },
    QuickMove { menu_index: usize },
    Swap { menu_index: usize, hotbar: u8 },
    Throw { menu_index: usize, whole_stack: bool },
}

/// Translates a press on slot `player_index` into a menu action. `menu_index`
/// is the slot's index in menu order (from `slot_kinds`); the hotbar key map
/// is `1..=9` в†’ `0..=8`.
pub fn press_action(
    player_index: u32,
    menu_index: usize,
    input: ClickInput,
    key: Option<u8>,
) -> Option<MenuAction> {
    if let Some(digit) = key {
        if (1..=9).contains(&digit) {
            return Some(MenuAction::Swap {
                menu_index,
                hotbar: digit - 1,
            });
        }
    }
    if input.shift {
        return Some(MenuAction::QuickMove { menu_index });
    }
    let _ = player_index;
    match input.button {
        0 => Some(MenuAction::Pickup {
            menu_index,
            left: true,
        }),
        1 => Some(MenuAction::Pickup {
            menu_index,
            left: false,
        }),
        _ => None,
    }
}

/// The tab strip's reserved-label: what a reserved tab shows.
pub fn reserved_label() -> &'static str {
    "\u{2022}"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        Layout::new([854.0, 480.0])
    }

    #[test]
    fn panel_is_centred() {
        let panel = panel_rect([854.0, 480.0]);
        assert_eq!(panel[0], 277.0);
        assert_eq!(panel[1], 140.0);
        assert_eq!(panel[2] - panel[0], 300.0);
        assert_eq!(panel[3] - panel[1], 200.0);
    }

    #[test]
    fn tabs_first_is_active() {
        let layout = layout();
        assert_eq!(layout.tabs.len(), 4);
        assert!(!layout.tabs[0].reserved);
        assert!(layout.tabs.iter().skip(1).all(|tab| tab.reserved));
    }

    #[test]
    fn layout_has_45_slots() {
        let layout = layout();
        // 4 armour + offhand + 27 main + 9 hotbar.
        assert_eq!(layout.slots.len(), 41);
        // The hotbar row is the last 9.
        for slot in &layout.slots[32..] {
            assert!(slot.player_index < 9);
        }
    }

    #[test]
    fn armour_column_orders_head_to_offhand() {
        let layout = layout();
        let indices: Vec<u32> = layout.slots[..5].iter().map(|s| s.player_index).collect();
        assert_eq!(indices, vec![39, 38, 37, 36, 40]);
    }

    #[test]
    fn hit_test_finds_slots_and_tabs() {
        let layout = layout();
        let base = layout.box_of(9).unwrap();
        let at = [(base[0] + base[2]) / 2.0, (base[1] + base[3]) / 2.0];
        assert_eq!(layout.slot_at(at), Some(9));
        let tab = layout.tabs[0].rect;
        let at = [(tab[0] + tab[2]) / 2.0, (tab[1] + tab[3]) / 2.0];
        assert_eq!(layout.tab_at(at), Some(0));
        // Outside the panel nothing is hit.
        assert_eq!(layout.slot_at([10.0, 10.0]), None);
        assert!(layout.inside(at));
        assert!(!layout.inside([10.0, 10.0]));
    }

    #[test]
    fn click_translates_to_menu_actions() {
        // Plain left click.
        assert_eq!(
            press_action(9, 12, ClickInput { button: 0, shift: false }, None),
            Some(MenuAction::Pickup { menu_index: 12, left: true })
        );
        // Right click.
        assert_eq!(
            press_action(9, 12, ClickInput { button: 1, shift: false }, None),
            Some(MenuAction::Pickup { menu_index: 12, left: false })
        );
        // Shift-click quick-moves.
        assert_eq!(
            press_action(9, 12, ClickInput { button: 0, shift: true }, None),
            Some(MenuAction::QuickMove { menu_index: 12 })
        );
        // Number keys swap with the hotbar.
        assert_eq!(
            press_action(9, 12, ClickInput { button: 0, shift: false }, Some(3)),
            Some(MenuAction::Swap { menu_index: 12, hotbar: 2 })
        );
        // Other buttons do nothing.
        assert_eq!(
            press_action(9, 12, ClickInput { button: 2, shift: false }, None),
            None
        );
    }
}
