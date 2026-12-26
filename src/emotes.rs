//! The emote wheel on the PLT page: groups in the inner ring, the emotes of the chosen one in the
//! outer ring, all sized for a finger.

use std::f32::consts::TAU;

use eframe::egui::{Color32, CursorIcon, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, vec2};

use crate::control::{Control, Desk, Game, Press};
use crate::theme::{self, BRIGHT, CYAN, DIM, LINE, OFF, ROW, STRIP, TEAL, sans};
use crate::widgets::{Row, fitted, spaced};

pub struct Group {
    name: &'static str,
    pub emotes: &'static [Control],
}

/// Every emote the game offers apps.
pub const GROUPS: [Group; 6] = [
    Group {
        name: "GREET",
        emotes: &[
            Control::key("WAVE", "emote_wave"),
            Control::key("GREET", "emote_greet"),
            Control::key("SALUTE", "emote_salute"),
            Control::key("BOW", "emote_bow"),
            Control::key("ATTENTION", "emote_attention"),
            Control::key("AT EASE", "emote_atease"),
        ],
    },
    Group {
        name: "TALK",
        emotes: &[
            Control::key("AGREE", "emote_agree"),
            Control::key("DISAGREE", "emote_disagree"),
            Control::key("POINT", "emote_point"),
            Control::key("COME", "emote_come"),
            Control::key("WAIT", "emote_wait"),
            Control::key("LAUNCH", "emote_launch"),
            Control::key("WHISTLE", "emote_whistle"),
        ],
    },
    Group {
        name: "HAPPY",
        emotes: &[
            Control::key("CHEER", "emote_cheer"),
            Control::key("CLAP", "emote_clap"),
            Control::key("LAUGH", "emote_laugh"),
            Control::key("DANCE", "emote_dance"),
            Control::key("FLEX", "emote_flex"),
            Control::key("FLIRT", "emote_flirt"),
            Control::key("GLOAT", "emote_gloat"),
        ],
    },
    Group {
        name: "REST",
        emotes: &[
            Control::key("SIT", "emote_sit"),
            Control::key("SLEEP", "emote_sleep"),
            Control::key("BORED", "emote_bored"),
        ],
    },
    Group {
        name: "UPSET",
        emotes: &[
            Control::key("ANGRY", "emote_angry"),
            Control::key("CRY", "emote_cry"),
            Control::key("GASP", "emote_gasp"),
            Control::key("FAILURE", "emote_failure"),
            Control::key("BLAH", "emote_blah"),
        ],
    },
    Group {
        name: "TAUNT",
        emotes: &[
            Control::key("TAUNT", "emote_taunt"),
            Control::key("THREATEN", "emote_threaten"),
            Control::key("RUDE", "emote_rude"),
            Control::key("CHICKEN", "emote_chicken"),
            Control::key("BURP", "emote_burp"),
            Control::key("SMELL", "emote_smell"),
        ],
    },
];

/// Whether the game lets apps trigger any emote.
pub fn offered(game: &Game<'_>) -> bool {
    GROUPS
        .iter()
        .flat_map(|g| g.emotes)
        .any(|e| game.actions.iter().any(|a| a.action_name == e.on))
}

/// Where the rings begin and end, as parts of the wheel's radius.
const CLOSE: f32 = 0.24;
const INNER: (f32, f32) = (0.27, 0.58);
const OUTER: (f32, f32) = (0.61, 1.0);

/// Something on the wheel to touch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Close,
    Group(usize),
    Emote(usize, usize),
}

#[derive(Default)]
pub struct Wheel {
    pub open: bool,
    group: usize,
    /// Where the finger came down: a press counts only where it began.
    down: Option<Spot>,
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
    pub fn close(&mut self) {
        self.open = false;
        self.down = None;
    }

    fn spot(&self, centre: Pos2, radius: f32, touch: Pos2) -> Option<Spot> {
        let from = touch - centre;
        let distance = from.length() / radius;
        let angle = from.x.atan2(-from.y);
        // The gaps between the rings belong to the nearer one, so no touch on the wheel is lost.
        if distance <= f32::midpoint(CLOSE, INNER.0) {
            Some(Spot::Close)
        } else if distance <= f32::midpoint(INNER.1, OUTER.0) {
            Some(Spot::Group(piece(angle, GROUPS.len())))
        } else if distance <= OUTER.1 {
            let count = GROUPS[self.group].emotes.len();
            Some(Spot::Emote(self.group, piece(angle, count)))
        } else {
            None
        }
    }

