//! What the player can press: a [`Control`] pairs what the telemetry says of one thing on the
//! ship with the game's own actions for it. The buttons under the pages ([`crate::deck`]), what is
//! on the wheels ([`crate::wheel`]) and the switches of the CFG page ([`crate::config`]) are all
//! controls.
//!
//! CIG's terms: "Send only documented commands that the player deliberately initiates", and a
//! display's update "must never trigger a gameplay action". So a [`Press`] is made only where the
//! player presses, and is sent once: nothing repeats one, or makes one from the telemetry. What
//! a control shows is what the telemetry says, not what was pressed.

use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use sc_telemetry_proto::v1::{
    ActorOperatorMode, QuantumTravelState, TelemetryStreamResponse, TriggerableAction,
    VehicleComponentDeploymentState as Deployment, VehicleMasterMode, VehicleState, VehicleType,
    vehicle_door_state::{DoorLockState, DoorOpenState},
};

use crate::link::Answer;
use crate::read::{self, Switch};
use crate::widgets::Row;

/// Where the telemetry shows how a control stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reads {
    /// Nowhere: the game sends nothing about it.
    Nothing,
    /// An on/off field, by its id in CIG's catalog.
    Field(&'static str),
    /// On when deployed.
    Gear,
    Vtol,
    Transform,
    /// On when open.
    Doors,
    /// On when locked.
    Locks,
    /// On in this master mode.
    Master(VehicleMasterMode),
    /// On in this operator mode.
    Operator(ActorOperatorMode),
    /// On while aligning for quantum travel or in it.
    Travel,
    /// The advanced HUD of the master mode the ship is in: each has a setting of its own.
    AdvancedHud,
}

/// How a control stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    On,
    Off,
    /// On its way to on or off.
    Moving(bool),
    NotFitted,
}

impl Reading {
    /// On or off, or which of them it is on its way to.
    pub fn on(self) -> Option<bool> {
        match self {
            Reading::On => Some(true),
            Reading::Off => Some(false),
            Reading::Moving(to) => Some(to),
            Reading::NotFitted => None,
        }
    }
}

impl Reads {
    pub fn read(self, frame: &TelemetryStreamResponse) -> Option<Reading> {
        let on = |on: bool| if on { Reading::On } else { Reading::Off };
        let deployment = |state: Option<i32>| {
            Some(match state.map(Deployment::try_from) {
                Some(Ok(Deployment::Deployed)) => Reading::On,
                Some(Ok(Deployment::Retracted)) => Reading::Off,
                Some(Ok(Deployment::Deploying)) => Reading::Moving(true),
                Some(Ok(Deployment::Retracting)) => Reading::Moving(false),
                None => Reading::NotFitted,
                Some(_) => return None,
            })
        };
        let flight = || ship(frame)?.flight.as_ref()?.state.as_ref();
        match self {
            Reads::Nothing => None,
            Reads::Field(id) => Some(match read::state(frame, id)? {
                Switch::On => Reading::On,
                Switch::Off => Reading::Off,
                Switch::NotFitted => Reading::NotFitted,
            }),
            Reads::AdvancedHud => {
                let mode = ship(frame)?.master_mode.as_ref()?.mode;
                let field = match VehicleMasterMode::try_from(mode) {
                    Ok(VehicleMasterMode::Scm) => "hud_adv_scm",
                    Ok(VehicleMasterMode::Navigation) => "hud_adv_nav",
                    _ => return None,
                };
                Reads::Field(field).read(frame)
            }
            Reads::Gear => deployment(flight()?.gear),
            Reads::Vtol => deployment(flight()?.vtol),
            Reads::Transform => deployment(flight()?.transformation),
            Reads::Doors => match DoorOpenState::try_from(ship(frame)?.doors.as_ref()?.open_state) {
                Ok(DoorOpenState::Opened) => Some(Reading::On),
                Ok(DoorOpenState::Closed) => Some(Reading::Off),
                _ => None,
            },
            Reads::Locks => match DoorLockState::try_from(ship(frame)?.doors.as_ref()?.lock_state) {
                Ok(DoorLockState::Locked) => Some(Reading::On),
                Ok(DoorLockState::Unlocked) => Some(Reading::Off),
                _ => None,
            },
            Reads::Master(mode) => {
                let now = ship(frame)?.master_mode.as_ref()?;
                Some(if VehicleMasterMode::try_from(now.mode) != Ok(mode) {
                    Reading::Off
                } else if now.spooled {
                    Reading::On
                } else {
                    Reading::Moving(true)
                })
            }
            Reads::Operator(mode) => {
                let now = frame.actor.as_ref()?.state.as_ref()?.operator_mode?;
                Some(on(ActorOperatorMode::try_from(now) == Ok(mode)))
            }
            Reads::Travel => {
                let now = ship(frame)?.quantum_travel.as_ref()?.state;
                Some(on(matches!(
                    QuantumTravelState::try_from(now),
                    Ok(QuantumTravelState::Aligning | QuantumTravelState::Traveling)
                )))
            }
        }
    }
}

