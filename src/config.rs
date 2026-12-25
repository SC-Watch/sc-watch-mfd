//! The CFG page: the ship's own CONFIGURATION screen, with its FLIGHT, GUNNERY and HUD tabs, as
//! switches the player can press.

use std::time::Instant;

use eframe::egui::{ScrollArea, Ui};
use sc_telemetry_proto::v1::VehicleMasterMode;

use crate::control::{Control, Desk, Game, Press, Reads, ship};
use crate::theme::{AMBER, MUTED};
use crate::widgets::{Row, footnote, setting_row, tabs};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Flight,
    Gunnery,
    Hud,
}

impl Tab {
    pub const ALL: [Tab; 3] = [Tab::Flight, Tab::Gunnery, Tab::Hud];

    fn title(self) -> &'static str {
        match self {
            Tab::Flight => "FLIGHT",
            Tab::Gunnery => "GUNNERY",
            Tab::Hud => "HUD",
        }
    }

    pub fn controls(self) -> &'static [Control] {
        match self {
            Tab::Flight => FLIGHT,
            Tab::Gunnery => GUNNERY,
            Tab::Hud => HUD,
        }
    }
}

// In the order of the game's screen. Its other rows have no action, so they are not here: ENABLE
// AUTO SLOWDOWN, BOOST DISABLES G-SAFE, SPACEBRAKE ENABLES BOOST, ENABLE MFD CASTS and ADVANCED
// HUD - LABELS.

const FLIGHT: &[Control] = &[
    // The actions are about decoupling, the opposite of the row.
    Control::switch(
        "ENABLE COUPLED MODE",
        Reads::Field("ifcs_coupled"),
        "v_ifcs_vector_decoupling_off",
        "v_ifcs_vector_decoupling_on",
    ),
    Control::switch(
        "ENABLE CRUISE MODE",
        Reads::Field("ifcs_cruise"),
        "v_ifcs_throttle_swap_mode",
        "v_ifcs_throttle_swap_mode",
    ),
    Control::switch(
        "ENABLE GRAVITY COMPENSATION",
        Reads::Field("ifcs_gravity_comp"),
        "v_ifcs_gravity_compensation_on",
        "v_ifcs_gravity_compensation_off",
    ),
    Control::switch(
        "ENABLE G-SAFE",
        Reads::Field("ifcs_g_safe"),
        "v_ifcs_gsafe_on",
        "v_ifcs_gsafe_off",
    ),
    Control::switch(
        "ENABLE ESP",
        Reads::Field("ifcs_esp"),
        "v_ifcs_toggle_esp",
        "v_ifcs_toggle_esp",
    ),
    Control::switch(
        "ENABLE PROXIMITY ASSIST",
        Reads::Field("ifcs_prox_assist"),
        "v_ifcs_proximity_assist_on",
        "v_ifcs_proximity_assist_off",
    ),
    Control::switch(
        "SPEED LIMITER",
        Reads::Field("ifcs_speed_limiter"),
        "v_ifcs_speed_limiter_on",
        "v_ifcs_speed_limiter_off",
    ),
    Control::switch(
        "ENABLE HEADLIGHTS",
        Reads::Field("lights"),
        "v_lights_on",
        "v_lights_off",
    ),
    Control::switch(
        "ENABLE LIGHT AMPLIFICATION",
        Reads::Field("light_amp"),
        "v_light_amplification_on",
        "v_light_amplification_off",
    ),
];

