//! The buttons under the pages, and the rule that says what the player is doing: on the ground,
//! landing, flying, fighting and so on. Each of those has the buttons a player reaches for then,
//! and AUTO picks the page the same way.
//!
//! The buttons change under the player's hand, so a change waits until the new situation has
//! lasted a second and no finger is down, and the new buttons take no press for half a second.
//! What is on several decks keeps its place: LANDING GEAR in the fifth, LIGHTS in the sixth.

use std::time::{Duration, Instant};

use eframe::egui::{Rect, Sense, Ui, pos2, vec2};
use sc_telemetry_proto::v1::{
    ActorCrewRole, ActorLocomotionState, ActorOperatorMode, GameState, QuantumTravelState,
    TelemetryStreamResponse, VehicleType,
};

use crate::buttons::{Hand, Touch, look};
use crate::control::{Control, Desk, Game, Press, Reading, Reads, ship as vehicle};
#[allow(clippy::wildcard_imports)]
use crate::controls::*;
use crate::emotes;
use crate::pages::Page;
use crate::theme::{AMBER, DIM, MUTED, ON};
use crate::widgets::{DeckKey, Row, deck_key, section_with_note};

/// What the player is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situation {
    Menu,
    OnFoot,
    /// In a seat that neither flies nor shoots.
    Crew,
    Turret,
    Mining,
    Salvage,
    Quantum,
    Ground,
    /// Near the ground, or with the gear down: taking off counts too.
    Landing,
    Combat,
    Scanning,
    Flight,
}

impl Situation {
    /// The page AUTO shows.
    pub fn page(self) -> Page {
        match self {
            Situation::Menu => Page::System,
            Situation::OnFoot => Page::Pilot,
            Situation::Mining => Page::Mining,
            // It has something for every seat.
            _ => Page::Ship,
        }
    }

