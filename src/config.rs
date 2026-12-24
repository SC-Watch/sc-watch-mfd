//! The CFG page: the ship's own CONFIGURATION screen, with its FLIGHT, GUNNERY and HUD tabs, as
//! switches the player can press. It is the one page that acts in the game.
//!
//! CIG's terms: "Send only documented commands that the player deliberately initiates". So an
//! action is sent only from a press on a row, once per press: nothing here repeats one, or sends
//! one because of what the telemetry says. The switches show what the telemetry says, not what
//! was pressed.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use eframe::egui::{ScrollArea, Ui};
use sc_telemetry_proto::v1::{TelemetryStreamResponse, TriggerableAction, VehicleMasterMode};

use crate::link::Answer;
use crate::read::{self, Switch};
use crate::theme::{AMBER, MUTED};
use crate::widgets::{Row, footnote, setting_row, tab_key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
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

    pub fn settings(self) -> &'static [Setting] {
        match self {
            Tab::Flight => FLIGHT,
            Tab::Gunnery => GUNNERY,
            Tab::Hud => HUD,
        }
    }
}

/// One row: its name on the game's screen, the field that shows its state, and the actions that
/// set it. The same action twice is one the game only offers as a toggle.
#[derive(Debug, PartialEq, Eq)]
pub struct Setting {
    pub name: &'static str,
    /// The field's id in CIG's catalog.
    pub field: &'static str,
    pub on: &'static str,
    pub off: &'static str,
    /// The master mode the ship must be in for the action to reach this setting.
    mode: Option<VehicleMasterMode>,
}

const fn setting(name: &'static str, field: &'static str, on: &'static str, off: &'static str) -> Setting {
    Setting {
        name,
        field,
        on,
        off,
        mode: None,
    }
}

// In the order of the game's screen. Its other rows have no action, so they are not here: ENABLE
// AUTO SLOWDOWN, BOOST DISABLES G-SAFE, SPACEBRAKE ENABLES BOOST, ENABLE MFD CASTS and ADVANCED
// HUD - LABELS.

const FLIGHT: &[Setting] = &[
    // The actions are about decoupling, the opposite of the row.
    setting(
        "ENABLE COUPLED MODE",
        "ifcs_coupled",
        "v_ifcs_vector_decoupling_off",
        "v_ifcs_vector_decoupling_on",
    ),
    setting(
        "ENABLE CRUISE MODE",
        "ifcs_cruise",
        "v_ifcs_throttle_swap_mode",
        "v_ifcs_throttle_swap_mode",
    ),
    setting(
        "ENABLE GRAVITY COMPENSATION",
        "ifcs_gravity_comp",
        "v_ifcs_gravity_compensation_on",
        "v_ifcs_gravity_compensation_off",
    ),
    setting(
        "ENABLE G-SAFE",
        "ifcs_g_safe",
        "v_ifcs_gsafe_on",
        "v_ifcs_gsafe_off",
    ),
    setting("ENABLE ESP", "ifcs_esp", "v_ifcs_toggle_esp", "v_ifcs_toggle_esp"),
    setting(
        "ENABLE PROXIMITY ASSIST",
        "ifcs_prox_assist",
        "v_ifcs_proximity_assist_on",
        "v_ifcs_proximity_assist_off",
    ),
    setting(
        "SPEED LIMITER",
        "ifcs_speed_limiter",
        "v_ifcs_speed_limiter_on",
        "v_ifcs_speed_limiter_off",
    ),
    setting("ENABLE HEADLIGHTS", "lights", "v_lights_on", "v_lights_off"),
    setting(
        "ENABLE LIGHT AMPLIFICATION",
        "light_amp",
        "v_light_amplification_on",
        "v_light_amplification_off",
    ),
];

