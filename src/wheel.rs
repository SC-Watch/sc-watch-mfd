//! A wheel of controls for fingers: groups in the inner ring, and the controls of the chosen one
//! in the outer ring, with how each stands. The SHIP page has one with every control of the ship
//! ([`crate::controls`]), the PLT page one with the emotes ([`crate::emotes`]).

use std::f32::consts::TAU;
use std::time::Instant;

use eframe::egui::{Color32, CursorIcon, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, vec2};

use crate::buttons::{Hand, Touch, look};
use crate::control::{Control, Desk, Game, Press};
use crate::deck::SETTLES;
use crate::theme::{self, AMBER, BRIGHT, CYAN, DIM, GREY, LINE, MUTED, OFF, ROW, STRIP, TEAL, sans};
use crate::widgets::{Row, shrunk, spaced};

/// Some controls that belong together.
pub struct Group {
    pub name: &'static str,
    pub controls: &'static [Control],
}

/// The rings, as parts of the wheel's radius.
const CLOSE: f32 = 0.24;
const INNER: (f32, f32) = (0.27, 0.58);
const OUTER: (f32, f32) = (0.61, 1.0);

/// Something on the wheel to touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Close,
    Group(&'static str),
    Control(&'static str, &'static str),
}

#[derive(Default)]
pub struct Wheel {
    pub open: bool,
    /// The chosen group's name.
    group: &'static str,
    /// The group that fitted when it was last opened.
    fitted: Option<&'static str>,
    /// Where the finger came down: a press counts only where it began.
    down: Option<Spot>,
    /// How many groups there are, and since when: another one moves all the others.
    laid: Option<(usize, Instant)>,
}

/// Which of `count` equal pieces of a ring an angle is in. The first is centred at the top.
fn piece(angle: f32, count: usize) -> usize {
    #[allow(clippy::cast_precision_loss)]
    let turn = (angle / TAU * count as f32 + 0.5).rem_euclid(count as f32);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let piece = turn as usize;
    piece.min(count - 1)
}

/// A place at `angle` from the top, clockwise.
fn at(centre: Pos2, angle: f32, radius: f32) -> Pos2 {
    centre + vec2(angle.sin(), -angle.cos()) * radius
}

impl Wheel {
    /// Opens it at the group that fits what the player is doing, or at the one they last chose if
    /// the same one fitted then.
    pub fn open(&mut self, fits: &'static str) {
        if self.fitted != Some(fits) {
            self.group = fits;
            self.fitted = Some(fits);
        }
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.down = None;
        self.laid = None;
    }