const GUNNERY: &[Control] = &[
    Control::switch(
        "GIMBALS LOCKED",
        Reads::Field("wpn_gimbal"),
        "v_weapon_gimbals_state_set_locked",
        "v_weapon_gimbals_state_set_unlocked",
    ),
    Control::switch(
        "SHOW PRECISION LINES",
        Reads::Field("wpn_prec_lines"),
        "v_weapon_pip_prec_line_on",
        "v_weapon_pip_prec_line_off",
    ),
    Control::switch(
        "SHOW LAG PIPS",
        Reads::Field("wpn_lag_pip"),
        "v_weapon_pip_set_lag",
        "v_weapon_pip_set_lead",
    ),
    Control::switch(
        "FADE PIPS",
        Reads::Field("wpn_pip_fade"),
        "v_weapon_pip_fade_on",
        "v_weapon_pip_fade_off",
    ),
    // Taken as `single`: a pip for each weapon, against the action's `combined_weapon_group`. The
    // SDK's comment on the field says the opposite, one pip for all; not yet checked in the game.
    Control::switch(
        "ENABLE INDIVIDUAL PIPS",
        Reads::Field("wpn_single_pip"),
        "v_weapon_pip_combination_type_set_single",
        "v_weapon_pip_combination_type_set_combined_weapon_group",
    ),
    Control::switch(
        "MAGNIFY SYMBOLOGY",
        Reads::Field("wpn_magnified"),
        "v_weapon_ui_scale_on",
        "v_weapon_ui_scale_off",
    ),
    Control::switch(
        "ENABLE STAGGERED FIRING",
        Reads::Field("wpn_stagger"),
        "v_weapon_staggered_fire_on",
        "v_weapon_staggered_fire_off",
    ),
];

// One action for both: it sets the HUD of the master mode the ship is in.
const HUD: &[Control] = &[
    Control::switch(
        "ADVANCED HUD - SCM",
        Reads::Field("hud_adv_scm"),
        "v_flight_advanced_hud_on",
        "v_flight_advanced_hud_off",
    )
    .only_in(VehicleMasterMode::Scm),
    Control::switch(
        "ADVANCED HUD - NAV",
        Reads::Field("hud_adv_nav"),
        "v_flight_advanced_hud_on",
        "v_flight_advanced_hud_off",
    )
    .only_in(VehicleMasterMode::Navigation),
];