    /// Draws the wheel as large as fits, and returns the emote pressed.
    pub fn draw(&mut self, ui: &Ui, rect: Rect, game: &Game<'_>, desk: &Desk) -> Option<Press> {
        let centre = rect.center();
        let radius = rect.width().min(rect.height()) / 2.0 - 1.0;
        let id = ui.scope_id().with("emote wheel");
        let area = Rect::from_center_size(centre, Vec2::splat(radius * 2.0));
        let response = ui.interact(area, id, Sense::click());
        let touch = ui.ctx().input(|i| i.pointer.interact_pos());
        let spot = touch.and_then(|t| self.spot(centre, radius, t));
        if response.is_pointer_button_down_on() {
            if ui.ctx().input(|i| i.pointer.any_pressed()) {
                self.down = spot;
            }
        } else if !response.clicked() {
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
        for (i, group) in GROUPS.iter().enumerate() {
            let (fill, line) = if i == self.group {
                (TEAL, CYAN)
            } else {
                edge(Spot::Group(i))
            };
            wedge(&painter, centre, radius, INNER, i, GROUPS.len(), fill, line);
            let colour = if i == self.group { BRIGHT } else { CYAN };
            label(
                &painter,
                centre,
                radius,
                INNER,
                i,
                GROUPS.len(),
                group.name,
                colour,
            );
        }
        let emotes = GROUPS[self.group].emotes;
        for (i, emote) in emotes.iter().enumerate() {
            let (fill, line, text) = match desk.row(game, emote) {
                Row::Waiting(_) => (TEAL, BRIGHT, BRIGHT),
                Row::Ready(_) => {
                    let (fill, line) = edge(Spot::Emote(self.group, i));
                    (fill, line, BRIGHT)
                }
                Row::Locked(..) => (ROW, LINE, DIM),
            };
            wedge(&painter, centre, radius, OUTER, i, emotes.len(), fill, line);
            label(&painter, centre, radius, OUTER, i, emotes.len(), emote.name, text);
        }
        let (fill, line) = edge(Spot::Close);
        painter.circle(centre, radius * CLOSE, fill, Stroke::new(1.2, line));
        let word = spaced(&painter, "CLOSE", sans(theme::SMALL), CYAN, 0.6);
        painter.galley(centre - word.size() / 2.0, word, CYAN);

        let pressed = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
            .then_some(spot.filter(|s| self.down == Some(*s)))
            .flatten();
        if pressed.is_some() {
            self.down = None;
        }
        match pressed? {
            Spot::Close => self.close(),
            Spot::Group(i) => self.group = i,
            Spot::Emote(group, i) => {
                let emote = &GROUPS[group].emotes[i];
                if let Row::Ready(on) = desk.row(game, emote) {
                    return Some(emote.press(on));
                }
            }
        }
        None
    }
}

/// The angles of a piece of a ring, less half of the gap to its neighbours.
fn span(piece: usize, count: usize) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)]
    let (piece, count) = (piece as f32, count as f32);
    ((piece - 0.5) / count * TAU, (piece + 0.5) / count * TAU)
}

