//! RuProfile core: the inventory window's layout engine.

pub mod layout;

pub use layout::{
    in_rect, press_action, reserved_label, ClickInput, Layout, MenuAction, Rect, SlotAction,
    SlotBox, Tab, SCREEN_ID,
};