pub fn ship(frame: &TelemetryStreamResponse) -> Option<&VehicleState> {
    frame.vehicle.as_ref()?.state.as_ref()
}

/// A ship off the ground.
fn flying(frame: &TelemetryStreamResponse) -> bool {
    ship(frame).is_some_and(|s| {
        let state = s.flight.as_ref().and_then(|f| f.state.as_ref());
        VehicleType::try_from(s.r#type) == Ok(VehicleType::Spaceship) && state.is_some_and(|f| !f.is_landed)
    })
}

/// When a control takes holding down for [`HOLD`] rather than a tap, as a tap by mistake would
/// do harm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Never,
    Always,
    /// Off the ground.
    Flying,
    /// Off the ground, to turn it on.
    FlyingOn,
    /// Off the ground, to turn it off.
    FlyingOff,
    /// In quantum travel.
    Travelling,
}

/// How long to hold a control that takes holding.
pub const HOLD: Duration = Duration::from_secs(1);

/// One thing on the ship or the player, and the game's actions for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Control {
    pub name: &'static str,
    pub reads: Reads,
    pub on: &'static str,
    /// The same as `on` for one the game only offers as a toggle.
    pub off: &'static str,
    /// It has an off: a press asks for the opposite of what the telemetry says. Otherwise a press
    /// always sends `on`, whatever it shows.
    switch: bool,
    /// What to call on and off.
    pub words: (&'static str, &'static str),
    hold: Hold,
    /// The master mode the ship must be in for the action to reach this.
    mode: Option<VehicleMasterMode>,
}

impl Control {
    /// Something with an on and an off.
    pub const fn switch(name: &'static str, reads: Reads, on: &'static str, off: &'static str) -> Self {
        Self {
            name,
            reads,
            on,
            off,
            switch: true,
            words: ("ON", "OFF"),
            hold: Hold::Never,
            mode: None,
        }
    }

    /// Something that happens when pressed.
    pub const fn key(name: &'static str, action: &'static str) -> Self {
        Self {
            name,
            reads: Reads::Nothing,
            on: action,
            off: action,
            switch: false,
            words: ("ACTIVE", ""),
            hold: Hold::Never,
            mode: None,
        }
    }

    /// A key that shows whether what it asks for is so.
    pub const fn reading(mut self, reads: Reads) -> Self {
        self.reads = reads;
        self
    }

    pub const fn words(mut self, on: &'static str, off: &'static str) -> Self {
        self.words = (on, off);
        self
    }

    pub const fn hold(mut self, hold: Hold) -> Self {
        self.hold = hold;
        self
    }

    pub const fn only_in(mut self, mode: VehicleMasterMode) -> Self {
        self.mode = Some(mode);
        self
    }

    /// Whether they are the same thing, under whatever name.
    fn same(&self, other: &Control) -> bool {
        (self.reads, self.on, self.off) == (other.reads, other.on, other.off)
    }

    /// A press of it, for how it stands.
    pub fn press(&'static self, on: Option<bool>) -> Press {
        Press {
            control: self,
            want: if self.switch { on.map(|on| !on) } else { None },
        }
    }
}