const GUNNERY: &[Setting] = &[
    setting(
        "GIMBALS LOCKED",
        "wpn_gimbal",
        "v_weapon_gimbals_state_set_locked",
        "v_weapon_gimbals_state_set_unlocked",
    ),
    setting(
        "SHOW PRECISION LINES",
        "wpn_prec_lines",
        "v_weapon_pip_prec_line_on",
        "v_weapon_pip_prec_line_off",
    ),
    setting(
        "SHOW LAG PIPS",
        "wpn_lag_pip",
        "v_weapon_pip_set_lag",
        "v_weapon_pip_set_lead",
    ),
    setting(
        "FADE PIPS",
        "wpn_pip_fade",
        "v_weapon_pip_fade_on",
        "v_weapon_pip_fade_off",
    ),
    // Taken as `single`: a pip for each weapon, against the action's `combined_weapon_group`. The
    // SDK's comment on the field says the opposite, one pip for all; not yet checked in the game.
    setting(
        "ENABLE INDIVIDUAL PIPS",
        "wpn_single_pip",
        "v_weapon_pip_combination_type_set_single",
        "v_weapon_pip_combination_type_set_combined_weapon_group",
    ),
    setting(
        "MAGNIFY SYMBOLOGY",
        "wpn_magnified",
        "v_weapon_ui_scale_on",
        "v_weapon_ui_scale_off",
    ),
    setting(
        "ENABLE STAGGERED FIRING",
        "wpn_stagger",
        "v_weapon_staggered_fire_on",
        "v_weapon_staggered_fire_off",
    ),
];

// One action for both: it sets the HUD of the master mode the ship is in.
const HUD: &[Setting] = &[
    Setting {
        name: "ADVANCED HUD - SCM",
        field: "hud_adv_scm",
        on: "v_flight_advanced_hud_on",
        off: "v_flight_advanced_hud_off",
        mode: Some(VehicleMasterMode::Scm),
    },
    Setting {
        name: "ADVANCED HUD - NAV",
        field: "hud_adv_nav",
        on: "v_flight_advanced_hud_on",
        off: "v_flight_advanced_hud_off",
        mode: Some(VehicleMasterMode::Navigation),
    },
];

/// What the page needs to know besides the frame.
pub struct Game<'a> {
    pub frame: &'a TelemetryStreamResponse,
    /// What the game lets apps trigger.
    pub actions: &'a [TriggerableAction],
    /// The frames have stopped, so the states may be old.
    pub stale: bool,
}

impl Game<'_> {
    fn offers(&self, action: &str) -> bool {
        self.actions.iter().any(|a| a.action_name == action)
    }

    fn mode(&self) -> Option<VehicleMasterMode> {
        let state = self.frame.vehicle.as_ref()?.state.as_ref()?;
        VehicleMasterMode::try_from(state.master_mode.as_ref()?.mode).ok()
    }

    fn row(&self, setting: &Setting) -> Row {
        let on = match read::state(self.frame, setting.field) {
            Some(Switch::On) => true,
            Some(Switch::Off) => false,
            Some(Switch::NotFitted) => return Row::Locked(None, "NOT AVAILABLE"),
            None => return Row::Locked(None, "NO DATA"),
        };
        if self.stale {
            return Row::Locked(Some(on), "OLD DATA");
        }
        if !(self.offers(setting.on) && self.offers(setting.off)) {
            return Row::Locked(Some(on), "NOT OFFERED");
        }
        match setting.mode {
            Some(mode) if self.mode() != Some(mode) => Row::Locked(
                Some(on),
                if mode == VehicleMasterMode::Scm {
                    "IN SCM ONLY"
                } else {
                    "IN NAV ONLY"
                },
            ),
            _ => Row::Ready(on),
        }
    }

    /// Why nothing on the page can be pressed, when that is so.
    fn hint(&self) -> Option<&'static str> {
        if self.actions.is_empty() {
            Some(
                "To use these, set Game Telemetry Actions to Yes in Options › Comms, FOIP, VR & Head \
                 Tracking.",
            )
        } else if self.frame.vehicle.is_none() {
            Some("Take a seat in a ship to change its settings.")
        } else {
            None
        }
    }
}

