//! The MFD's colours and text sizes: green on black, amber and red for trouble.

use eframe::egui::{self, Color32, FontFamily, FontId, TextStyle};

pub const BG: Color32 = Color32::from_rgb(4, 8, 6);
pub const PANEL: Color32 = Color32::from_rgb(9, 17, 13);
pub const LINE: Color32 = Color32::from_rgb(28, 66, 44);
pub const GREEN: Color32 = Color32::from_rgb(80, 250, 140);
pub const DIM: Color32 = Color32::from_rgb(46, 118, 76);
pub const FAINT: Color32 = Color32::from_rgb(30, 60, 44);
pub const AMBER: Color32 = Color32::from_rgb(255, 184, 40);
pub const RED: Color32 = Color32::from_rgb(255, 72, 60);
pub const WHITE: Color32 = Color32::from_rgb(220, 240, 228);

/// Text sizes, all in the monospace family so digits don't jump about.
pub const SMALL: f32 = 12.0;
pub const BODY: f32 = 15.0;
pub const MID: f32 = 22.0;
pub const BIG: f32 = 30.0;

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn install(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.text_styles.insert(TextStyle::Body, mono(BODY));
        s.text_styles.insert(TextStyle::Button, mono(BODY));
        s.text_styles.insert(TextStyle::Small, mono(SMALL));
        s.text_styles.insert(TextStyle::Heading, mono(20.0));
        s.text_styles.insert(TextStyle::Monospace, mono(BODY));
        s.visuals = egui::Visuals::dark();
        s.visuals.panel_fill = BG;
        s.visuals.window_fill = PANEL;
        s.visuals.override_text_color = Some(GREEN);
        s.visuals.extreme_bg_color = PANEL;
        s.visuals.selection.bg_fill = DIM;
        s.visuals.widgets.inactive.weak_bg_fill = PANEL;
        s.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, LINE);
        s.visuals.widgets.hovered.weak_bg_fill = FAINT;
        s.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, GREEN);
        s.visuals.widgets.active.weak_bg_fill = DIM;
    });
}
