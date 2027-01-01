//! RuProfile — the reworked character window for Horizon.
//!
//! The vanilla inventory screen opens natively (its menu is therefore live,
//! which is what makes container clicks accepted), and this mod draws its own
//! window over it in `screen_render_post`, intercepting clicks and keys in the
//! `screen_*_pre` hooks: a click inside one of the drawn slot boxes is
//! cancelled and re-submitted as the container click of the player slot that
//! box displays. Everything runs through the real player menu, so prediction
//! and server behaviour stay vanilla.

#![deny(unsafe_code)]

pub mod core;
pub mod horizon;

use mod_api::{
    ClientHost, ClientTickPreEvent, Flow, Hooks, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent, ScreenMouseDraggedPreEvent,
    ScreenRenderPostEvent,
};

/// The RuProfile mod.
#[derive(Default)]
pub struct RuProfileMod;

#[mod_api::horizon_mod]
impl Hooks for RuProfileMod {
    /// Draws the reworked window over the vanilla inventory screen (the
    /// vanilla screen opens natively, so its menu is live and clicks work).
    fn screen_render_post(&self, host: &dyn mod_api::ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        if event.screen.id != "inventory" {
            return;
        }
        horizon::input::note_size(event.draw.size());
        horizon::draw::draw_window(&mut *event.draw, host, event.screen.mouse);
    }

    /// A mouse press over the open inventory: when it lands in one of the
    /// drawn slot boxes, the vanilla click is cancelled and the mapped
    /// container click is queued (submitted by the next client tick).
    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if event.screen.id != "inventory" {
            return Flow::Continue;
        }
        let shift = event.modifiers & 1 != 0;
        horizon::input::mouse_pressed(host, event.button, shift, event.screen.mouse)
    }

    /// A mouse release over the open inventory: cancelled, because its press
    /// was cancelled too (an uncancelled release may leave a stock drag held).
    fn screen_mouse_button_released_pre(
        &self,
        _host: &dyn mod_api::ClientHost,
        _event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        if _event.screen.id != "inventory" {
            return Flow::Continue;
        }
        Flow::Cancel
    }

    /// A held-button drag over the open inventory: cancelled with the press.
    fn screen_mouse_dragged_pre(
        &self,
        _host: &dyn mod_api::ClientHost,
        _event: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        if _event.screen.id != "inventory" {
            return Flow::Continue;
        }
        Flow::Cancel
    }

    /// A key press over the open inventory: number keys swap the hovered slot
    /// with a hotbar slot; `E` and everything else passes through (the vanilla
    /// screen closes itself).
    fn screen_key_pressed_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if event.screen.id != "inventory" {
            return Flow::Continue;
        }
        horizon::input::key_pressed(host, event.key, event.screen.mouse)
    }

    /// Typed characters over the inventory: consumed (the window has no text
    /// fields yet).
    fn screen_char_typed_pre(
        &self,
        _host: &dyn mod_api::ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        if event.screen.id != "inventory" {
            return Flow::Continue;
        }
        Flow::Cancel
    }

    /// Submits the queued clicks to the live inventory menu.
    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        horizon::input::flush(host);
    }
}
