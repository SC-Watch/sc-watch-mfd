//! The MFD's colours and text sizes, after the blue screens in the game's cockpits: a deep navy
//! body, cyan keys and lines, near-white values, grey for what is off, green for a switch that is
//! on, amber and red for trouble. The colours were sampled from screenshots; no artwork, icons or
//! fonts of the game are used.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle};

/// The window, behind the screen.
pub const BG: Color32 = Color32::from_rgb(0x02, 0x07, 0x0b);
/// The screen's body.
pub const PANEL: Color32 = Color32::from_rgb(0x00, 0x11, 0x1a);
/// A row, cell or key on the screen.
pub const ROW: Color32 = Color32::from_rgb(0x01, 0x1a, 0x24);
/// Heading strips and the empty part of a bar.
pub const STRIP: Color32 = Color32::from_rgb(0x01, 0x30, 0x3b);
/// The title bar and a chosen key.
pub const TEAL: Color32 = Color32::from_rgb(0x01, 0x69, 0x78);
/// The stripes on the title bar.
pub const HATCH: Color32 = Color32::from_rgb(0x0b, 0x80, 0x90);
/// Rules and frames.
pub const LINE: Color32 = Color32::from_rgb(0x17, 0x45, 0x50);
/// Keys, lit lamps and bars.
pub const CYAN: Color32 = Color32::from_rgb(0x6e, 0xcf, 0xe4);
/// Values.
pub const BRIGHT: Color32 = Color32::from_rgb(0xd4, 0xf6, 0xfd);
/// Labels over values.
pub const MUTED: Color32 = Color32::from_rgb(0x5f, 0x99, 0xa8);
/// Quiet text.
pub const DIM: Color32 = Color32::from_rgb(0x47, 0x67, 0x6f);
/// Something that is off.
pub const GREY: Color32 = Color32::from_rgb(0x97, 0xa8, 0xb0);
/// No data.
pub const FAINT: Color32 = Color32::from_rgb(0x26, 0x3a, 0x41);
/// A switch that is on.
pub const ON: Color32 = Color32::from_rgb(0x2b, 0xc2, 0x44);
/// The track of a switch that is on.
pub const ON_TRACK: Color32 = Color32::from_rgb(0x0b, 0x37, 0x1a);
/// The knob and edge of a switch that is off.
pub const OFF: Color32 = Color32::from_rgb(0x4d, 0x84, 0x92);
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xb4, 0x2a);
pub const RED: Color32 = Color32::from_rgb(0xff, 0x4d, 0x5a);

/// The corners of keys and boxes.
pub const ROUND: CornerRadius = CornerRadius::same(3);

/// Text sizes. Values that change are monospace so digits don't jump about; labels, keys and
/// titles are in the sans face.
pub const SMALL: f32 = 12.0;
pub const BODY: f32 = 15.0;
pub const MID: f32 = 22.0;
pub const BIG: f32 = 30.0;

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.text_styles.insert(TextStyle::Body, mono(BODY));
        s.text_styles.insert(TextStyle::Button, sans(BODY));
        s.text_styles.insert(TextStyle::Small, mono(SMALL));
        s.text_styles.insert(TextStyle::Heading, sans(20.0));
        s.text_styles.insert(TextStyle::Monospace, mono(BODY));
        s.visuals = egui::Visuals::dark();
        s.visuals.panel_fill = BG;
        s.visuals.window_fill = PANEL;
        s.visuals.override_text_color = Some(BRIGHT);
        s.visuals.extreme_bg_color = ROW;
        s.visuals.selection.bg_fill = TEAL;
        s.visuals.selection.stroke = Stroke::new(1.0, BRIGHT);
        s.visuals.widgets.inactive.weak_bg_fill = ROW;
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, CYAN);
        s.visuals.widgets.inactive.corner_radius = ROUND;
        s.visuals.widgets.hovered.weak_bg_fill = STRIP;
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, BRIGHT);
        s.visuals.widgets.hovered.corner_radius = ROUND;
        s.visuals.widgets.active.weak_bg_fill = TEAL;
        s.visuals.widgets.active.corner_radius = ROUND;
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    });
}
