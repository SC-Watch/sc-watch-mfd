//! What all of the MFD's buttons share, wherever they are drawn: what they say of their control,
//! and how a finger presses or holds them. One press is sent once, however long the finger rests.

use std::time::Instant;

use eframe::egui::{Context, Id, Rect, Response, Ui};

use crate::control::{Control, Desk, Game, HOLD, Press, Reading, Reads};
use crate::theme::{AMBER, DIM, GREY, ON};
use crate::widgets::{DeckKey, Row};

/// The button a finger is holding down.
struct Held {
    id: Id,
    since: Instant,
    /// Held long enough, and sent. Lifting the finger is not another press.
    done: bool,
}

/// What a finger does on a button in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    /// It came down on the button and lifted from it.
    pub clicked: bool,
    /// It came down on the button.
    pub began: bool,
    /// It is down, and on the button now.
    pub on_it: bool,
}

impl Touch {
    /// A finger on a button that is all of `rect`.
    pub fn of(ui: &Ui, rect: Rect, response: &Response) -> Self {
        Self {
            clicked: response.clicked(),
            began: response.is_pointer_button_down_on(),
            on_it: ui.ctx().input(|i| {
                i.pointer.primary_down() && i.pointer.interact_pos().is_some_and(|p| rect.contains(p))
            }),
        }
    }
}

/// The player's finger.
#[derive(Default)]
pub struct Hand {
    held: Option<Held>,
}

impl Hand {
    /// How much of a button's holding is done, from 0 to 1.
    pub fn progress(&self, id: Id, now: Instant) -> f32 {
        let held = self.held.as_ref().filter(|h| h.id == id && !h.done);
        held.map_or(0.0, |h| {
            (now.saturating_duration_since(h.since).as_secs_f32() / HOLD.as_secs_f32()).min(1.0)
        })
    }

    /// What the finger on a button comes to: `press` once it lifts, or, for one that takes
    /// holding, once it has been down for a second.
    #[allow(clippy::too_many_arguments)]
    pub fn press(
        &mut self,
        ctx: &Context,
        id: Id,
        press: Press,
        takes_holding: bool,
        touch: Touch,
        desk: &mut Desk,
        now: Instant,
    ) -> Option<Press> {
        if self.held.as_ref().is_some_and(|h| h.id == id && h.done) {
            return None;
        }
        if touch.clicked {
            if takes_holding {
                desk.tell(format!("Hold {} for a second.", press.control.name), now);
                return None;
            }
            return Some(press);
        }
        if !takes_holding {
            return None;
        }
        match &mut self.held {
            Some(held) if held.id == id => {
                if !touch.on_it {
                    self.held = None;
                } else if now.saturating_duration_since(held.since) >= HOLD {
                    held.done = true;
                    return Some(press);
                }
                ctx.request_repaint();
            }
            _ if touch.on_it && touch.began => {
                self.held = Some(Held {
                    id,
                    since: now,
                    done: false,
                });
            }
            _ => {}
        }
        None
    }

    /// Lets go when no finger is down. Call it once a frame, after all the buttons: the one that
    /// was held must still see the finger lift.
    pub fn lift(&mut self, ctx: &Context) {
        if !ctx.input(|i| i.pointer.any_down()) {
            self.held = None;
        }
    }
}

/// What a button says of its control.
pub fn look<'a>(control: &'a Control, row: Row, game: &Game<'_>) -> DeckKey<'a> {
    let (on, off) = control.words;
    let reading = control.reads.read(game.frame);
    let (word, colour) = match (row, reading) {
        (Row::Waiting(_), _) => ("SENT", AMBER),
        (_, Some(Reading::Moving(_))) if matches!(control.reads, Reads::Master(_)) => ("SPOOLING", AMBER),
        (_, Some(Reading::Moving(_))) => ("MOVING", AMBER),
        (_, Some(Reading::On)) => (on, ON),
        (_, Some(Reading::Off)) => (off, GREY),
        (Row::Locked(_, why), _) if !game.actions_off() => (why, DIM),
        _ => ("", DIM),
    };
    DeckKey {
        label: control.name,
        word,
        colour,
        lamp: reading.is_some_and(|r| r != Reading::NotFitted),
        usable: !matches!(row, Row::Locked(..)),
        opens: false,
        ready: false,
        takes_holding: false,
        held: 0.0,
    }
}
