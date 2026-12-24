//! How large everything is drawn. The pages are laid out for the window the MFD opens with; in a
//! larger one, such as a full-screen touch screen, everything grows with it, keys included.

use eframe::egui::{Context, Vec2, gui_zoom::kb_shortcuts, vec2};

/// The window the MFD opens with, in the system's points. At this size nothing is scaled.
pub const DEFAULT: Vec2 = vec2(840.0, 620.0);
/// The smallest window. The pages are never given less room than this, however large they are drawn.
pub const LEAST: Vec2 = vec2(680.0, 520.0);

/// How much one press of Ctrl + or Ctrl - changes the size.
const STEP: f32 = 0.1;

/// The player's own adjustment, on top of the size that fits the window.
pub struct Scale {
    adjust: f32,
}

impl Default for Scale {
    fn default() -> Self {
        Self { adjust: 1.0 }
    }
}

impl Scale {
    /// Takes the size keys and fits everything to the window. Call it once a frame.
    pub fn update(&mut self, ctx: &Context) {
        // egui's points shrink as its zoom grows; the window's own size doesn't.
        let window = ctx.content_rect().size() * ctx.zoom_factor();
        ctx.input_mut(|i| {
            let larger = i.consume_shortcut(&kb_shortcuts::ZOOM_IN)
                || i.consume_shortcut(&kb_shortcuts::ZOOM_IN_SECONDARY);
            if i.consume_shortcut(&kb_shortcuts::ZOOM_RESET) {
                self.adjust = 1.0;
            } else if larger && zoom(window, self.adjust) < largest(window) {
                self.adjust += STEP;
            } else if i.consume_shortcut(&kb_shortcuts::ZOOM_OUT) {
                self.adjust = (self.adjust - STEP).max(0.5);
            }
        });
        let zoom = zoom(window, self.adjust);
        // Not for rounding: each change lays out and draws all the text again.
        if (zoom - ctx.zoom_factor()).abs() > 0.002 {
            ctx.set_zoom_factor(zoom);
        }
    }
}

/// The size that fits `room` exactly into the window, one way or the other.
fn fit(window: Vec2, room: Vec2) -> f32 {
    (window.x / room.x).min(window.y / room.y)
}

/// The largest size that leaves the pages the room of the smallest window.
fn largest(window: Vec2) -> f32 {
    fit(window, LEAST).max(0.2)
}

/// How much larger than normal to draw in a window of this size.
fn zoom(window: Vec2, adjust: f32) -> f32 {
    let wanted = fit(window, DEFAULT).max(1.0) * adjust;
    wanted.min(largest(window))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn the_window_it_opens_with_is_not_scaled() {
        assert!(close(zoom(DEFAULT, 1.0), 1.0));
        assert!(close(zoom(LEAST, 1.0), 1.0), "nor is the smallest one");
    }

    #[test]
    fn a_full_screen_window_is_larger() {
        assert!(close(zoom(vec2(1920.0, 1080.0), 1.0), 1080.0 / 620.0));
        assert!(close(zoom(vec2(1280.0, 800.0), 1.0), 800.0 / 620.0));
        assert!(
            close(zoom(vec2(1080.0, 1920.0), 1.0), 1080.0 / 840.0),
            "upright, the width is what limits it"
        );
    }

    #[test]
    fn a_screen_too_small_for_the_pages_shrinks_them() {
        assert!(close(zoom(vec2(800.0, 480.0), 1.0), 480.0 / 520.0));
    }

    #[test]
    fn the_players_adjustment_stops_at_the_least_room() {
        let window = vec2(1920.0, 1080.0);
        assert!(close(zoom(window, 1.1), 1.1 * 1080.0 / 620.0));
        assert!(close(zoom(window, 0.5), 0.5 * 1080.0 / 620.0));
        assert!(close(zoom(window, 3.0), 1080.0 / 520.0));
    }
}