/// What the game says now.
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

    /// Whether the player can press it, how it stands, and if they can't, why.
    fn row(&self, control: &Control) -> Row {
        let reading = control.reads.read(self.frame);
        let on = reading.and_then(Reading::on);
        if self.stale {
            return Row::Locked(on, "OLD DATA");
        }
        if reading == Some(Reading::NotFitted) {
            return Row::Locked(None, "NOT AVAILABLE");
        }
        // Without its state, a switch can't know which way to go.
        if control.switch && on.is_none() {
            return Row::Locked(None, "NO DATA");
        }
        if !(self.offers(control.on) && self.offers(control.off)) {
            return Row::Locked(on, "NOT OFFERED");
        }
        let mode = ship(self.frame)
            .and_then(|s| s.master_mode.as_ref())
            .and_then(|m| VehicleMasterMode::try_from(m.mode).ok());
        match control.mode {
            Some(needs) if mode != Some(needs) => Row::Locked(
                on,
                if needs == VehicleMasterMode::Scm {
                    "IN SCM ONLY"
                } else {
                    "IN NAV ONLY"
                },
            ),
            _ => Row::Ready(on),
        }
    }

    /// Whether this press takes holding down now.
    pub fn takes_holding(&self, press: &Press) -> bool {
        match press.control.hold {
            Hold::Never => false,
            Hold::Always => true,
            Hold::Flying => flying(self.frame),
            Hold::FlyingOn => flying(self.frame) && press.want == Some(true),
            Hold::FlyingOff => flying(self.frame) && press.want == Some(false),
            Hold::Travelling => Reads::Travel.read(self.frame) == Some(Reading::On),
        }
    }

    /// Whether the player must turn Game Telemetry Actions on first.
    pub fn actions_off(&self) -> bool {
        self.actions.is_empty()
    }
}

/// A press by the player: the action to send, once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub control: &'static Control,
    /// What the player wants a switch to be; `None` for a key.
    pub want: Option<bool>,
}

impl Press {
    pub fn action(&self) -> &'static str {
        if self.want == Some(false) {
            self.control.off
        } else {
            self.control.on
        }
    }

    fn describe(&self) -> String {
        let to = match self.want {
            Some(true) => " on",
            Some(false) => " off",
            None => "",
        };
        format!("{}{to} ({})", self.control.name, self.action())
    }
}

/// A press on its way: until the telemetry shows the change, its control waits and can't be
/// pressed again.
struct Sent {
    press: Press,
    /// The game's answer, until it has come.
    answer: Option<Receiver<Answer>>,
    /// When the press was sent, then when the game took it.
    since: Instant,
}

/// How long after the game took an action the telemetry may take to show it.
const SHOWS_WITHIN: Duration = Duration::from_secs(2);
/// How long a key shows that it was sent. The game refuses the same action again within 200 ms.
const KEY_SHOWS: Duration = Duration::from_millis(200);
/// How long a note about a failed press stays.
const NOTE_FOR: Duration = Duration::from_secs(6);

/// The presses on their way, wherever they were pressed.
#[derive(Default)]
pub struct Desk {
    sent: Vec<Sent>,
    note: Option<(Instant, String)>,
}

impl Desk {
    /// Remembers a press that was sent, to wait for its answer.
    pub fn sent(&mut self, press: Press, answer: Receiver<Answer>, now: Instant) {
        self.note = None;
        self.sent.push(Sent {
            press,
            answer: Some(answer),
            since: now,
        });
    }

    /// Shows the player a line for a few seconds.
    pub fn tell(&mut self, note: String, now: Instant) {
        self.note = Some((now, note));
    }

    /// The line to show the player now, if any.
    pub fn note(&self, now: Instant) -> Option<&str> {
        let (at, note) = self.note.as_ref()?;
        (now.saturating_duration_since(*at) < NOTE_FOR).then_some(note)
    }

    /// How a control stands, with any press of it that is on its way.
    pub fn row(&self, game: &Game<'_>, control: &Control) -> Row {
        match self.sent.iter().find(|s| s.press.control.same(control)) {
            Some(sent) => Row::Waiting(sent.press.want),
            None => game.row(control),
        }
    }

