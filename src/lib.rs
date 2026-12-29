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
    ClientHost, ClientTickPreEvent, Flow, Hooks, InputKeyEvent, ScreenCharTypedPreEvent,
    ScreenKeyPressedPreEvent, ScreenMouseButtonPressedPreEvent, ScreenMouseButtonReleasedPreEvent,
    ScreenOpening, ScreenOpeningEvent, ScreenRenderPostEvent,
};

/// The RuProfile mod. All state is a couple of atomics (see [`horizon::input`]).
#[derive(Default)]
pub struct RuProfileMod;

#[mod_api::horizon_mod]
impl Hooks for RuProfileMod {
    /// The vanilla player inventory never opens: cancelled, so only the
    /// reworked window (opened by the inventory key below) is seen. Container
    /// and station screens carry a menu and pass through untouched.
    fn screen_opening(
        &self,
        _host: &dyn mod_api::ClientHost,
        event: &mut ScreenOpeningEvent<'_>,
    ) -> Option<ScreenOpening> {
        horizon::input::vanilla_inventory(event.new).map(|_| ScreenOpening::Cancel)
    }

    /// The inventory key (`E`) in gameplay opens the reworked window (the
    /// widget-screen example's pattern; `input_key` cannot cancel, which is
    /// why `screen_opening` cancels the vanilla open above).
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        horizon::input::game_key(host, event)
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