/// A press on a row: the action to send, once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub setting: &'static Setting,
    /// What the player wants it to be.
    pub on: bool,
}

impl Press {
    pub fn action(&self) -> &'static str {
        if self.on {
            self.setting.on
        } else {
            self.setting.off
        }
    }

    fn describe(&self) -> String {
        let to = if self.on { "on" } else { "off" };
        format!("{} {to} ({})", self.setting.name, self.action())
    }
}

/// A press on its way: until the telemetry shows the change, the row waits and can't be pressed.
struct Sent {
    press: Press,
    /// The game's answer, until it has come.
    answer: Option<Receiver<Answer>>,
    /// When the press was sent, then when the game took it.
    since: Instant,
}

/// How long after the game took an action the telemetry may take to show it.
const SHOWS_WITHIN: Duration = Duration::from_secs(2);
/// How long a note about a failed press stays.
const NOTE_FOR: Duration = Duration::from_secs(6);

pub struct Panel {
    tab: Tab,
    sent: Vec<Sent>,
    note: Option<(Instant, String)>,
}

impl Default for Panel {
    fn default() -> Self {
        Self {
            tab: Tab::Flight,
            sent: Vec::new(),
            note: None,
        }
    }
}

impl Panel {
    /// Remembers a press that was sent, to wait for its answer.
    pub fn sent(&mut self, press: Press, answer: Receiver<Answer>, now: Instant) {
        self.note = None;
        self.sent.push(Sent {
            press,
            answer: Some(answer),
            since: now,
        });
    }

    /// Follows the presses on their way. Call it once a frame, whichever page is shown. Returns
    /// lines to print.
    pub fn follow(&mut self, frame: Option<&TelemetryStreamResponse>, now: Instant) -> Vec<String> {
        let mut lines = Vec::new();
        let mut note = None;
        self.sent.retain_mut(|sent| {
            let what = sent.press.describe();
            if let Some(answer) = &sent.answer {
                let problem = match answer.try_recv() {
                    Err(TryRecvError::Empty) => return true,
                    Ok(Ok(())) => None,
                    Ok(Err(problem)) => Some(problem),
                    Err(TryRecvError::Disconnected) => Some("The MFD lost the game.".to_owned()),
                };
                if let Some(problem) = problem {
                    lines.push(format!("Pressed {what}: {problem}"));
                    note = Some(format!("{}: {problem}", sent.press.setting.name));
                    return false;
                }
                lines.push(format!("Pressed {what}."));
                sent.answer = None;
                sent.since = now;
            }
            let wanted = if sent.press.on { Switch::On } else { Switch::Off };
            let shown = frame.and_then(|f| read::state(f, sent.press.setting.field));
            // With no reading there is nothing to wait for: the player left the seat, say.
            if shown.is_none() || shown == Some(wanted) {
                return false;
            }
            if now.duration_since(sent.since) < SHOWS_WITHIN {
                return true;
            }
            lines.push(format!("The game took {what}, but the setting did not change."));
            note = Some(format!(
                "{}: the game took it, but the setting did not change.",
                sent.press.setting.name
            ));
            false
        });
        if let Some(note) = note {
            self.note = Some((now, note));
        }
        lines
    }

    fn row(&self, game: &Game<'_>, setting: &'static Setting) -> Row {
        match self.sent.iter().find(|s| s.press.setting == setting) {
            Some(sent) => Row::Waiting(sent.press.on),
            None => game.row(setting),
        }
    }