/// Why nothing on the page can be pressed, when that is so.
fn hint(game: &Game<'_>) -> Option<&'static str> {
    if game.actions_off() {
        Some(
            "To use these, set Game Telemetry Actions to Yes in Options › Comms, FOIP, VR & Head \
             Tracking.",
        )
    } else if ship(game.frame).is_none() {
        Some("Take a seat in a ship to change its settings.")
    } else {
        None
    }
}

/// Draws the page. Returns what the player pressed, if anything.
pub fn page(ui: &mut Ui, tab: &mut Tab, game: &Game<'_>, desk: &Desk, now: Instant) -> Option<Press> {
    const FOOT: f32 = 20.0;
    const GAP: f32 = 4.0;
    ui.spacing_mut().item_spacing.y = GAP;
    let chosen = Tab::ALL.iter().position(|t| t == tab).unwrap_or(0);
    if let Some(i) = tabs(ui, &Tab::ALL.map(Tab::title), chosen) {
        *tab = Tab::ALL[i];
    }
    ui.add_space(GAP);

    // Rows as tall as fit, for fingers. When not even the shortest fit, the list scrolls.
    let room = ui.available_height() - FOOT - GAP;
    let controls = tab.controls();
    #[allow(clippy::cast_precision_loss)]
    let rows = controls.len() as f32;
    let height = ((room - GAP * (rows - 1.0)) / rows).floor().clamp(40.0, 56.0);
    let mut pressed = None;
    ScrollArea::vertical()
        .id_salt(tab.title())
        .max_height(room)
        .min_scrolled_height(room)
        .auto_shrink(false)
        .show(ui, |ui| {
            let width = ui.available_width();
            for control in controls {
                let row = desk.row(game, control);
                if setting_row(ui, width, height, control.name, row)
                    && let Row::Ready(on) = row
                {
                    pressed = Some(control.press(on));
                }
            }
        });

    match (desk.note(now), hint(game)) {
        (Some(note), _) => footnote(ui, FOOT, note, AMBER),
        (None, Some(hint)) => footnote(ui, FOOT, hint, AMBER),
        (None, None) => footnote(ui, FOOT, "Each press is sent to the game once.", MUTED),
    }
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::tests::{flying_frame, offered};
    use crate::demo;
    use crate::touch::{self, tests::finger};
    use eframe::egui::{Context, Event, Pos2, RawInput, Rect, pos2, vec2};
    use sc_telemetry_proto::v1::TelemetryStreamResponse;
    use std::sync::mpsc::channel;

    /// The page on a screen of its own.
    struct Screen {
        ctx: Context,
        height: f32,
        tab: Tab,
        desk: Desk,
    }

    impl Screen {
        /// `height`: 484 in the window the MFD opens with.
        fn new(height: f32) -> Self {
            let ctx = Context::default();
            touch::install(&ctx);
            Self {
                ctx,
                height,
                tab: Tab::default(),
                desk: Desk::default(),
            }
        }

        fn draw(&mut self, frame: &TelemetryStreamResponse, events: Vec<Event>) -> Option<Press> {
            let actions = offered();
            let game = Game {
                frame,
                actions: &actions,
                stale: false,
            };
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(796.0, self.height))),
                events,
                ..RawInput::default()
            };
            let mut pressed = None;
            let mut output = self.ctx.run_ui(input, |ui| {
                pressed = page(ui, &mut self.tab, &game, &self.desk, Instant::now()).or(pressed);
            });
            output.textures_delta.clear();
            pressed
        }
    }

    #[test]
    fn only_a_press_sends_an_action_and_only_one() {
        let mut screen = Screen::new(484.0);
        // The telemetry changing never does.
        for second in 0..185 {
            let frame = demo::frame_at(f64::from(second), 1);
            assert_eq!(screen.draw(&frame, Vec::new()), None);
        }
        // A finger on the name of the first row, far from its switch.
        let frame = flying_frame();
        screen.draw(&frame, Vec::new());
        let at = pos2(120.0, 78.0);
        assert_eq!(screen.draw(&frame, finger(at, true)), None);
        let press = screen.draw(&frame, finger(at, false)).expect("a press");
        assert_eq!(press.control.name, "ENABLE COUPLED MODE");
        assert_eq!(press.action(), "v_ifcs_vector_decoupling_on");
        let (_tell, told) = channel();
        screen.desk.sent(press, told, Instant::now());
        // Until the answer comes, the same row does nothing.
        assert_eq!(screen.draw(&frame, finger(at, true)), None);
        assert_eq!(screen.draw(&frame, finger(at, false)), None);
    }

    #[test]
    fn a_swipe_over_the_rows_presses_nothing() {
        let (mut screen, frame) = (Screen::new(484.0), flying_frame());
        screen.draw(&frame, Vec::new());
        screen.draw(&frame, finger(pos2(200.0, 300.0), true));
        for y in [280.0, 240.0, 200.0] {
            screen.draw(&frame, vec![Event::PointerMoved(pos2(200.0, y))]);
        }
        assert_eq!(screen.draw(&frame, finger(pos2(200.0, 200.0), false)), None);
    }

    #[test]
    fn a_finger_scrolls_a_list_that_does_not_fit() {
        let (mut screen, frame) = (Screen::new(300.0), flying_frame());
        let mut draw = |events| screen.draw(&frame, events);
        // The first touch the window gets tells egui there is a touch screen: here, on a tab.
        draw(Vec::new());
        draw(finger(pos2(100.0, 20.0), true));
        draw(finger(pos2(100.0, 20.0), false));
        draw(finger(pos2(200.0, 250.0), true));
        for y in [240.0, 200.0, 160.0, 120.0, 80.0] {
            assert_eq!(draw(vec![Event::PointerMoved(pos2(200.0, y))]), None);
        }
        assert_eq!(draw(finger(pos2(200.0, 80.0), false)), None);
        for _ in 0..60 {
            draw(Vec::new());
        }
        // A tap far from where the finger lifted doesn't move the list.
        let last = pos2(200.0, 250.0);
        for _ in 0..2 {
            draw(finger(last, true));
            draw(Vec::new());
            let press = draw(finger(last, false)).expect("a press");
            assert_eq!(press.control.name, "ENABLE LIGHT AMPLIFICATION");
        }
    }
}