    /// What the player is doing in `frame`. `before` is what they were doing: leaving the
    /// ground's neighbourhood takes a little more height and speed than coming into it, so it
    /// doesn't flicker at the edge.
    pub fn of(frame: &TelemetryStreamResponse, before: Option<Situation>) -> Situation {
        let in_game = frame
            .game
            .as_ref()
            .is_some_and(|g| g.state == GameState::InGame as i32);
        let Some(actor) = frame.actor.as_ref().and_then(|a| a.state.as_ref()) else {
            return Situation::Menu;
        };
        if !in_game {
            return Situation::Menu;
        }
        let seated = ActorLocomotionState::try_from(actor.locomotion) == Ok(ActorLocomotionState::Seated);
        let (true, Some(ship)) = (seated, vehicle(frame)) else {
            return Situation::OnFoot;
        };
        let mode = actor
            .operator_mode
            .and_then(|m| ActorOperatorMode::try_from(m).ok());
        let role = ActorCrewRole::try_from(actor.crew_role);
        match mode {
            Some(ActorOperatorMode::Mining) => return Situation::Mining,
            Some(ActorOperatorMode::Salvage) => return Situation::Salvage,
            Some(ActorOperatorMode::Turret) => return Situation::Turret,
            _ if role == Ok(ActorCrewRole::Gunner) => return Situation::Turret,
            _ => {}
        }
        let fighting = matches!(mode, Some(ActorOperatorMode::Combat | ActorOperatorMode::Missile));
        if role != Ok(ActorCrewRole::Pilot) {
            return if fighting {
                Situation::Combat
            } else {
                Situation::Crew
            };
        }
        let travel = ship
            .quantum_travel
            .as_ref()
            .and_then(|q| QuantumTravelState::try_from(q.state).ok());
        if matches!(
            travel,
            Some(QuantumTravelState::Aligning | QuantumTravelState::Traveling)
        ) {
            return Situation::Quantum;
        }
        let flies = matches!(
            VehicleType::try_from(ship.r#type),
            Ok(VehicleType::Spaceship | VehicleType::Unspecified) | Err(_)
        );
        if !flies {
            return if fighting {
                Situation::Combat
            } else {
                Situation::Ground
            };
        }
        // On the pad and coming down to it come before combat: guns mode may well be on there.
        let flight = ship.flight.as_ref();
        if flight.and_then(|f| f.state.as_ref()).is_some_and(|f| f.is_landed) {
            return Situation::Ground;
        }
        let landing = before == Some(Situation::Landing);
        let instruments = flight.and_then(|f| f.instruments.as_ref());
        let speed = instruments.map_or(f32::MAX, |i| i.speed);
        // `altitude` is only sent near a planet; without one the height over the ground is no reading.
        let height = instruments.map_or(f32::MAX, |i| i.altitude.map_or(f32::MAX, |_| i.radar_altitude));
        // Not at speed: some ships' gear may never fold, and a forgotten one is no landing.
        let gear_down = Reads::Gear.read(frame).and_then(Reading::on) == Some(true);
        if gear_down && speed < if landing { 150.0 } else { 120.0 } {
            return Situation::Landing;
        }
        match mode {
            _ if fighting => return Situation::Combat,
            Some(ActorOperatorMode::QuantumNavigation) => return Situation::Quantum,
            Some(ActorOperatorMode::Scanning) => return Situation::Scanning,
            _ => {}
        }
        let (low, slow) = if landing { (150.0, 60.0) } else { (100.0, 40.0) };
        if height < low && speed < slow {
            return Situation::Landing;
        }
        Situation::Flight
    }
}

/// How long a new situation must last before the MFD follows it.
const LASTS: Duration = Duration::from_secs(1);

/// Follows what the player is doing.
#[derive(Default)]
pub struct Watch {
    shown: Option<Situation>,
    next: Option<(Situation, Instant)>,
}

impl Watch {
    /// The situation to show. `touching`: a finger or button is down or just lifted, so nothing
    /// changes now.
    pub fn follow(&mut self, frame: &TelemetryStreamResponse, now: Instant, touching: bool) -> Situation {
        let is = Situation::of(frame, self.shown);
        let shown = *self.shown.get_or_insert(is);
        if is == shown {
            self.next = None;
            return shown;
        }
        match self.next {
            Some((next, since)) if next == is => {
                if !touching && now.saturating_duration_since(since) >= LASTS {
                    self.next = None;
                    self.shown = Some(is);
                    return is;
                }
            }
            _ => self.next = Some((is, now)),
        }
        shown
    }

    /// The situation last followed, once there was a frame.
    pub fn now(&self) -> Option<Situation> {
        self.shown
    }
}

/// What the player pressed under a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tap {
    Press(Press),
    /// The key that opens and closes the page's wheel. It sends nothing.
    Wheel,
}

/// A page's buttons, in one row.
pub struct Deck {
    pub title: &'static str,
    pub controls: &'static [Control],
    /// The key at the end that opens the page's wheel.
    wheel: Option<&'static str>,
}

/// The buttons of the SHIP page: six, and the key for all the others.
const fn ship(title: &'static str, controls: &'static [Control]) -> Deck {
    Deck {
        title,
        controls,
        wheel: Some("ALL CONTROLS"),
    }
}