    /// Draws the page. Returns the row the player pressed, if any.
    pub fn page(&mut self, ui: &mut Ui, game: &Game<'_>, now: Instant) -> Option<Press> {
        const TABS: f32 = 44.0;
        const FOOT: f32 = 20.0;
        const GAP: f32 = 4.0;
        ui.spacing_mut().item_spacing.y = GAP;

        #[allow(clippy::cast_precision_loss)]
        let count = Tab::ALL.len() as f32;
        let gap = ui.spacing().item_spacing.x;
        let width = (ui.available_width() - gap * (count - 1.0)) / count;
        ui.horizontal(|ui| {
            for tab in Tab::ALL {
                if tab_key(ui, width, TABS, tab.title(), self.tab == tab) {
                    self.tab = tab;
                }
            }
        });
        ui.add_space(GAP);

        // Rows as tall as fit, for fingers. When not even the shortest fit, the list scrolls.
        let room = ui.available_height() - FOOT - GAP;
        let settings = self.tab.settings();
        #[allow(clippy::cast_precision_loss)]
        let rows = settings.len() as f32;
        let height = ((room - GAP * (rows - 1.0)) / rows).floor().clamp(40.0, 56.0);
        let mut pressed = None;
        ScrollArea::vertical()
            .id_salt(self.tab.title())
            .max_height(room)
            .min_scrolled_height(room)
            .auto_shrink(false)
            .show(ui, |ui| {
                let width = ui.available_width();
                for setting in settings {
                    let row = self.row(game, setting);
                    if setting_row(ui, width, height, setting.name, row)
                        && let Row::Ready(on) = row
                    {
                        pressed = Some(Press { setting, on: !on });
                    }
                }
            });

        self.note.take_if(|(at, _)| now.duration_since(*at) > NOTE_FOR);
        match (&self.note, game.hint()) {
            (Some((_, note)), _) => footnote(ui, FOOT, note, AMBER),
            (None, Some(hint)) => footnote(ui, FOOT, hint, AMBER),
            (None, None) => footnote(ui, FOOT, "Each press is sent to the game once.", MUTED),
        }
        pressed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use eframe::egui::{
        self, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, TouchDeviceId, TouchId, TouchPhase,
        pos2, vec2,
    };
    use std::sync::mpsc::channel;

    fn all() -> impl Iterator<Item = &'static Setting> {
        Tab::ALL.into_iter().flat_map(Tab::settings)
    }