    /// Follows the presses on their way. Call it once a frame, whichever page is shown. Returns
    /// lines to print.
    pub fn follow(&mut self, frame: Option<&TelemetryStreamResponse>, now: Instant) -> Vec<String> {
        let mut lines = Vec::new();
        let mut note = None;
        self.sent.retain_mut(|sent| {
            let what = sent.press.describe();
            let name = sent.press.control.name;
            if let Some(answer) = &sent.answer {
                let problem = match answer.try_recv() {
                    Err(TryRecvError::Empty) => return true,
                    Ok(Ok(())) => None,
                    Ok(Err(problem)) => Some(problem),
                    Err(TryRecvError::Disconnected) => Some("the MFD lost the game.".to_owned()),
                };
                if let Some(problem) = problem {
                    lines.push(format!("Pressed {what}: {problem}"));
                    note = Some(format!("{name}: {problem}"));
                    return false;
                }
                lines.push(format!("Pressed {what}."));
                sent.answer = None;
                sent.since = now;
            }
            let since = now.saturating_duration_since(sent.since);
            let Some(want) = sent.press.want else {
                return since < KEY_SHOWS;
            };
            let shown = frame
                .and_then(|f| sent.press.control.reads.read(f))
                .and_then(Reading::on);
            // With no reading there is nothing to wait for: the player left the seat, say.
            if shown.is_none() || shown == Some(want) {
                return false;
            }
            if since < SHOWS_WITHIN {
                return true;
            }
            lines.push(format!("The game took {what}, but it did not change."));
            note = Some(format!("{name}: the game took it, but nothing changed."));
            false
        });
        if let Some(note) = note {
            self.tell(note, now);
        }
        lines
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{config, controls, deck, demo, emotes};
    use std::sync::mpsc::channel;

    /// Every control of the MFD, with those of the CFG page.
    pub fn all() -> impl Iterator<Item = &'static Control> {
        config::Tab::ALL
            .into_iter()
            .flat_map(config::Tab::controls)
            .chain(deck::DECKS.iter().flat_map(|d| d.controls))
            .chain(
                controls::GROUPS
                    .iter()
                    .chain([&controls::MINING, &controls::SALVAGE])
                    .chain(&emotes::GROUPS)
                    .flat_map(|g| g.controls),
            )
    }