static GROUND: Deck = ship(
    "ON THE GROUND",
    &[FLIGHT_READY, DOORS, LOCKS, CALL_ATC, GEAR, LIGHTS],
);
static LANDING: Deck = ship(
    "TAKE-OFF AND LANDING",
    &[LIMITER, PROXIMITY, CALL_ATC, VTOL, GEAR, LIGHTS],
);
static FLIGHT: Deck = ship("FLYING", &[SCM, NAV, COUPLED, CRUISE, GEAR, LIGHTS]);
static COMBAT: Deck = ship("COMBAT", &[SCM, NAV, COUPLED, G_SAFE, GIMBALS, GUNS]);
static TURRET: Deck = ship("TURRET", &[GIMBALS, STAGGER, PRECISION, LIGHT_AMP, PING, LIGHTS]);
static QUANTUM: Deck = ship("QUANTUM TRAVEL", &[SCM, NAV, QUANTUM_MODE, JUMP, STARMAP, LIGHTS]);
static MINING: Deck = ship(
    "MINING",
    &[LASER_TYPE, MODULE_1, MODULE_2, MODULE_3, JETTISON, LIGHTS],
);
static SALVAGE: Deck = ship(
    "SALVAGE",
    &[
        ALL_HEADS,
        LEFT_HEAD,
        RIGHT_HEAD,
        FRACTURE,
        DISINTEGRATE,
        MODIFIERS,
    ],
);
static SCANNING: Deck = ship(
    "SCANNING",
    &[SCAN, FOCUS_LESS, FOCUS_MORE, PING, FLIGHT_MODE, LIGHTS],
);
static CREW: Deck = ship("ON BOARD", &[DOORS, LOCKS, PING, EXIT_SEAT, GEAR, LIGHTS]);
static NAVIGATION: Deck = Deck {
    title: "NAVIGATION",
    controls: &[SCM, NAV, QUANTUM_MODE, JUMP, STARMAP],
    wheel: None,
};
/// Under the MINING page, in every seat and on foot: what can't be used there is dark.
static AT_THE_ROCK: Deck = Deck {
    title: "MINING",
    controls: &[
        MINING_MODE,
        PING,
        LASER_TYPE,
        MODULE_1,
        MODULE_2,
        MODULE_3,
        JETTISON,
    ],
    wheel: None,
};
static ON_FOOT: Deck = Deck {
    title: "ON FOOT",
    controls: &[
        Control::key("FLASHLIGHT", "toggle_flashlight"),
        Control::key("HELMET", "toggleEquipHelmet"),
        Control::key("WIPE VISOR", "visor_wipe"),
        Control::key("INVENTORY", "pc_pit_inventory"),
        Control::key("MOBIGLAS", "mobiglas"),
        STARMAP,
    ],
    wheel: Some("EMOTES"),
};

#[cfg(test)]
pub static DECKS: [&Deck; 13] = [
    &GROUND,
    &LANDING,
    &FLIGHT,
    &COMBAT,
    &TURRET,
    &QUANTUM,
    &MINING,
    &SALVAGE,
    &SCANNING,
    &CREW,
    &NAVIGATION,
    &AT_THE_ROCK,
    &ON_FOOT,
];

impl Deck {
    fn keys(&self) -> usize {
        self.controls.len() + usize::from(self.wheel.is_some())
    }

    /// Tall enough for a finger. The pages over them make use of all the room they get.
    fn key_height(room: f32) -> f32 {
        (room * 0.122).floor().clamp(48.0, 60.0)
    }
}

/// The buttons under a page. SHIP follows what the player is doing even when they chose the page;
/// the others have their own.
pub fn of(page: Page, situation: Situation) -> Option<&'static Deck> {
    Some(match page {
        Page::Ship => match situation {
            Situation::Ground | Situation::OnFoot | Situation::Menu => &GROUND,
            Situation::Landing => &LANDING,
            Situation::Flight => &FLIGHT,
            Situation::Combat => &COMBAT,
            Situation::Turret => &TURRET,
            Situation::Quantum => &QUANTUM,
            Situation::Mining => &MINING,
            Situation::Salvage => &SALVAGE,
            Situation::Scanning => &SCANNING,
            Situation::Crew => &CREW,
        },
        Page::Nav => &NAVIGATION,
        Page::Pilot => &ON_FOOT,
        Page::Mining => &AT_THE_ROCK,
        Page::Blueprints | Page::Missions | Page::Shops | Page::System | Page::Performance | Page::Config => {
            return None;
        }
    })
}

const GAP: f32 = 6.0;
const HEAD: f32 = 19.0;

/// How long buttons that just appeared take no press: a finger may be on its way to what was
/// there before.
pub const SETTLES: Duration = Duration::from_millis(400);

