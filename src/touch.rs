//! How presses are told apart, set for fingers on a touch screen rather than a mouse.

use eframe::egui::Context;

/// A slow, firm press counts like a quick one, and so does a finger that rolls a little. egui
/// would take the first for a long press, which does nothing here, and the second for a drag.
pub fn install(ctx: &Context) {
    ctx.options_mut(|o| {
        o.input_options.max_click_duration = f64::INFINITY;
        o.input_options.max_click_dist = 10.0;
    });
}

#[cfg(test)]
pub mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton, Pos2, TouchDeviceId, TouchId, TouchPhase};

    /// What egui gets from a touch screen when a finger comes down or lifts.
    pub fn finger(pos: Pos2, down: bool) -> Vec<Event> {
        let touch = Event::Touch {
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
            vec![touch, Event::PointerMoved(pos), button]
        } else {
            vec![touch, button, Event::PointerGone]
        }
    }
}
