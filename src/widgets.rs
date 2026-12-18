//! Instruments painted with egui: readouts, bars, switches, annunciator lamps, a heading tape
//! and a shield plot. Each takes a fixed size, so pages line up like a cockpit display.

use eframe::egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use sc_field_catalog::NO_DATA;
use sc_telemetry_proto::v1::vehicle_annunciator::AnnunciatorState;

use crate::read::{Level, Reading, Switch};
use crate::theme::{self, AMBER, BG, DIM, FAINT, GREEN, LINE, RED, mono};

/// Whether flashing things are lit right now: twice a second.
pub fn blink(ui: &Ui) -> bool {
    ui.ctx().input(|i| i.time).fract() < 0.5
}

pub fn level_colour(level: Level, lit: bool) -> Color32 {
    match level {
        Level::Normal => GREEN,
        Level::Warning => AMBER,
        Level::Danger => RED,
        Level::Critical if lit => RED,
        Level::Critical => FAINT,
    }
}

/// A heading for a group of instruments: dim text and a rule.
pub fn section(ui: &mut Ui, title: &str) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, theme::SMALL + 6.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let text = painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        title,
        mono(theme::SMALL),
        DIM,
    );
    painter.line_segment(
        [
            pos2(text.right() + 6.0, rect.center().y),
            pos2(rect.right(), rect.center().y),
        ],
        Stroke::new(1.0, LINE),
    );
}

/// A label over a value. The value takes the colour of its level.
pub fn readout(ui: &mut Ui, width: f32, label: &str, reading: Option<&Reading>, size: f32) {
    let height = theme::SMALL + 4.0 + size;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.text(rect.left_top(), Align2::LEFT_TOP, label, mono(theme::SMALL), DIM);
    let (text, colour) = match reading {
        Some(r) => (r.text.as_str(), level_colour(r.level, blink(ui))),
        None => (NO_DATA, FAINT),
    };
    painter.text(rect.left_bottom(), Align2::LEFT_BOTTOM, text, mono(size), colour);
}

/// A label and value on one line, with a bar under them filled to the reading's fraction.
pub fn bar(ui: &mut Ui, width: f32, label: &str, reading: Option<&Reading>) {
    let height = theme::BODY + 12.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let lit = blink(ui);
    let (text, colour) = match reading {
        Some(r) => (r.text.as_str(), level_colour(r.level, lit)),
        None => (NO_DATA, FAINT),
    };
    painter.text(rect.left_top(), Align2::LEFT_TOP, label, mono(theme::SMALL), DIM);
    painter.text(
        rect.right_top(),
        Align2::RIGHT_TOP,
        text,
        mono(theme::BODY),
        colour,
    );
    let track = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 6.0), rect.right_bottom());
    painter.rect_filled(track, CornerRadius::ZERO, FAINT);
    if let Some(fraction) = reading.and_then(|r| r.fraction) {
        #[allow(clippy::cast_possible_truncation)]
        let fraction = fraction.clamp(0.0, 1.0) as f32;
        let fill = Rect::from_min_size(track.min, vec2(track.width() * fraction, track.height()));
        painter.rect_filled(fill, CornerRadius::ZERO, colour);
    }
}

/// A small box for a setting: lit when on, dark when off, struck through when not fitted.
pub fn switch(ui: &mut Ui, width: f32, label: &str, state: Option<Switch>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let inner = rect.shrink(1.0);
    let (fill, stroke, text) = match state {
        Some(Switch::On) => (GREEN, GREEN, BG),
        Some(Switch::Off) => (BG, DIM, DIM),
        Some(Switch::NotFitted) | None => (BG, FAINT, FAINT),
    };
    painter.rect_filled(inner, CornerRadius::same(3), fill);
    painter.rect_stroke(
        inner,
        CornerRadius::same(3),
        Stroke::new(1.0, stroke),
        StrokeKind::Inside,
    );
    painter.text(
        inner.center(),
        Align2::CENTER_CENTER,
        label,
        mono(theme::SMALL),
        text,
    );
    if state == Some(Switch::NotFitted) {
        painter.line_segment([inner.left_bottom(), inner.right_top()], Stroke::new(1.0, FAINT));
    }
}

/// An annunciator lamp, as the game's cockpit shows it: amber for minor, red for major.
pub fn lamp(ui: &mut Ui, width: f32, label: &str, state: Option<AnnunciatorState>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let inner = rect.shrink(2.0);
    let lit = blink(ui);
    let (fill, stroke, text) = match state {
        Some(AnnunciatorState::MinorOn) => (AMBER, AMBER, BG),
        Some(AnnunciatorState::MajorOn) => (RED, RED, BG),
        Some(AnnunciatorState::MinorFlashing) if lit => (AMBER, AMBER, BG),
        Some(AnnunciatorState::MajorFlashing) if lit => (RED, RED, BG),
        Some(AnnunciatorState::MinorFlashing) => (BG, AMBER, AMBER),
        Some(AnnunciatorState::MajorFlashing) => (BG, RED, RED),
        Some(AnnunciatorState::Nominal) => (BG, DIM, GREEN),
        Some(AnnunciatorState::Off | AnnunciatorState::Unspecified) | None => (BG, FAINT, FAINT),
    };
    painter.rect_filled(inner, CornerRadius::ZERO, fill);
    painter.rect_stroke(
        inner,
        CornerRadius::ZERO,
        Stroke::new(1.5, stroke),
        StrokeKind::Inside,
    );
    painter.text(
        inner.center(),
        Align2::CENTER_CENTER,
        label,
        mono(theme::BODY),
        text,
    );
}

