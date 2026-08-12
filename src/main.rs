// cosmic-perapp-layout — remember the keyboard layout per application on COSMIC.
//
// How it works:
//   * ext-foreign-toplevel-list + cosmic-toplevel-info give us every window's
//     app_id and whether it is `activated` (i.e. focused).
//   * cosmic-keyboard-layout-unstable-v1 gives us the active xkb *group* index
//     and lets us set it. Group N == the Nth entry in your COSMIC input sources.
//   * On focus change we restore the group last used by that app_id.
//   * When you switch layout by hand, we record that as the new preference for
//     whatever app is focused at the time.

use std::collections::HashMap;

use cosmic_client_toolkit::{
    keyboard_layout::{KeyboardLayoutHandler, KeyboardLayoutState},
    toplevel_info::{ToplevelInfoHandler, ToplevelInfoState},
};
use cosmic_protocols::{
    keyboard_layout::v1::client::zcosmic_keyboard_layout_v1::{self, ZcosmicKeyboardLayoutV1},
    toplevel_info::v1::client::zcosmic_toplevel_handle_v1,
};
use sctk::{
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keymap, Keysym, Modifiers, RawModifiers},
    },
};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_output, wl_seat, wl_surface},
};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1;

// ----------------------------------------------------------------- state ----

struct App {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    toplevel_info_state: ToplevelInfoState,
    keyboard_layout_state: KeyboardLayoutState,

    keyboard: Option<wl_keyboard::WlKeyboard>,
    layout: Option<ZcosmicKeyboardLayoutV1>,

    /// app_id -> last layout the user used there
    memory: HashMap<String, u32>,
    focused: Option<String>,
    current_group: u32,
    /// a group change we requested ourselves, so we don't record it as a
    /// deliberate user choice
    expected: Option<u32>,
}

impl App {
    /// Find the activated toplevel; if the app changed, apply its layout.
    fn refresh_focus(&mut self) {
        let app = self
            .toplevel_info_state
            .toplevels()
            .find(|info| {
                info.state
                    .contains(&zcosmic_toplevel_handle_v1::State::Activated)
            })
            .map(|info| info.app_id.clone());

        if app == self.focused {
            return;
        }
        self.focused = app.clone();
        if let Some(app) = app {
            self.apply(&app);
        }
    }

    fn apply(&mut self, app: &str) {
        let Some(layout) = self.layout.clone() else {
            return;
        };
        if let Some(&group) = self.memory.get(app) {
            if group != self.current_group {
                layout.set_group(group);
                self.expected = Some(group);
            }
        }
    }
}

impl KeyboardLayoutHandler for App {
    fn group(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _layout: &zcosmic_keyboard_layout_v1::ZcosmicKeyboardLayoutV1,
        group: u32,
    ) {
        let ours = self.expected == Some(group);
        self.current_group = group;
        if ours {
            self.expected = None;
        } else if let Some(app) = self.focused.clone() {
            // User switched layout by hand while this app was focused.
            self.memory.insert(app, group);
        }
    }
}

impl ToplevelInfoHandler for App {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState {
        &mut self.toplevel_info_state
    }

    fn new_toplevel(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _toplevel: &ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
    ) {
        self.refresh_focus();
    }

    fn update_toplevel(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _toplevel: &ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
    ) {
        self.refresh_focus();
    }

    fn toplevel_closed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _toplevel: &ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
    ) {
        self.refresh_focus();
    }

    fn info_done(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>) {
        self.refresh_focus();
    }
}

// ---------------------------------------------------- boilerplate handlers --

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![SeatState, OutputState];
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            self.keyboard = self.seat_state.get_keyboard(qh, &seat, None).ok();
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        _: Capability,
    ) {
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

// We never take focus, so all of these stay empty; we only need a bound
// wl_keyboard to hang the keyboard-layout object off.
impl KeyboardHandler for App {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
    }
    fn update_keymap(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: Keymap<'_>,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

// ------------------------------------------------------------------ main ----

fn main() {
    let conn = Connection::connect_to_env().expect("no wayland connection");
    let (globals, mut queue) = registry_queue_init(&conn).unwrap();
    let qh = queue.handle();

    let registry_state = RegistryState::new(&globals);
    let seat_state = SeatState::new(&globals, &qh);
    let output_state = OutputState::new(&globals, &qh);
    let keyboard_layout_state = KeyboardLayoutState::new(&registry_state, &qh);
    let toplevel_info_state = ToplevelInfoState::new(&registry_state, &qh);

    let mut app = App {
        registry_state,
        seat_state,
        output_state,
        toplevel_info_state,
        keyboard_layout_state,
        keyboard: None,
        layout: None,
        memory: HashMap::new(),
        focused: None,
        current_group: 0,
        expected: None,
    };

    // Wait for the seat to advertise a keyboard.
    while app.keyboard.is_none() {
        queue.blocking_dispatch(&mut app).unwrap();
    }
    let keyboard = app.keyboard.clone().unwrap();
    app.layout = app.keyboard_layout_state.get_keyboard_layout(&keyboard, &qh);
    if app.layout.is_none() {
        panic!("compositor does not expose zcosmic_keyboard_layout_manager_v1 (needs COSMIC >= 1.3)");
    }

    loop {
        queue.blocking_dispatch(&mut app).unwrap();
    }
}

sctk::delegate_registry!(App);
sctk::delegate_seat!(App);
sctk::delegate_keyboard!(App);
sctk::delegate_output!(App);
cosmic_client_toolkit::delegate_toplevel_info!(App);
cosmic_client_toolkit::delegate_keyboard_layout!(App);