    fn named(name: &str) -> &'static Setting {
        all().find(|s| s.name == name).expect("a setting of that name")
    }

    fn offered() -> Vec<TriggerableAction> {
        demo::ACTIONS
            .iter()
            .map(|&(name, category, holdable)| TriggerableAction {
                action_name: name.to_owned(),
                category: category.to_owned(),
                holdable,
            })
            .collect()
    }

    /// Flying, in SCM, with weapons.
    fn flying() -> TelemetryStreamResponse {
        demo::frame_at(80.0, 1)
    }

    #[test]
    fn every_action_is_one_the_live_game_offers() {
        let live = include_str!("../docs/actions/live-2026-12-19.md");
        let demo = offered();
        for setting in all() {
            read::def(setting.field);
            for action in [setting.on, setting.off] {
                assert!(
                    live.contains(&format!("| `{action}` |")),
                    "{action} is not on the list"
                );
                assert!(
                    demo.iter().any(|a| a.action_name == action),
                    "the demo lacks {action}"
                );
            }
        }
    }

    #[test]
    fn each_press_makes_the_setting_what_the_player_asked_for() {
        let mut nav = flying();
        let vehicle = nav
            .vehicle
            .as_mut()
            .and_then(|v| v.state.as_mut())
            .expect("a ship");
        vehicle.master_mode.as_mut().expect("a master mode").mode = VehicleMasterMode::Navigation as i32;
        let actions = offered();
        for setting in all() {
            let mut frame = if setting.mode == Some(VehicleMasterMode::Navigation) {
                nav.clone()
            } else {
                flying()
            };
            for _ in 0..2 {
                let row = Game {
                    frame: &frame,
                    actions: &actions,
                    stale: false,
                }
                .row(setting);
                let Row::Ready(on) = row else {
                    panic!("{} is {row:?}", setting.name)
                };
                demo::press(&mut frame, Press { setting, on: !on }.action());
                let now = if on { Switch::Off } else { Switch::On };
                assert_eq!(read::state(&frame, setting.field), Some(now), "{}", setting.name);
            }
        }
    }

    #[test]
    fn a_row_that_cannot_be_set_says_why() {
        let (frame, actions) = (flying(), offered());
        let mut game = Game {
            frame: &frame,
            actions: &actions,
            stale: false,
        };
        assert_eq!(game.row(named("ENABLE COUPLED MODE")), Row::Ready(true));
        assert_eq!(
            game.row(named("ADVANCED HUD - NAV")),
            Row::Locked(Some(true), "IN NAV ONLY")
        );
        game.stale = true;
        assert_eq!(
            game.row(named("ENABLE COUPLED MODE")),
            Row::Locked(Some(true), "OLD DATA")
        );
        game.stale = false;
        game.actions = &[];
        assert_eq!(
            game.row(named("ENABLE COUPLED MODE")),
            Row::Locked(Some(true), "NOT OFFERED")
        );
        assert!(game.hint().is_some_and(|h| h.contains("Game Telemetry Actions")));
        let on_foot = demo::frame_at(2.0, 1);
        game.frame = &on_foot;
        assert_eq!(
            game.row(named("ENABLE COUPLED MODE")),
            Row::Locked(None, "NO DATA")
        );
    }

    #[test]
    fn a_press_waits_for_the_telemetry_to_show_it() {
        let (mut frame, now) = (flying(), Instant::now());
        let mut panel = Panel::default();
        let press = Press {
            setting: named("ENABLE GRAVITY COMPENSATION"),
            on: false,
        };
        let (tell, told) = channel();
        panel.sent(press, told, now);
        assert!(panel.follow(Some(&frame), now).is_empty());
        assert_eq!(panel.sent.len(), 1, "no answer yet");
        tell.send(Ok(())).expect("it listens");
        assert_eq!(panel.follow(Some(&frame), now).len(), 1);
        assert_eq!(panel.sent.len(), 1, "taken, not shown yet");
        demo::press(&mut frame, press.action());
        assert!(panel.follow(Some(&frame), now).is_empty());
        assert!(panel.sent.is_empty() && panel.note.is_none());
    }

    #[test]
    fn a_press_that_does_nothing_is_told_and_not_repeated() {
        let (frame, now) = (flying(), Instant::now());
        let mut panel = Panel::default();
        let press = Press {
            setting: named("ENABLE GRAVITY COMPENSATION"),
            on: false,
        };
        let (tell, told) = channel();
        panel.sent(press, told, now);
        tell.send(Err("too soon.".to_owned())).expect("it listens");
        let lines = panel.follow(Some(&frame), now);
        assert!(lines[0].contains("v_ifcs_gravity_compensation_off") && lines[0].contains("too soon"));
        assert!(panel.sent.is_empty() && panel.note.is_some());

        let (tell, told) = channel();
        panel.sent(press, told, now);
        assert!(panel.note.is_none(), "a new press clears the old note");
        tell.send(Ok(())).expect("it listens");
        panel.follow(Some(&frame), now);
        panel.follow(Some(&frame), now + SHOWS_WITHIN);
        assert!(panel.sent.is_empty() && panel.note.is_some());
    }

    /// One frame of the page in the window it opens with.
    fn draw(ctx: &egui::Context, panel: &mut Panel, game: &Game<'_>, events: Vec<Event>) -> Option<Press> {
        draw_in(484.0, ctx, panel, game, events)
    }

    fn draw_in(
        height: f32,
        ctx: &egui::Context,
        panel: &mut Panel,
        game: &Game<'_>,
        events: Vec<Event>,
    ) -> Option<Press> {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(796.0, height))),
            events,
            ..RawInput::default()
        };
        let mut pressed = None;
        let mut output = ctx.run_ui(input, |ui| {
            pressed = panel.page(ui, game, Instant::now()).or(pressed);
        });
        output.textures_delta.clear();
        pressed
    }

    /// What egui gets from a touch screen when a finger comes down or lifts.
    fn touch(pos: Pos2, down: bool) -> Vec<Event> {
        let finger = Event::Touch {
            device_id: TouchDeviceId(1),
            id: TouchId(1),
            phase: if down { TouchPhase::Start } else { TouchPhase::End },
            pos,
            force: None,
        };
        let button = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: down,
            modifiers: Modifiers::NONE,
        };
        if down {
            vec![finger, Event::PointerMoved(pos), button]
        } else {
            vec![finger, button, Event::PointerGone]
        }
    }

    #[test]
    fn only_a_press_sends_an_action_and_only_one() {
        let (ctx, actions) = (egui::Context::default(), offered());
        let mut panel = Panel::default();
        // The telemetry changing never does.
        for second in 0..185 {
            let frame = demo::frame_at(f64::from(second), 1);
            let game = Game {
                frame: &frame,
                actions: &actions,
                stale: false,
            };
            assert_eq!(draw(&ctx, &mut panel, &game, Vec::new()), None);
        }
        // A finger on the name of the first row, far from its switch.
        let frame = flying();
        let game = Game {
            frame: &frame,
            actions: &actions,
            stale: false,
        };
        draw(&ctx, &mut panel, &game, Vec::new());
        let at = pos2(120.0, 78.0);
        assert_eq!(draw(&ctx, &mut panel, &game, touch(at, true)), None);
        let press = draw(&ctx, &mut panel, &game, touch(at, false)).expect("a press");
        assert_eq!(press.setting.name, "ENABLE COUPLED MODE");
        assert_eq!(press.action(), "v_ifcs_vector_decoupling_on");
        let (_tell, told) = channel();
        panel.sent(press, told, Instant::now());
        // Until the answer comes, the same row does nothing.
        assert_eq!(draw(&ctx, &mut panel, &game, touch(at, true)), None);
        assert_eq!(draw(&ctx, &mut panel, &game, touch(at, false)), None);
    }

    #[test]
    fn a_swipe_over_the_rows_presses_nothing() {
        let (ctx, actions, frame) = (egui::Context::default(), offered(), flying());
        let mut panel = Panel::default();
        let game = Game {
            frame: &frame,
            actions: &actions,
            stale: false,
        };
        draw(&ctx, &mut panel, &game, Vec::new());
        draw(&ctx, &mut panel, &game, touch(pos2(200.0, 300.0), true));
        for y in [280.0, 240.0, 200.0] {
            draw(&ctx, &mut panel, &game, vec![Event::PointerMoved(pos2(200.0, y))]);
        }
        assert_eq!(
            draw(&ctx, &mut panel, &game, touch(pos2(200.0, 200.0), false)),
            None
        );
    }

    #[test]
    fn a_finger_scrolls_a_list_that_does_not_fit() {
        let (ctx, actions, frame) = (egui::Context::default(), offered(), flying());
        let mut panel = Panel::default();
        let game = Game {
            frame: &frame,
            actions: &actions,
            stale: false,
        };
        let mut draw = |events| draw_in(300.0, &ctx, &mut panel, &game, events);
        // The first touch the window gets tells egui there is a touch screen: here, on a tab.
        draw(Vec::new());
        draw(touch(pos2(100.0, 20.0), true));
        draw(touch(pos2(100.0, 20.0), false));
        draw(touch(pos2(200.0, 250.0), true));
        for y in [240.0, 200.0, 160.0, 120.0, 80.0] {
            assert_eq!(draw(vec![Event::PointerMoved(pos2(200.0, y))]), None);
        }
        assert_eq!(draw(touch(pos2(200.0, 80.0), false)), None);
        for _ in 0..60 {
            draw(Vec::new());
        }
        // A tap far from where the finger lifted doesn't move the list.
        let last = pos2(200.0, 250.0);
        for _ in 0..2 {
            draw(touch(last, true));
            draw(Vec::new());
            let press = draw(touch(last, false)).expect("a press");
            assert_eq!(press.setting.name, "ENABLE LIGHT AMPLIFICATION");
        }
    }
}