/// Draws the buttons and takes the presses.
#[derive(Default)]
pub struct Keys {
    /// The deck last drawn, and since when.
    shown: Option<(&'static str, Instant)>,
}

impl Keys {
    /// The height the buttons take of a page `room` high.
    pub fn height(room: f32) -> f32 {
        HEAD + Deck::key_height(room) + GAP
    }

    /// Draws a deck, as [`Keys::height`] high. `open` says whether the page's wheel is. Returns
    /// what the player pressed, if anything.
    #[allow(clippy::too_many_arguments)]
    pub fn page(
        &mut self,
        ui: &mut Ui,
        deck: &'static Deck,
        room: f32,
        game: &Game<'_>,
        desk: &mut Desk,
        hand: &mut Hand,
        open: bool,
        now: Instant,
    ) -> Option<Tap> {
        let note = if let Some(note) = desk.note(now) {
            Some((note, AMBER))
        } else if game.actions_off() {
            Some(("To use these, turn on Game Telemetry Actions in the game.", MUTED))
        } else {
            None
        };
        ui.spacing_mut().item_spacing.y = 0.0;
        section_with_note(ui, deck.title, note);
        #[allow(clippy::cast_precision_loss)]
        let count = deck.keys() as f32;
        let size = vec2(
            (ui.available_width() - GAP * (count - 1.0)) / count,
            Deck::key_height(room),
        );
        let since = match self.shown {
            Some((title, since)) if title == deck.title => since,
            _ => {
                self.shown = Some((deck.title, now));
                now
            }
        };
        let settled = now.saturating_duration_since(since) >= SETTLES;
        let (strip, _) = ui.allocate_exact_size(vec2(ui.available_width(), size.y + GAP), Sense::hover());
        let mut at = pos2(strip.left(), strip.top() + GAP);
        let mut place = || {
            let rect = Rect::from_min_size(at, size);
            at.x += size.x + GAP;
            rect
        };
        let mut pressed = None;
        for control in deck.controls {
            // The deck is part of the id: a press begun on one deck can't end on another.
            let id = ui.scope_id().with((deck.title, control.name));
            let rect = place();
            let row = desk.row(game, control);
            let press = match row {
                Row::Ready(on) => Some(control.press(on)),
                _ => None,
            };
            let takes_holding = press.is_some_and(|p| game.takes_holding(&p));
            let mut look = look(control, row, game);
            look.ready = settled && press.is_some();
            look.takes_holding = takes_holding;
            look.held = hand.progress(id, now);
            let response = deck_key(ui, rect, id, &look);
            let touch = Touch::of(ui, rect, &response);
            if let Some(press) = press {
                let press = hand.press(ui.ctx(), id, press, takes_holding, touch, desk, now);
                pressed = press.map(Tap::Press).or(pressed);
            }
        }
        if let Some(label) = deck.wheel {
            pressed = wheel_key(ui, place(), label, open, settled, game).or(pressed);
        }
        pressed
    }
}

/// The key that opens and closes a page's wheel.
fn wheel_key(ui: &Ui, rect: Rect, label: &str, open: bool, settled: bool, game: &Game<'_>) -> Option<Tap> {
    // The emotes are nothing without the game's leave. The ship's wheel still shows how all is
    // set. An open wheel can always be closed.
    let emotes = label == "EMOTES";
    let usable = open || !emotes || (emotes::offered(game) && !game.stale);
    let word = if open {
        "OPEN"
    } else if usable || game.actions_off() {
        ""
    } else if game.stale {
        "OLD DATA"
    } else {
        "NOT OFFERED"
    };
    let look = DeckKey {
        label,
        word,
        colour: if open { ON } else { DIM },
        lamp: open,
        usable,
        opens: true,
        ready: settled && usable,
        takes_holding: false,
        held: 0.0,
    };
    let id = ui.scope_id().with((label, "key"));
    deck_key(ui, rect, id, &look).clicked().then_some(Tap::Wheel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::tests::{flying_frame, offered};
    use crate::demo;
    use crate::touch::{self, tests::finger};
    use eframe::egui::{Context, Event, Pos2, RawInput};
    use sc_telemetry_proto::v1::{
        VehicleComponentDeploymentState as Deployment, VehicleFlight, VehicleState,
    };
    use std::sync::mpsc::channel;

    fn at(t: f64) -> Situation {
        Situation::of(&demo::frame_at(t, 1), None)
    }

    /// The demo's frame at `t` in an operator mode, in a seat of this role.
    fn seated(t: f64, mode: ActorOperatorMode, role: ActorCrewRole) -> TelemetryStreamResponse {
        let mut frame = demo::frame_at(t, 1);
        let actor = frame
            .actor
            .as_mut()
            .and_then(|a| a.state.as_mut())
            .expect("a player");
        actor.operator_mode = Some(mode as i32);
        actor.crew_role = role as i32;
        frame
    }

    fn vehicle(frame: &mut TelemetryStreamResponse) -> &mut VehicleState {
        frame
            .vehicle
            .as_mut()
            .and_then(|v| v.state.as_mut())
            .expect("a ship")
    }

    fn flight(frame: &mut TelemetryStreamResponse) -> &mut VehicleFlight {
        vehicle(frame).flight.as_mut().expect("flight")
    }

    #[test]
    fn the_situation_follows_the_demo_flight() {
        assert_eq!(at(2.0), Situation::OnFoot, "standing by the ship");
        assert_eq!(at(12.0), Situation::Ground, "in the seat on the pad");
        assert_eq!(at(16.5), Situation::Landing, "just off the pad");
        assert_eq!(at(30.0), Situation::Flight, "flying out");
        assert_eq!(at(80.0), Situation::Combat, "in a fight");
        assert_eq!(at(110.0), Situation::Quantum, "in quantum travel");
        assert_eq!(at(150.0), Situation::Flight, "coming down");
        assert_eq!(at(168.5), Situation::Landing, "on the way to the pad");
        assert_eq!(at(172.0), Situation::Ground, "landed");
        assert_eq!(at(180.0), Situation::OnFoot, "walked off the ship");
        assert_eq!(
            Situation::of(&TelemetryStreamResponse::default(), None),
            Situation::Menu
        );
    }

    #[test]
    fn auto_opens_the_page_that_fits() {
        assert_eq!(at(2.0).page(), Page::Pilot);
        assert_eq!(at(12.0).page(), Page::Ship);
        assert_eq!(at(80.0).page(), Page::Ship);
        assert_eq!(at(110.0).page(), Page::Ship);
        assert_eq!(Situation::Crew.page(), Page::Ship);
        assert_eq!(Situation::Mining.page(), Page::Mining);
        assert_eq!(Situation::Menu.page(), Page::System);
    }

    #[test]
    fn guns_mode_is_a_fight_only_off_the_ground_with_the_gear_up() {
        use ActorCrewRole::Pilot;
        let on_the_pad = seated(12.0, ActorOperatorMode::Combat, Pilot);
        assert_eq!(Situation::of(&on_the_pad, None), Situation::Ground);
        let mut flying = seated(50.0, ActorOperatorMode::Combat, Pilot);
        assert_eq!(Situation::of(&flying, None), Situation::Combat);
        let part = flight(&mut flying).state.as_mut().expect("a state");
        part.gear = Some(Deployment::Deployed as i32);
        assert_eq!(
            Situation::of(&flying, None),
            Situation::Combat,
            "fast, gear left down"
        );
        flight(&mut flying).instruments.as_mut().expect("some").speed = 40.0;
        assert_eq!(Situation::of(&flying, None), Situation::Landing);
        // SCM alone is no fight.
        let scm = seated(66.0, ActorOperatorMode::Flight, Pilot);
        assert_eq!(Situation::of(&scm, None), Situation::Flight);
    }

    #[test]
    fn each_seat_and_mode_has_its_situation() {
        use ActorCrewRole::{Crew, Gunner, Pilot};
        use ActorOperatorMode as Mode;
        for (mode, role, is) in [
            (Mode::Mining, Pilot, Situation::Mining),
            (Mode::Mining, Gunner, Situation::Mining),
            (Mode::Salvage, Crew, Situation::Salvage),
            (Mode::Turret, Pilot, Situation::Turret),
            (Mode::Combat, Gunner, Situation::Turret),
            (Mode::Combat, Crew, Situation::Combat),
            (Mode::Inactive, Crew, Situation::Crew),
            (Mode::Scanning, Pilot, Situation::Scanning),
            (Mode::Missile, Pilot, Situation::Combat),
            (Mode::QuantumNavigation, Pilot, Situation::Quantum),
        ] {
            assert_eq!(
                Situation::of(&seated(50.0, mode, role), None),
                is,
                "{mode:?} {role:?}"
            );
        }
        let mut rover = seated(50.0, Mode::Flight, Pilot);
        vehicle(&mut rover).r#type = VehicleType::Ground as i32;
        assert_eq!(Situation::of(&rover, None), Situation::Ground);
    }

    #[test]
    fn hovering_near_the_ground_does_not_flicker() {
        let mut frame = seated(50.0, ActorOperatorMode::Flight, ActorCrewRole::Pilot);
        let mut low = |height, speed| {
            let i = flight(&mut frame).instruments.as_mut().expect("instruments");
            (i.altitude, i.radar_altitude, i.speed) = (Some(500.0), height, speed);
            frame.clone()
        };
        let (near, edge, far) = (low(80.0, 20.0), low(120.0, 50.0), low(200.0, 50.0));
        assert_eq!(Situation::of(&near, None), Situation::Landing);
        assert_eq!(Situation::of(&edge, Some(Situation::Landing)), Situation::Landing);
        assert_eq!(Situation::of(&edge, Some(Situation::Flight)), Situation::Flight);
        assert_eq!(Situation::of(&far, Some(Situation::Landing)), Situation::Flight);
        // In space there is no ground, whatever the height says.
        let mut space = near.clone();
        flight(&mut space).instruments.as_mut().expect("some").altitude = None;
        assert_eq!(Situation::of(&space, None), Situation::Flight);
    }

    #[test]
    fn a_change_waits_a_second_and_for_the_finger_to_lift() {
        let (calm, fight) = (demo::frame_at(50.0, 1), flying_frame());
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let mut watch = Watch::default();
        assert_eq!(watch.now(), None);
        assert_eq!(watch.follow(&calm, start, false), Situation::Flight);
        assert_eq!(watch.follow(&fight, after(0), false), Situation::Flight);
        assert_eq!(watch.follow(&fight, after(900), false), Situation::Flight);
        // A moment of something else starts the second again.
        assert_eq!(watch.follow(&calm, after(950), false), Situation::Flight);
        assert_eq!(watch.follow(&fight, after(1000), false), Situation::Flight);
        assert_eq!(watch.follow(&fight, after(1900), false), Situation::Flight);
        assert_eq!(watch.follow(&fight, after(3000), true), Situation::Flight);
        assert_eq!(watch.follow(&fight, after(3050), false), Situation::Combat);
        assert_eq!(watch.now(), Some(Situation::Combat));
    }

    #[test]
    fn what_is_on_several_decks_keeps_its_place() {
        for deck in DECKS {
            let place = |name| deck.controls.iter().position(|c| c.name == name);
            assert!(place("LIGHTS").is_none_or(|p| p == 5), "{}", deck.title);
            assert!(place("LANDING GEAR").is_none_or(|p| p == 4), "{}", deck.title);
            assert!(deck.keys() <= 7, "{} is too narrow for a finger", deck.title);
            for (i, control) in deck.controls.iter().enumerate() {
                assert_eq!(place(control.name), Some(i), "{} twice", control.name);
            }
        }
    }

    /// A deck on a screen of its own, with a clock of its own.
    struct Screen {
        ctx: Context,
        keys: Keys,
        desk: Desk,
        hand: Hand,
        start: Instant,
    }

    impl Screen {
        fn new() -> Self {
            let ctx = Context::default();
            touch::install(&ctx);
            Self {
                ctx,
                keys: Keys::default(),
                desk: Desk::default(),
                hand: Hand::default(),
                start: Instant::now(),
            }
        }

        /// Draws a deck `ms` after the start, and returns what would go to the game.
        fn draw(
            &mut self,
            ms: u64,
            deck: &'static Deck,
            frame: &TelemetryStreamResponse,
            events: Vec<Event>,
        ) -> Option<Press> {
            match self.tap(ms, deck, frame, events)? {
                Tap::Press(press) => Some(press),
                Tap::Wheel => None,
            }
        }

        fn tap(
            &mut self,
            ms: u64,
            deck: &'static Deck,
            frame: &TelemetryStreamResponse,
            events: Vec<Event>,
        ) -> Option<Tap> {
            let actions = offered();
            let game = Game {
                frame,
                actions: &actions,
                stale: false,
            };
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(796.0, 484.0))),
                events,
                ..RawInput::default()
            };
            let now = self.start + Duration::from_millis(ms);
            let mut pressed = None;
            let mut output = self.ctx.run_ui(input, |ui| {
                let (desk, hand) = (&mut self.desk, &mut self.hand);
                pressed = self
                    .keys
                    .page(ui, deck, 484.0, &game, desk, hand, false, now)
                    .or(pressed);
                self.hand.lift(ui.ctx());
            });
            output.textures_delta.clear();
            pressed
        }
    }

    /// The middle of a deck's button, in [`Screen`].
    fn middle(deck: &Deck, name: &str) -> Pos2 {
        let mut names = deck.controls.iter().map(|c| c.name).chain(deck.wheel);
        let i = names.position(|n| n == name).expect("on the deck");
        #[allow(clippy::cast_precision_loss)]
        let (column, keys) = (i as f32, deck.keys() as f32);
        pos2(
            (column + 0.5) * 796.0 / keys,
            HEAD + GAP + Deck::key_height(484.0) / 2.0,
        )
    }

    #[test]
    fn telemetry_alone_never_sends_anything() {
        let mut screen = Screen::new();
        for (i, deck) in DECKS.into_iter().enumerate() {
            for second in 0..185_u64 {
                #[allow(clippy::cast_precision_loss)]
                let frame = demo::frame_at(second as f64, 1);
                let ms = (i as u64 * 200 + second) * 1000;
                assert_eq!(screen.draw(ms, deck, &frame, Vec::new()), None);
            }
        }
    }

    #[test]
    fn a_tap_sends_one_action() {
        let (mut screen, frame) = (Screen::new(), flying_frame());
        let gear = middle(&FLIGHT, "LANDING GEAR");
        screen.draw(0, &FLIGHT, &frame, Vec::new());
        screen.draw(950, &FLIGHT, &frame, Vec::new());
        assert_eq!(screen.draw(1000, &FLIGHT, &frame, finger(gear, true)), None);
        // However long the finger rests on it.
        assert_eq!(screen.draw(3000, &FLIGHT, &frame, Vec::new()), None);
        let press = screen
            .draw(3050, &FLIGHT, &frame, finger(gear, false))
            .expect("a press");
        assert_eq!(press.action(), "v_deploy_landing_system");
        let (_tell, told) = channel();
        screen.desk.sent(press, told, screen.start);
        // Until the game answers, it takes no other.
        assert_eq!(screen.draw(3100, &FLIGHT, &frame, finger(gear, true)), None);
        assert_eq!(screen.draw(3150, &FLIGHT, &frame, finger(gear, false)), None);
    }

    #[test]
    fn the_key_for_the_wheel_sends_nothing() {
        let (mut screen, frame) = (Screen::new(), demo::frame_at(3.0, 1));
        let key = middle(&ON_FOOT, "EMOTES");
        screen.draw(0, &ON_FOOT, &frame, Vec::new());
        screen.draw(950, &ON_FOOT, &frame, Vec::new());
        assert_eq!(screen.tap(1000, &ON_FOOT, &frame, finger(key, true)), None);
        assert_eq!(
            screen.tap(1100, &ON_FOOT, &frame, finger(key, false)),
            Some(Tap::Wheel)
        );
        let light = middle(&ON_FOOT, "FLASHLIGHT");
        screen.draw(2000, &ON_FOOT, &frame, finger(light, true));
        let press = screen.draw(2100, &ON_FOOT, &frame, finger(light, false));
        assert_eq!(press.expect("a press").action(), "toggle_flashlight");
    }

    #[test]
    fn a_press_meant_for_the_last_deck_does_nothing_on_the_new_one() {
        let (mut screen, frame) = (Screen::new(), flying_frame());
        let lights = middle(&FLIGHT, "LIGHTS");
        screen.draw(0, &FLIGHT, &frame, Vec::new());
        // The deck changes, and the finger lands a moment later. Even lifting late does nothing.
        screen.draw(1000, &COMBAT, &frame, Vec::new());
        assert_eq!(screen.draw(1100, &COMBAT, &frame, finger(lights, true)), None);
        assert_eq!(screen.draw(2000, &COMBAT, &frame, finger(lights, false)), None);
        // The next press counts.
        screen.draw(2050, &COMBAT, &frame, finger(lights, true));
        assert!(
            screen
                .draw(2100, &COMBAT, &frame, finger(lights, false))
                .is_some()
        );
        // A press begun on one deck doesn't end on another.
        screen.draw(4000, &COMBAT, &frame, finger(lights, true));
        assert_eq!(screen.draw(4100, &FLIGHT, &frame, finger(lights, false)), None);
    }

    #[test]
    fn a_hold_sends_once_and_a_tap_or_a_slip_does_not() {
        let (mut screen, frame) = (Screen::new(), flying_frame());
        let at = middle(&MINING, "JETTISON");
        let mut draw = |ms, events| screen.draw(ms, &MINING, &frame, events);
        draw(0, Vec::new());
        draw(950, Vec::new());
        draw(1000, finger(at, true));
        draw(1050, Vec::new());
        assert_eq!(draw(1500, finger(at, false)), None, "a tap");
        draw(1550, Vec::new());
        draw(2000, finger(at, true));
        draw(2050, Vec::new());
        draw(2500, vec![Event::PointerMoved(at + vec2(0.0, -100.0))]);
        assert_eq!(draw(3500, vec![Event::PointerMoved(at)]), None, "a slip");
        draw(3600, finger(at, false));
        draw(3650, Vec::new());
        // A finger that rolls a little on the button still holds it.
        draw(4000, finger(at, true));
        draw(4050, vec![Event::PointerMoved(at + vec2(15.0, 5.0))]);
        assert_eq!(draw(4900, Vec::new()), None);
        let press = draw(5100, Vec::new()).expect("held for a second");
        assert_eq!(press.action(), "v_jettison_volatile_cargo");
        assert_eq!(draw(6200, Vec::new()), None, "still held");
        assert_eq!(draw(7400, finger(at, false)), None, "let go");
        assert_eq!(draw(7500, Vec::new()), None);
    }

    #[test]
    fn letting_go_of_a_held_door_button_does_not_shut_the_doors() {
        let (mut screen, mut frame) = (Screen::new(), flying_frame());
        let at = middle(&GROUND, "DOORS");
        screen.draw(0, &GROUND, &frame, Vec::new());
        screen.draw(950, &GROUND, &frame, Vec::new());
        screen.draw(1000, &GROUND, &frame, finger(at, true));
        let press = screen.draw(2100, &GROUND, &frame, Vec::new()).expect("held");
        assert_eq!(press.action(), "v_open_all_doors");
        demo::press(&mut frame, press.action());
        assert_eq!(screen.draw(2500, &GROUND, &frame, Vec::new()), None);
        assert_eq!(screen.draw(2600, &GROUND, &frame, finger(at, false)), None);
    }
}