/// A compass tape centred on the heading, ticks every 5°, figures every 30°.
pub fn heading_tape(ui: &mut Ui, width: f32, heading: Option<f64>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, LINE),
        StrokeKind::Inside,
    );
    let Some(heading) = heading else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "HDG —",
            mono(theme::BODY),
            FAINT,
        );
        return;
    };
    let span = 90.0; // degrees across the tape
    #[allow(clippy::cast_possible_truncation)]
    let per_degree = rect.width() / span as f32;
    let first = ((heading - span / 2.0) / 5.0).floor() as i64 * 5;
    let mut degree = first;
    while (degree as f64) <= heading + span / 2.0 {
        #[allow(clippy::cast_possible_truncation)]
        let x = rect.center().x + ((degree as f64 - heading) as f32) * per_degree;
        let major = degree.rem_euclid(30) == 0;
        let tick = if major { 12.0 } else { 6.0 };
        painter.line_segment(
            [pos2(x, rect.bottom() - tick), pos2(x, rect.bottom())],
            Stroke::new(1.0, DIM),
        );
        if major {
            let label = match degree.rem_euclid(360) {
                0 => "N".to_owned(),
                90 => "E".to_owned(),
                180 => "S".to_owned(),
                270 => "W".to_owned(),
                d => format!("{:02}", d / 10),
            };
            painter.text(
                pos2(x, rect.bottom() - 14.0),
                Align2::CENTER_BOTTOM,
                label,
                mono(theme::SMALL),
                DIM,
            );
        }
        degree += 5;
    }
    let box_rect = Rect::from_center_size(pos2(rect.center().x, rect.top() + 10.0), vec2(48.0, 18.0));
    painter.rect_filled(box_rect, CornerRadius::ZERO, BG);
    painter.rect_stroke(
        box_rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, GREEN),
        StrokeKind::Inside,
    );
    #[allow(clippy::cast_possible_truncation)]
    let shown = (heading.round() as i64).rem_euclid(360);
    painter.text(
        box_rect.center(),
        Align2::CENTER_CENTER,
        format!("{shown:03}"),
        mono(theme::BODY),
        GREEN,
    );
    painter.line_segment(
        [
            pos2(rect.center().x, box_rect.bottom()),
            pos2(rect.center().x, rect.bottom()),
        ],
        Stroke::new(1.5, GREEN),
    );
}

/// The shield faces around a ship outline: front at the top. Each face is a band whose colour
/// and width follow its strength. `faces` is front, back, left, right, as fractions 0–1.
pub fn shield_plot(ui: &mut Ui, size: f32, faces: [Option<f64>; 4]) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter_at(rect);
    let c = rect.center();
    let ship = size * 0.18;
    painter.add(eframe::egui::Shape::convex_polygon(
        vec![
            pos2(c.x, c.y - ship),
            pos2(c.x + ship * 0.7, c.y + ship),
            pos2(c.x - ship * 0.7, c.y + ship),
        ],
        Color32::TRANSPARENT,
        Stroke::new(1.5, DIM),
    ));
    let reach = size * 0.36;
    let long = size * 0.5;
    let thick = |f: f64| {
        #[allow(clippy::cast_possible_truncation)]
        let f = f.clamp(0.0, 1.0) as f32;
        3.0 + 9.0 * f
    };
    let colour = |f: Option<f64>| match f {
        Some(f) if f >= 0.5 => GREEN,
        Some(f) if f >= 0.2 => AMBER,
        Some(f) if f > 0.0 => RED,
        _ => FAINT,
    };
    let [front, back, left, right] = faces;
    let band = |centre: eframe::egui::Pos2, horizontal: bool, f: Option<f64>| {
        let t = thick(f.unwrap_or(0.0));
        let size = if horizontal { vec2(long, t) } else { vec2(t, long) };
        painter.rect_filled(
            Rect::from_center_size(centre, size),
            CornerRadius::same(2),
            colour(f),
        );
    };
    band(pos2(c.x, c.y - reach), true, front);
    band(pos2(c.x, c.y + reach), true, back);
    band(pos2(c.x - reach, c.y), false, left);
    band(pos2(c.x + reach, c.y), false, right);
    let pct = |f: Option<f64>| f.map_or_else(|| NO_DATA.to_owned(), |f| format!("{:.0}%", f * 100.0));
    let small = mono(theme::SMALL);
    painter.text(
        pos2(c.x, rect.top()),
        Align2::CENTER_TOP,
        pct(front),
        small.clone(),
        colour(front),
    );
    painter.text(
        pos2(c.x, rect.bottom()),
        Align2::CENTER_BOTTOM,
        pct(back),
        small.clone(),
        colour(back),
    );
    painter.text(
        // Above the band, clear of it.
        pos2(c.x - reach, c.y - long / 2.0 - 2.0),
        Align2::CENTER_BOTTOM,
        pct(left),
        small.clone(),
        colour(left),
    );
    painter.text(
        // Above the band, clear of it.
        pos2(c.x + reach, c.y - long / 2.0 - 2.0),
        Align2::CENTER_BOTTOM,
        pct(right),
        small,
        colour(right),
    );
}

/// A plain line of text in a given colour, in the monospace body size.
pub fn line(ui: &mut Ui, text: impl Into<String>, colour: Color32) {
    ui.label(
        eframe::egui::RichText::new(text.into())
            .color(colour)
            .font(mono(theme::BODY)),
    );
}
