//! RuProfile РІР‚вЂќ the reworked character window for Horizon.
//!
//! Pressing the inventory key (`E`/`Р Р€`) opens the mod's own screen instead of
//! the vanilla inventory: character preview, equipment slots, the full
//! inventory, and a tab strip with reserved space for future tabs. All slot
//! interactions run through the real player menu (`MenuRef::click`, queued to
//! the next tick because the screen input hooks hand out a read-only host),
//! so prediction and server behaviour stay vanilla.

#![deny(unsafe_code)]

pub mod core;
pub mod horizon;

use mod_api::{
    ClientHost, ClientTickPreEvent, Flow, Hooks, ScreenCharTypedPreEvent, ScreenKeyPressedPreEvent,
    ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent, ScreenOpening,
    ScreenRenderPostEvent,
};

/// The RuProfile mod. All state is a couple of atomics (see [`horizon::input`]).
#[derive(Default)]
pub struct RuProfileMod;

#[mod_api::horizon_mod]
impl Hooks for RuProfileMod {
    /// The player's own inventory screen opens: show the reworked window.
    fn screen_opening(
        &self,
        _host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenOpeningEvent<'_>,
    ) -> Option<ScreenOpening> {
        horizon::input::screen_opening(event.new)
    }

    /// Draws the reworked window while it is open.
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        let open = host.mod_screen() == Some(crate::core::SCREEN_ID);
        horizon::input::note_open(open);
        if !open {
            return;
        }
        horizon::input::note_size(event.draw.size());
        horizon::draw::draw_window(&mut *event.draw, host, event.screen.mouse);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        let shift = event.modifiers & 1 != 0;
        horizon::input::mouse_pressed(host, event.button, shift, event.screen.mouse)
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        horizon::input::mouse_released(host, event.button, event.screen.mouse)
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        horizon::input::key_pressed(host, event.key, event.screen.mouse)
    }

    fn screen_char_typed_pre(
        &self,
        _host: &dyn ClientHost,
        event: &mut ScreenCharTypedPreEvent<'_>,
    ) -> Flow {
        horizon::input::char_typed(event.c)
    }

    /// Submits the queued clicks and closes the screen when the inventory key
    /// was pressed.
    fn client_tick_pre(&self, host: &mut dyn ClientHost, _event: &mut ClientTickPreEvent) {
        horizon::input::flush(host);
    }
}