    pub fn named(name: &str) -> &'static Control {
        all().find(|c| c.name == name).expect("a control of that name")
    }

    pub fn offered() -> Vec<TriggerableAction> {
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
    pub fn flying_frame() -> TelemetryStreamResponse {
        demo::frame_at(80.0, 1)
    }

    #[test]
    fn every_action_is_one_the_live_game_offers() {
        let live = include_str!("../docs/actions/live-2026-12-19.md");
        let demo = offered();
        for control in all() {
            if let Reads::Field(id) = control.reads {
                read::def(id);
            }
            for action in [control.on, control.off] {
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
    fn nothing_on_the_mfd_ejects_or_blows_up_the_ship() {
        for control in all() {
            for action in [control.on, control.off] {
                assert!(!["v_eject", "v_self_destruct"].contains(&action));
            }
        }
    }

    #[test]
    fn each_press_of_a_switch_makes_it_what_the_player_asked_for() {
        let mut nav = flying_frame();
        let vehicle = nav
            .vehicle
            .as_mut()
            .and_then(|v| v.state.as_mut())
            .expect("a ship");
        vehicle.master_mode.as_mut().expect("a master mode").mode = VehicleMasterMode::Navigation as i32;
        let actions = offered();
        // The demo's ship does not transform.
        for control in all().filter(|c| c.switch && c.reads != Reads::Transform) {
            let mut frame = if control.mode == Some(VehicleMasterMode::Navigation) {
                nav.clone()
            } else {
                flying_frame()
            };
            for _ in 0..2 {
                let row = Game {
                    frame: &frame,
                    actions: &actions,
                    stale: false,
                }
                .row(control);
                let Row::Ready(Some(on)) = row else {
                    panic!("{} is {row:?}", control.name)
                };
                let press = control.press(Some(on));
                demo::press(&mut frame, press.action());
                let shows = control.reads.read(&frame).and_then(Reading::on);
                assert_eq!(shows, Some(!on), "{}", control.name);
            }
        }
    }

    #[test]
    fn one_that_cannot_be_pressed_says_why() {
        let (frame, actions) = (flying_frame(), offered());
        let mut game = Game {
            frame: &frame,
            actions: &actions,
            stale: false,
        };
        let coupled = named("ENABLE COUPLED MODE");
        assert_eq!(game.row(coupled), Row::Ready(Some(true)));
        assert_eq!(game.row(named("PING")), Row::Ready(None));
        assert_eq!(
            game.row(named("ADVANCED HUD - NAV")),
            Row::Locked(Some(true), "IN NAV ONLY")
        );
        assert_eq!(game.row(named("TRANSFORM")), Row::Locked(None, "NOT AVAILABLE"));
        game.stale = true;
        assert_eq!(game.row(coupled), Row::Locked(Some(true), "OLD DATA"));
        game.stale = false;
        game.actions = &[];
        assert_eq!(game.row(coupled), Row::Locked(Some(true), "NOT OFFERED"));
        assert!(game.actions_off());
        let on_foot = demo::frame_at(2.0, 1);
        game.frame = &on_foot;
        assert_eq!(game.row(coupled), Row::Locked(None, "NO DATA"));
    }

    #[test]
    fn what_would_do_harm_in_flight_takes_holding() {
        let actions = offered();
        let (air, ground, travel) = (
            demo::frame_at(80.0, 1),
            demo::frame_at(12.0, 1),
            demo::frame_at(110.0, 1),
        );
        let game = |frame| Game {
            frame,
            actions: &actions,
            stale: false,
        };
        let (air, ground, travel) = (game(&air), game(&ground), game(&travel));
        let off = |name| named(name).press(Some(true));
        let on = |name| named(name).press(Some(false));
        assert!(air.takes_holding(&off("ENGINES")) && !air.takes_holding(&on("ENGINES")));
        assert!(!ground.takes_holding(&off("ENGINES")));
        assert!(air.takes_holding(&on("DOORS")) && !air.takes_holding(&off("DOORS")));
        assert!(air.takes_holding(&on("EXIT SEAT")) && !ground.takes_holding(&on("EXIT SEAT")));
        assert!(travel.takes_holding(&on("JUMP")) && !air.takes_holding(&on("JUMP")));
        assert!(ground.takes_holding(&on("JETTISON")));
        assert!(!air.takes_holding(&off("LANDING GEAR")));
    }

    #[test]
    fn a_press_waits_for_the_telemetry_to_show_it() {
        let (mut frame, now) = (flying_frame(), Instant::now());
        let mut desk = Desk::default();
        let press = named("ENABLE GRAVITY COMPENSATION").press(Some(true));
        let (tell, told) = channel();
        desk.sent(press, told, now);
        assert!(desk.follow(Some(&frame), now).is_empty());
        assert_eq!(desk.sent.len(), 1, "no answer yet");
        tell.send(Ok(())).expect("it listens");
        assert_eq!(desk.follow(Some(&frame), now).len(), 1);
        assert_eq!(desk.sent.len(), 1, "taken, not shown yet");
        demo::press(&mut frame, press.action());
        assert!(desk.follow(Some(&frame), now).is_empty());
        assert!(desk.sent.is_empty() && desk.note(now).is_none());
    }

    #[test]
    fn a_press_that_does_nothing_is_told_and_not_repeated() {
        let (frame, now) = (flying_frame(), Instant::now());
        let mut desk = Desk::default();
        let press = named("ENABLE GRAVITY COMPENSATION").press(Some(true));
        let (tell, told) = channel();
        desk.sent(press, told, now);
        tell.send(Err("too soon.".to_owned())).expect("it listens");
        let lines = desk.follow(Some(&frame), now);
        assert!(lines[0].contains("v_ifcs_gravity_compensation_off") && lines[0].contains("too soon"));
        assert!(desk.sent.is_empty() && desk.note(now).is_some());
        assert!(desk.note(now + NOTE_FOR).is_none(), "the note goes");

        let (tell, told) = channel();
        desk.sent(press, told, now);
        assert!(desk.note(now).is_none(), "a new press clears the old note");
        tell.send(Ok(())).expect("it listens");
        desk.follow(Some(&frame), now);
        let later = now + SHOWS_WITHIN;
        desk.follow(Some(&frame), later);
        assert!(desk.sent.is_empty() && desk.note(later).is_some());
    }

    #[test]
    fn a_control_waits_under_all_its_names() {
        let (frame, actions, now) = (flying_frame(), offered(), Instant::now());
        let game = Game {
            frame: &frame,
            actions: &actions,
            stale: false,
        };
        let mut desk = Desk::default();
        let (_tell, told) = channel();
        desk.sent(named("COUPLED").press(Some(true)), told, now);
        assert_eq!(
            desk.row(&game, named("ENABLE COUPLED MODE")),
            Row::Waiting(Some(false))
        );
        assert_eq!(desk.row(&game, named("CRUISE")), Row::Ready(Some(false)));
    }
}