    fn chosen(&self, groups: &[&'static Group]) -> &'static Group {
        groups
            .iter()
            .find(|g| g.name == self.group)
            .or(groups.first())
            .expect("a wheel has groups")
    }

    fn spot(&self, groups: &[&'static Group], centre: Pos2, radius: f32, touch: Pos2) -> Option<Spot> {
        let from = touch - centre;
        let distance = from.length() / radius;
        let angle = from.x.atan2(-from.y);
        // The gaps between the rings belong to the nearer one, so no touch on the wheel is lost.
        if distance <= f32::midpoint(CLOSE, INNER.0) {
            Some(Spot::Close)
        } else if distance <= f32::midpoint(INNER.1, OUTER.0) {
            Some(Spot::Group(groups[piece(angle, groups.len())].name))
        } else if distance <= OUTER.1 {
            let group = self.chosen(groups);
            let control = &group.controls[piece(angle, group.controls.len())];
            Some(Spot::Control(group.name, control.name))
        } else {
            None
        }
    }

    /// Draws the wheel as large as fits, and returns what the player pressed on it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        ui: &Ui,
        rect: Rect,
        groups: &[&'static Group],
        game: &Game<'_>,
        desk: &mut Desk,
        hand: &mut Hand,
        now: Instant,
    ) -> Option<Press> {
        let centre = rect.center();
        let radius = rect.width().min(rect.height()) / 2.0 - 1.0;
        let id = ui.scope_id().with("wheel");
        let area = Rect::from_center_size(centre, Vec2::splat(radius * 2.0));
        let response = ui.interact(area, id, Sense::click());
        let moved = match self.laid {
            Some((count, since)) if count == groups.len() => since,
            // Nothing was there before it opened.
            None => now.checked_sub(SETTLES).unwrap_or(now),
            _ => now,
        };
        self.laid = Some((groups.len(), moved));
        let touch = ui.ctx().input(|i| i.pointer.interact_pos());
        let spot = touch.and_then(|t| self.spot(groups, centre, radius, t));
        // A quick tap can come down and lift between two frames: then it is a click already.
        if response.is_pointer_button_down_on() || response.clicked() {
            if ui.ctx().input(|i| i.pointer.any_pressed()) {
                let settled = now.saturating_duration_since(moved) >= SETTLES;
                self.down = spot.filter(|_| settled);
            }
        } else {
            self.down = None;
        }
        let hovered = spot.filter(|_| response.hovered() || response.is_pointer_button_down_on());
        let painter = ui.painter_at(rect);
        let edge = |spot| {
            if self.down == Some(spot) && hovered == Some(spot) {
                (TEAL, BRIGHT)
            } else if hovered == Some(spot) {
                (STRIP, CYAN)
            } else {
                (ROW, OFF)
            }
        };
        let chosen = self.chosen(groups);
        for (i, group) in groups.iter().enumerate() {
            let piece = Piece::new(centre, radius, INNER, i, groups.len());
            let here = group.name == chosen.name;
            let (fill, line) = if here {
                (TEAL, CYAN)
            } else {
                edge(Spot::Group(group.name))
            };
            piece.draw(&painter, fill, line);
            let size = if groups.len() > 6 { 11.0 } else { theme::BODY };
            piece.label(&painter, group.name, size, if here { BRIGHT } else { CYAN }, None);
        }
        // What the finger is on, if that is a control: its press may be a held one.
        let on = self.down.filter(|down| spot == Some(*down));
        let mut pressed = None;
        for (i, control) in chosen.controls.iter().enumerate() {
            let spot = Spot::Control(chosen.name, control.name);
            let piece = Piece::new(centre, radius, OUTER, i, chosen.controls.len());
            let row = desk.row(game, control);
            let press = match row {
                Row::Ready(on) => Some(control.press(on)),
                _ => None,
            };
            let takes_holding = press.is_some_and(|p| game.takes_holding(&p));
            let id = id.with((chosen.name, control.name));
            let look = look(control, row, game);
            let (fill, line, text) = match row {
                Row::Waiting(_) => (TEAL, BRIGHT, BRIGHT),
                Row::Ready(_) if takes_holding => (ROW, edge(spot).1, BRIGHT),
                Row::Ready(_) => {
                    let (fill, line) = edge(spot);
                    (fill, line, BRIGHT)
                }
                Row::Locked(..) => (ROW, LINE, DIM),
            };
            piece.draw(&painter, fill, line);
            let held = hand.progress(id, now);
            if held > 0.0 {
                let ring = (OUTER.0, OUTER.0 + (OUTER.1 - OUTER.0) * held);
                Piece { ring, ..piece }.draw(&painter, TEAL, line);
            }
            let colour = if look.colour == GREY { MUTED } else { look.colour };
            let word = match (look.word, takes_holding) {
                ("", false) => None,
                ("", true) => Some(("HOLD".to_owned(), AMBER)),
                (word, false) => Some((word.to_owned(), colour)),
                (word, true) => Some((format!("{word} · HOLD"), AMBER)),
            };
            let word = word.as_ref().map(|(word, colour)| (word.as_str(), *colour));
            piece.label(&painter, control.name, theme::BODY, text, word);
            let touch = Touch {
                clicked: response.clicked() && on == Some(spot),
                began: response.is_pointer_button_down_on() && on == Some(spot),
                on_it: ui.ctx().input(|i| i.pointer.primary_down()) && on == Some(spot),
            };
            if let Some(press) = press {
                pressed = hand
                    .press(ui.ctx(), id, press, takes_holding, touch, desk, now)
                    .or(pressed);
            }
        }
        let (fill, line) = edge(Spot::Close);
        painter.circle(centre, radius * CLOSE, fill, Stroke::new(1.2, line));
        let word = spaced(&painter, "CLOSE", sans(theme::SMALL), CYAN, 0.6);
        painter.galley(centre - word.size() / 2.0, word, CYAN);

        if response.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.down = None;
            match on {
                Some(Spot::Close) => self.close(),
                Some(Spot::Group(name)) => self.group = name,
                Some(Spot::Control(..)) | None => {}
            }
        }
        pressed
    }
}

/// A piece of a ring.
#[derive(Clone, Copy)]
struct Piece {
    centre: Pos2,
    radius: f32,
    ring: (f32, f32),
    /// The angles it goes from and to.
    span: (f32, f32),
}

impl Piece {
    fn new(centre: Pos2, radius: f32, ring: (f32, f32), piece: usize, count: usize) -> Self {
        #[allow(clippy::cast_precision_loss)]
        let (piece, count) = (piece as f32, count as f32);
        Self {
            centre,
            radius,
            ring,
            span: ((piece - 0.5) / count * TAU, (piece + 0.5) / count * TAU),
        }
    }

    fn middle(&self) -> Pos2 {
        at(
            self.centre,
            f32::midpoint(self.span.0, self.span.1),
            f32::midpoint(self.ring.0, self.ring.1) * self.radius,
        )
    }

    fn draw(&self, painter: &Painter, fill: Color32, line: Color32) {
        const STEPS: u16 = 24;
        let (inside, outside) = (self.ring.0 * self.radius, self.ring.1 * self.radius);
        // The gap is as wide at both ends.
        let gap = 2.0;
        let arc = |r: f32| {
            let (from, to) = (self.span.0 + gap / r, self.span.1 - gap / r);
            (0..=STEPS).map(move |i| {
                at(
                    self.centre,
                    from + (to - from) * f32::from(i) / f32::from(STEPS),
                    r,
                )
            })
        };
        let mut mesh = Mesh::default();
        for (i, (a, b)) in arc(inside).zip(arc(outside)).enumerate() {
            mesh.colored_vertex(a, fill);
            mesh.colored_vertex(b, fill);
            if i > 0 {
                #[allow(clippy::cast_possible_truncation)]
                let n = i as u32 * 2;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        painter.add(mesh);
        let edge: Vec<Pos2> = arc(inside)
            .chain(arc(outside).collect::<Vec<_>>().into_iter().rev())
            .collect();
        painter.add(Shape::closed_line(edge, Stroke::new(1.2, line)));
    }

    /// How far a line of text can reach to either side of the middle before it leaves the piece.
    /// The line goes from `top` to `foot`, measured from the middle.
    fn reach(&self, top: f32, foot: f32) -> f32 {
        let middle = f32::midpoint(self.span.0, self.span.1);
        let inside = |x: f32| {
            [top, foot].into_iter().all(|y| {
                let from = self.middle() + vec2(x, y) - self.centre;
                let distance = from.length() / self.radius;
                let angle = from.x.atan2(-from.y) - middle;
                let turned = (angle + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
                (self.ring.0..=self.ring.1).contains(&distance)
                    && turned.abs() <= (self.span.1 - self.span.0) / 2.0
            })
        };
        let mut reach = 8.0;
        while reach < self.radius && inside(reach) && inside(-reach) {
            reach += 1.0;
        }
        reach
    }

    /// A name in the middle of the piece, on two lines if it needs them, and a word under it.
    fn label(
        &self,
        painter: &Painter,
        name: &str,
        size: f32,
        colour: Color32,
        word: Option<(&str, Color32)>,
    ) {
        let margin = (self.radius * 0.03).min(6.0);
        let line = size * 1.18;
        let under = if word.is_some() { 14.0 } else { 0.0 };
        // The middles of the rows, from the middle of the piece.
        let rows = |count: f32| {
            let top = -(line * count + under) / 2.0;
            move |i: f32| top + line * (i + 0.5)
        };
        let room = |y: f32, height: f32| 2.0 * (self.reach(y - height / 2.0, y + height / 2.0) - margin);
        let width = painter
            .layout_no_wrap(name.to_owned(), sans(size), colour)
            .size()
            .x;
        let fits = width * 0.86 <= room(rows(1.0)(0.0), size);
        let split = if fits { None } else { halves(name) };
        let names = split.map_or_else(|| vec![name], |(a, b)| vec![a, b]);
        #[allow(clippy::cast_precision_loss)]
        let count = names.len() as f32;
        let place = rows(count);
        let mut row = 0.0;
        for text in names {
            let y = place(row);
            row += 1.0;
            let text = shrunk(painter, text, sans(size), colour, room(y, size));
            painter.galley(self.middle() + vec2(0.0, y) - text.size() / 2.0, text, colour);
        }
        if let Some((word, colour)) = word {
            let y = place(count) - line / 2.0 + under / 2.0;
            let word = shrunk(
                painter,
                word,
                sans(theme::SMALL - 1.0),
                colour,
                room(y, theme::SMALL - 2.0),
            );
            painter.galley(self.middle() + vec2(0.0, y) - word.size() / 2.0, word, colour);
        }
    }
}

/// Splits a name at the space nearest to its middle.
fn halves(name: &str) -> Option<(&str, &str)> {
    name.match_indices(' ')
        .map(|(i, _)| (&name[..i], &name[i + 1..]))
        .min_by_key(|(a, b)| a.len().abs_diff(b.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::tests::{flying_frame, offered as actions};
    use crate::controls::{self, GROUPS};
    use crate::deck::Situation;
    use crate::emotes;
    use crate::touch::{self, tests::finger};
    use crate::{demo, theme};
    use eframe::egui::{Context, Event, RawInput};
    use sc_telemetry_proto::v1::TelemetryStreamResponse;
    use std::time::Duration;

    #[test]
    fn a_ring_is_cut_in_pieces_from_the_top() {
        assert_eq!(piece(0.0, 6), 0);
        assert_eq!(piece(-0.1, 6), 0);
        assert_eq!(piece(TAU / 6.0, 6), 1);
        assert_eq!(piece(-TAU / 6.0, 6), 5);
        assert_eq!(piece(TAU / 2.0, 6), 3);
    }

    #[test]
    fn a_long_name_goes_on_two_lines() {
        assert_eq!(halves("GRAVITY COMP"), Some(("GRAVITY", "COMP")));
        assert_eq!(halves("RESET PEAK G"), Some(("RESET", "PEAK G")));
        assert_eq!(halves("SCM"), None);
    }

    const RECT: Rect = Rect {
        min: Pos2::ZERO,
        max: Pos2 { x: 400.0, y: 400.0 },
    };

    /// A wheel on a screen and with a clock of its own.
    struct Screen {
        ctx: Context,
        wheel: Wheel,
        hand: Hand,
        desk: Desk,
        groups: Vec<&'static Group>,
        frame: TelemetryStreamResponse,
        offers: bool,
        start: Instant,
        ms: u64,
    }

    impl Screen {
        fn new(groups: Vec<&'static Group>, frame: TelemetryStreamResponse) -> Self {
            let ctx = Context::default();
            theme::install(&ctx);
            touch::install(&ctx);
            let mut screen = Self {
                ctx,
                wheel: Wheel::default(),
                hand: Hand::default(),
                desk: Desk::default(),
                groups,
                frame,
                offers: true,
                start: Instant::now(),
                ms: 0,
            };
            screen.wheel.open(screen.groups[0].name);
            // The first frame only tells egui where the wheel is.
            screen.after(0, Vec::new());
            screen
        }

        /// Draws the wheel `ms` later, and returns what would go to the game.
        fn after(&mut self, ms: u64, events: Vec<Event>) -> Option<&'static str> {
            self.ms += ms;
            let now = self.start + Duration::from_millis(self.ms);
            let actions = if self.offers { actions() } else { Vec::new() };
            let game = Game {
                frame: &self.frame,
                actions: &actions,
                stale: false,
            };
            let input = RawInput {
                screen_rect: Some(RECT),
                events,
                ..RawInput::default()
            };
            let mut pressed = None;
            let mut output = self.ctx.run_ui(input, |ui| {
                pressed = self
                    .wheel
                    .draw(ui, RECT, &self.groups, &game, &mut self.desk, &mut self.hand, now)
                    .or(pressed);
                self.hand.lift(ui.ctx());
            });
            output.textures_delta.clear();
            pressed.map(|p| p.action())
        }

        fn tap(&mut self, place: Pos2) -> Option<&'static str> {
            let down = self.after(50, finger(place, true));
            let rest = self.after(50, Vec::new());
            let up = self.after(50, finger(place, false));
            let gone = self.after(50, Vec::new());
            assert_eq!((down, rest, gone), (None, None, None));
            up
        }
    }

    fn on(ring: (f32, f32), piece: usize, count: usize) -> Pos2 {
        Piece::new(RECT.center(), 199.0, ring, piece, count).middle()
    }

    fn emotes() -> Screen {
        Screen::new(emotes::GROUPS.iter().collect(), demo::frame_at(3.0, 1))
    }

    fn ship() -> Screen {
        Screen::new(GROUPS.iter().collect(), flying_frame())
    }

    #[test]
    fn a_tap_picks_a_group_then_sends_one_action() {
        let mut screen = emotes();
        assert_eq!(screen.tap(on(OUTER, 0, 6)), Some("emote_wave"));
        assert_eq!(screen.tap(on(INNER, 2, 6)), None);
        assert_eq!(screen.tap(on(OUTER, 3, 7)), Some("emote_dance"));
        screen.offers = false;
        assert_eq!(screen.tap(on(OUTER, 3, 7)), None, "not offered");
        assert!(screen.wheel.open, "stays for the next one");
        assert_eq!(screen.tap(RECT.center()), None);
        assert!(!screen.wheel.open);
    }

    #[test]
    fn a_tap_between_two_frames_counts() {
        let mut screen = emotes();
        let quick = |place| [finger(place, true), finger(place, false)].concat();
        let count = emotes::GROUPS.len();
        assert_eq!(screen.after(50, quick(on(INNER, 1, count))), None);
        assert_eq!(screen.wheel.group, emotes::GROUPS[1].name);
        let controls = emotes::GROUPS[1].controls;
        let sent = screen.after(50, quick(on(OUTER, 0, controls.len())));
        assert_eq!(sent, Some(controls[0].on));
        assert_eq!(screen.after(50, Vec::new()), None, "once");
    }

    #[test]
    fn a_finger_that_slides_to_another_piece_sends_nothing() {
        let mut screen = emotes();
        let (a, b) = (on(OUTER, 0, 6), on(OUTER, 2, 6));
        assert_eq!(screen.after(50, finger(a, true)), None);
        assert_eq!(screen.after(50, vec![Event::PointerMoved(b)]), None);
        assert_eq!(screen.after(50, finger(b, false)), None);
        assert_eq!(screen.after(50, Vec::new()), None);
        // Nor does one that only lifts on the wheel.
        assert_eq!(screen.after(50, finger(a, false)), None);
    }

    #[test]
    fn a_switch_is_sent_the_other_way() {
        let mut screen = ship();
        // Coupled is on in the demo.
        assert_eq!(screen.tap(on(OUTER, 2, 8)), Some("v_ifcs_vector_decoupling_on"));
        assert_eq!(screen.tap(on(OUTER, 6, 8)), Some("v_ifcs_speed_limiter_up"));
    }

    #[test]
    fn what_would_do_harm_takes_holding_here_too() {
        let mut screen = ship();
        assert_eq!(screen.tap(on(INNER, 2, 8)), None, "the group POWER");
        let engines = on(OUTER, 1, 4);
        assert_eq!(screen.tap(engines), None, "a tap");
        assert!(
            screen
                .desk
                .note(screen.start)
                .is_some_and(|n| n.contains("ENGINES"))
        );
        screen.after(100, finger(engines, true));
        screen.after(50, Vec::new());
        assert_eq!(screen.after(800, Vec::new()), None);
        assert_eq!(screen.after(300, Vec::new()), Some("v_power_set_thrusters_off"));
        assert_eq!(screen.after(2000, Vec::new()), None, "still held");
        assert_eq!(screen.after(50, finger(engines, false)), None, "let go");
        // One that slips off to its neighbour starts again.
        screen.after(100, finger(engines, true));
        screen.after(50, Vec::new());
        screen.after(700, vec![Event::PointerMoved(on(OUTER, 2, 4))]);
        assert_eq!(screen.after(700, Vec::new()), None);
    }

    #[test]
    fn groups_that_move_take_no_press_at_first() {
        let mut screen = ship();
        screen.groups = controls::groups(Situation::Mining);
        let group = on(INNER, 4, 9);
        screen.tap(group);
        assert_eq!(screen.wheel.group, "FLIGHT", "the finger was on its way");
        screen.after(400, Vec::new());
        screen.tap(group);
        assert_eq!(screen.wheel.group, "LANDING");
        // The group on show is gone with the mode it was for.
        screen.wheel.group = "MINING";
        screen.groups = GROUPS.iter().collect();
        assert_eq!(screen.after(50, Vec::new()), None);
    }

    #[test]
    fn it_opens_at_what_fits_and_remembers_the_players_choice() {
        let mut wheel = Wheel::default();
        wheel.open("LANDING");
        assert_eq!(wheel.group, "LANDING");
        wheel.group = "POWER";
        wheel.close();
        wheel.open("LANDING");
        assert_eq!(wheel.group, "POWER", "their choice, at the same work");
        wheel.close();
        wheel.open("WEAPONS");
        assert_eq!(wheel.group, "WEAPONS");
    }

    /// Every group's labels at every size, without a panic.
    #[test]
    fn all_of_the_wheel_draws() {
        let mut screen = ship();
        for situation in [Situation::Mining, Situation::Salvage] {
            screen.groups = controls::groups(situation);
            for group in screen.groups.clone() {
                screen.wheel.group = group.name;
                assert_eq!(screen.after(50, Vec::new()), None);
            }
        }
    }
}