#[allow(clippy::too_many_arguments)]
fn wedge(
    painter: &Painter,
    centre: Pos2,
    radius: f32,
    ring: (f32, f32),
    piece: usize,
    count: usize,
    fill: Color32,
    line: Color32,
) {
    const STEPS: u16 = 24;
    let (from, to) = span(piece, count);
    let (inside, outside) = (ring.0 * radius, ring.1 * radius);
    // The gap is as wide at both ends.
    let gap = 2.0;
    let arc = |r: f32| {
        let (from, to) = (from + gap / r, to - gap / r);
        (0..=STEPS).map(move |i| at(centre, from + (to - from) * f32::from(i) / f32::from(STEPS), r))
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

#[allow(clippy::too_many_arguments)]
fn label(
    painter: &Painter,
    centre: Pos2,
    radius: f32,
    ring: (f32, f32),
    piece: usize,
    count: usize,
    text: &str,
    colour: Color32,
) {
    let (from, to) = span(piece, count);
    let middle = f32::midpoint(ring.0, ring.1) * radius;
    let place = at(centre, f32::midpoint(from, to), middle);
    // How far a line of text can reach to either side before it leaves its piece.
    let inside = |x: f32| {
        [-7.0, 7.0].into_iter().all(|y| {
            let from_centre = place + vec2(x, y) - centre;
            let distance = from_centre.length() / radius;
            let angle = from_centre.x.atan2(-from_centre.y) - f32::midpoint(from, to);
            let turned = (angle + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
            (ring.0..=ring.1).contains(&distance) && turned.abs() <= (to - from) / 2.0
        })
    };
    let mut reach = 8.0;
    while reach < radius && inside(reach) && inside(-reach) {
        reach += 1.0;
    }
    let galley = fitted(painter, text, sans(theme::BODY), colour, 2.0 * reach - 12.0);
    painter.galley(place - galley.size() / 2.0, galley, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::tests::offered as actions;
    use crate::demo;
    use crate::touch::{self, tests::finger};
    use eframe::egui::{Context, Event, RawInput};

    #[test]
    fn every_emote_of_the_live_game_is_on_the_wheel_once() {
        let live = include_str!("../docs/actions/live-2026-12-19.md");
        let mut all: Vec<&str> = live
            .split('`')
            .filter(|word| word.starts_with("emote_"))
            .collect();
        let mut wheel: Vec<&str> = GROUPS.iter().flat_map(|g| g.emotes).map(|e| e.on).collect();
        all.sort_unstable();
        wheel.sort_unstable();
        assert_eq!(all.len(), 34);
        assert_eq!(wheel, all);
    }

    #[test]
    fn a_ring_is_cut_in_pieces_from_the_top() {
        assert_eq!(piece(0.0, 6), 0);
        assert_eq!(piece(-0.1, 6), 0);
        assert_eq!(piece(TAU / 6.0, 6), 1);
        assert_eq!(piece(-TAU / 6.0, 6), 5);
        assert_eq!(piece(TAU / 2.0, 6), 3);
    }

    const RECT: Rect = Rect {
        min: Pos2::ZERO,
        max: Pos2 { x: 400.0, y: 400.0 },
    };

    /// Plays touches on the wheel, a list of events for each frame, and returns the presses.
    fn play(wheel: &mut Wheel, offers: bool, frames: Vec<Vec<Event>>) -> Vec<&'static str> {
        let ctx = Context::default();
        touch::install(&ctx);
        let frame = demo::frame_at(3.0, 1);
        let actions = if offers { actions() } else { Vec::new() };
        let game = Game {
            frame: &frame,
            actions: &actions,
            stale: false,
        };
        let desk = Desk::default();
        let mut pressed = Vec::new();
        // The first frame only tells egui where the wheel is.
        for events in std::iter::once(Vec::new()).chain(frames) {
            let input = RawInput {
                screen_rect: Some(RECT),
                events,
                ..RawInput::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                pressed.extend(wheel.draw(ui, RECT, &game, &desk).map(|p| p.action()));
            });
            output.textures_delta.clear();
        }
        pressed
    }

    fn tap(place: Pos2) -> Vec<Vec<Event>> {
        vec![finger(place, true), Vec::new(), finger(place, false), Vec::new()]
    }

    fn on(ring: (f32, f32), piece: usize, count: usize) -> Pos2 {
        let (from, to) = span(piece, count);
        at(
            RECT.center(),
            f32::midpoint(from, to),
            f32::midpoint(ring.0, ring.1) * 199.0,
        )
    }

    #[test]
    fn a_tap_picks_a_group_then_sends_one_emote() {
        let mut wheel = Wheel {
            open: true,
            ..Wheel::default()
        };
        assert_eq!(play(&mut wheel, true, tap(on(OUTER, 0, 6))), ["emote_wave"]);
        assert!(play(&mut wheel, true, tap(on(INNER, 2, 6))).is_empty());
        assert_eq!(play(&mut wheel, true, tap(on(OUTER, 3, 7))), ["emote_dance"]);
        assert!(
            play(&mut wheel, false, tap(on(OUTER, 3, 7))).is_empty(),
            "not offered"
        );
        assert!(wheel.open, "stays for the next one");
        assert!(play(&mut wheel, true, tap(RECT.center())).is_empty());
        assert!(!wheel.open);
    }

    #[test]
    fn a_finger_that_slides_to_another_emote_sends_nothing() {
        let mut wheel = Wheel::default();
        let (a, b) = (on(OUTER, 0, 6), on(OUTER, 2, 6));
        let slide = vec![
            finger(a, true),
            vec![Event::PointerMoved(b)],
            finger(b, false),
            Vec::new(),
        ];
        assert!(play(&mut wheel, true, slide).is_empty());
        // Nor does one that only lifts on the wheel.
        assert!(play(&mut wheel, true, vec![finger(a, false), Vec::new()]).is_empty());
    }
}
