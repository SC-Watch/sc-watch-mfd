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
    use super::install;
    use crate::widgets::{Row, setting_row};
    use eframe::egui::{
        Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, ScrollArea, TouchDeviceId, TouchId,
        TouchPhase, pos2, vec2,
    };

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

    /// A list of ten rows, 44 points each, in a window that shows six.
    struct List(Context);

    impl List {
        fn new() -> Self {
            let ctx = Context::default();
            install(&ctx);
            let list = Self(ctx);
            // The first touch the window gets tells egui there is a touch screen: here, beside the rows.
            list.draw(Vec::new());
            list.draw(finger(pos2(780.0, 10.0), true));
            list.draw(finger(pos2(780.0, 10.0), false));
            list
        }

        /// Returns the row that was pressed.
        fn draw(&self, events: Vec<Event>) -> Option<usize> {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(796.0, 264.0))),
                events,
                ..RawInput::default()
            };
            let mut pressed = None;
            let mut output = self.0.run_ui(input, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    for i in 0..10 {
                        if setting_row(ui, 700.0, 40.0, &format!("ROW {i}"), Row::Ready(Some(true))) {
                            pressed = Some(i);
                        }
                    }
                });
            });
            output.textures_delta.clear();
            pressed
        }
    }

    #[test]
    fn a_tap_presses_a_row_and_a_swipe_scrolls_the_list() {
        let list = List::new();
        let at = pos2(120.0, 20.0);
        assert_eq!(list.draw(finger(at, true)), None);
        assert_eq!(list.draw(finger(at, false)), Some(0));

        list.draw(finger(pos2(200.0, 250.0), true));
        for y in [240.0, 200.0, 160.0, 120.0, 80.0, 40.0] {
            assert_eq!(list.draw(vec![Event::PointerMoved(pos2(200.0, y))]), None);
        }
        assert_eq!(list.draw(finger(pos2(200.0, 40.0), false)), None);
        for _ in 0..60 {
            list.draw(Vec::new());
        }
        // A tap far from where the finger lifted doesn't move the list.
        let last = pos2(200.0, 240.0);
        for _ in 0..2 {
            list.draw(finger(last, true));
            list.draw(Vec::new());
            assert_eq!(list.draw(finger(last, false)), Some(9));
        }
    }
}
