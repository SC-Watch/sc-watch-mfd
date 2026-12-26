//! Instruments painted with egui: readouts, pip bars, switches, annunciator lamps, a heading
//! tape, a shield plot, list rows, a graph and the title bar. Each takes a fixed size, so pages
//! line up like a cockpit display. All shapes are drawn here; none come from the game.

use std::sync::Arc;

use eframe::egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontId, Galley, Id, Label, Painter, Pos2, Rect, Response,
    RichText, Role, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, WidgetInfo, pos2, text::LayoutJob,
    text::TextFormat, vec2,
};
use sc_field_catalog::NO_DATA;
use sc_telemetry_proto::v1::vehicle_annunciator::AnnunciatorState;

use crate::read::{Level, Reading, Switch};
use crate::theme::{
    self, AMBER, BG, BRIGHT, CYAN, DIM, FAINT, GREY, HATCH, LINE, MUTED, OFF, ON, ON_TRACK, PANEL, RED,
    ROUND, ROW, STRIP, TEAL, mono, sans,
};

/// Whether flashing things are lit right now: twice a second.
pub fn blink(ui: &Ui) -> bool {
    ui.ctx().input(|i| i.time).fract() < 0.5
}

/// The colour of a value at a level.
pub fn level_colour(level: Level, lit: bool) -> Color32 {
    match level {
        Level::Normal => BRIGHT,
        Level::Warning => AMBER,
        Level::Danger => RED,
        Level::Critical if lit => RED,
        Level::Critical => FAINT,
    }
}

/// The colour of a bar at a level: cyan when all is well.
fn bar_colour(level: Level, lit: bool) -> Color32 {
    match level {
        Level::Normal => CYAN,
        other => level_colour(other, lit),
    }
}

/// Text laid out with extra space between the letters, as the game's titles are.
pub fn spaced(painter: &Painter, text: &str, font: FontId, colour: Color32, spacing: f32) -> Arc<Galley> {
    let mut job = LayoutJob::default();
    job.append(
        text,
        0.0,
        TextFormat {
            font_id: font,
            color: colour,
            extra_letter_spacing: spacing,
            ..TextFormat::default()
        },
    );
    painter.layout_job(job)
}

/// One line of text no wider than `room`: smaller if need be, and cut short if that isn't enough.
pub fn fitted(painter: &Painter, text: &str, font: FontId, colour: Color32, room: f32) -> Arc<Galley> {
    let whole = painter.layout_no_wrap(text.to_owned(), font.clone(), colour);
    if whole.size().x <= room {
        return whole;
    }
    let size = (font.size * room / whole.size().x * 0.99).max(font.size * 0.65);
    paragraph(painter, text, FontId::new(size, font.family), colour, room, 1)
}

/// Text wrapped to `room` on at most `rows` lines, cut short if it is longer.
pub fn paragraph(
    painter: &Painter,
    text: &str,
    font: FontId,
    colour: Color32,
    room: f32,
    rows: usize,
) -> Arc<Galley> {
    let mut job = LayoutJob::simple(text.to_owned(), font, colour, room.max(1.0));
    job.wrap.max_rows = rows;
    job.wrap.break_anywhere = rows == 1;
    painter.layout_job(job)
}

/// A heading for a group of instruments: a tab with a cut corner, and a rule to the right.
pub fn section(ui: &mut Ui, title: &str) {
    section_with_note(ui, title, None);
}

/// A [`section`] heading with a line of small text at its right.
pub fn section_with_note(ui: &mut Ui, title: &str, note: Option<(&str, Color32)>) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 19.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let galley = spaced(&painter, title, sans(theme::SMALL), BRIGHT, 1.5);
    let tab_right = (rect.left() + galley.size().x + 24.0).min(rect.right());
    let cut = 7.0;
    painter.add(Shape::convex_polygon(
        vec![
            rect.left_top(),
            pos2(tab_right - cut, rect.top()),
            pos2(tab_right, rect.top() + cut),
            pos2(tab_right, rect.bottom()),
            rect.left_bottom(),
        ],
        STRIP,
        Stroke::NONE,
    ));
    painter.line_segment([rect.left_top(), rect.left_bottom()], Stroke::new(2.0, CYAN));
    painter.galley(
        pos2(rect.left() + 9.0, rect.center().y - galley.size().y / 2.0),
        galley,
        BRIGHT,
    );
    painter.line_segment(
        [
            pos2(tab_right, rect.bottom() - 0.5),
            pos2(rect.right(), rect.bottom() - 0.5),
        ],
        Stroke::new(1.0, LINE),
    );
    if let Some((note, colour)) = note {
        let note = fitted(
            &painter,
            note,
            sans(theme::SMALL),
            colour,
            rect.right() - tab_right - 8.0,
        );
        let at = pos2(
            rect.right() - note.size().x,
            rect.center().y - 1.0 - note.size().y / 2.0,
        );
        painter.galley(at, note, colour);
    }
}

/// A label over a value. The value takes the colour of its level.
pub fn readout(ui: &mut Ui, width: f32, label: &str, reading: Option<&Reading>, size: f32) {
    let height = theme::SMALL + 4.0 + size;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        label,
        sans(theme::SMALL),
        MUTED,
    );
    let (text, colour) = match reading {
        Some(r) => (r.text.as_str(), level_colour(r.level, blink(ui))),
        None => (NO_DATA, FAINT),
    };
    painter.text(rect.left_bottom(), Align2::LEFT_BOTTOM, text, mono(size), colour);
}

/// A label and value on one line, with a row of pips under them lit to the reading's fraction.
pub fn bar(ui: &mut Ui, width: f32, label: &str, reading: Option<&Reading>) {
    let height = theme::BODY + 13.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let lit = blink(ui);
    let (text, colour) = match reading {
        Some(r) => (r.text.as_str(), level_colour(r.level, lit)),
        None => (NO_DATA, FAINT),
    };
    painter.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        label,
        sans(theme::SMALL),
        MUTED,
    );
    painter.text(
        rect.right_top(),
        Align2::RIGHT_TOP,
        text,
        mono(theme::BODY),
        colour,
    );
    let track = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 7.0), rect.right_bottom());
    let fill = reading.map_or(FAINT, |r| bar_colour(r.level, lit));
    pips(&painter, track, reading.and_then(|r| r.fraction), fill);
}

/// How many of `count` pips are lit for a fraction: at least one for anything above nothing.
pub fn lit_pips(fraction: f64, count: usize) -> usize {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let lit = (fraction.clamp(0.0, 1.0) * count as f64).round() as usize;
    if fraction > 0.0 { lit.max(1) } else { lit }
}

/// A row of pips across `track`, the first ones lit to `fraction`.
pub fn pips(painter: &Painter, track: Rect, fraction: Option<f64>, colour: Color32) {
    pips_of(painter, track, 12.0, fraction, colour);
}

/// The same with a pip every `step` or so.
pub fn pips_of(painter: &Painter, track: Rect, step: f32, fraction: Option<f64>, colour: Color32) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = ((track.width() / step).floor() as usize).clamp(8, 40);
    let gap = (step / 4.0).min(2.0);
    #[allow(clippy::cast_precision_loss)]
    let width = (track.width() - gap * (count as f32 - 1.0)) / count as f32;
    let lit = fraction.map_or(0, |f| lit_pips(f, count));
    for i in 0..count {
        #[allow(clippy::cast_precision_loss)]
        let x = track.left() + i as f32 * (width + gap);
        let pip = Rect::from_min_size(pos2(x, track.top()), vec2(width, track.height()));
        let fill = if i < lit { colour } else { STRIP };
        painter.rect_filled(pip, CornerRadius::same(1), fill);
    }
}

/// A setting with a slide switch: green and to the right when on, grey and to the left when
/// off, empty and struck through when the ship lacks it.
pub fn switch(ui: &mut Ui, width: f32, label: &str, state: Option<Switch>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let inner = rect.shrink2(vec2(0.0, 1.5));
    painter.rect_filled(inner, ROUND, ROW);
    let (text, track, edge, knob) = match state {
        Some(Switch::On) => (BRIGHT, ON_TRACK, ON, Some((ON, true))),
        Some(Switch::Off) => (GREY, PANEL, OFF, Some((OFF, false))),
        Some(Switch::NotFitted) | None => (FAINT, PANEL, FAINT, None),
    };
    let pill = Rect::from_min_size(
        pos2(inner.right() - 36.0, inner.center().y - 7.0),
        vec2(30.0, 14.0),
    );
    slide(&painter, pill, track, edge, knob);
    if state == Some(Switch::NotFitted) {
        painter.line_segment(
            [
                pill.left_center() + vec2(8.0, 0.0),
                pill.right_center() - vec2(8.0, 0.0),
            ],
            Stroke::new(1.0, FAINT),
        );
    }
    // In a narrow window the label shrinks rather than run under the switch.
    let (size, room) = (theme::SMALL + 1.0, pill.left() - inner.left() - 12.0);
    let mut name = painter.layout_no_wrap(label.to_owned(), sans(size), text);
    if name.size().x > room {
        let smaller = sans((size * room / name.size().x).max(8.0));
        name = painter.layout_no_wrap(label.to_owned(), smaller, text);
    }
    painter.galley(
        pos2(inner.left() + 8.0, inner.center().y - name.size().y / 2.0),
        name,
        text,
    );
}

/// A slide switch in `pill`: its track, its edge, and a knob at the right or left, if any.
fn slide(painter: &Painter, pill: Rect, track: Color32, edge: Color32, knob: Option<(Color32, bool)>) {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let round = CornerRadius::same((pill.height() / 2.0) as u8);
    painter.rect_filled(pill, round, track);
    painter.rect_stroke(pill, round, Stroke::new(1.2, edge), StrokeKind::Inside);
    if let Some((colour, right)) = knob {
        let in_from_end = pill.height() / 2.0;
        let x = if right {
            pill.right() - in_from_end
        } else {
            pill.left() + in_from_end
        };
        painter.circle_filled(pos2(x, pill.center().y), in_from_end - 2.5, colour);
    }
}

/// How something the player can press stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// They can press it now. On or off, if it has such a state.
    Ready(Option<bool>),
    /// Pressed: this is asked of the game, and the telemetry doesn't show it yet.
    Waiting(Option<bool>),
    /// It can't be changed now, and why. Its state, if known.
    Locked(Option<bool>, &'static str),
}

/// A setting the player can press, anywhere on the row: large, for fingers. Returns whether it
/// was pressed.
pub fn setting_row(ui: &mut Ui, width: f32, height: f32, label: &str, row: Row) -> bool {
    let ready = matches!(row, Row::Ready(_));
    let sense = if ready { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
    let shown_on = match row {
        Row::Ready(on) | Row::Waiting(on) | Row::Locked(on, _) => on,
    };
    response.widget_info(|| WidgetInfo::selected(Role::Switch, ready, shown_on == Some(true), label));
    let painter = ui.painter_at(rect);
    let (fill, line) = if ready && response.is_pointer_button_down_on() {
        (TEAL, BRIGHT)
    } else if ready && (response.hovered() || response.has_focus()) {
        (STRIP, CYAN)
    } else {
        (ROW, LINE)
    };
    painter.rect_filled(rect, ROUND, fill);
    painter.rect_stroke(rect, ROUND, Stroke::new(1.0, line), StrokeKind::Inside);

    let y = rect.center().y;
    let (mark, text) = if ready || matches!(row, Row::Waiting(_)) {
        (CYAN, BRIGHT)
    } else {
        (FAINT, DIM)
    };
    let left = rect.left() + 14.0;
    painter.add(Shape::convex_polygon(
        vec![pos2(left, y - 5.0), pos2(left + 7.0, y), pos2(left, y + 5.0)],
        mark,
        Stroke::NONE,
    ));
    let galley = spaced(&painter, label, sans(theme::BODY + 1.0), text, 0.8);
    painter.galley(pos2(left + 18.0, y - galley.size().y / 2.0), galley, text);

    let pill = Rect::from_min_size(pos2(rect.right() - 14.0 - 54.0, y - 13.0), vec2(54.0, 26.0));
    let (track, edge, knob) = match row {
        Row::Ready(Some(true)) => (ON_TRACK, ON, Some((ON, true))),
        Row::Ready(on) => (PANEL, OFF, on.map(|on| (GREY, on))),
        Row::Waiting(on) => (PANEL, AMBER, on.map(|on| (AMBER, on))),
        Row::Locked(on, _) => (PANEL, FAINT, on.map(|on| (FAINT, on))),
    };
    slide(&painter, pill, track, edge, knob);
    let aside = match row {
        Row::Ready(_) => None,
        Row::Waiting(_) => Some(("SENT", AMBER)),
        Row::Locked(_, why) => Some((why, DIM)),
    };
    if let Some((aside, colour)) = aside {
        painter.text(
            pos2(pill.left() - 12.0, y),
            Align2::RIGHT_CENTER,
            aside,
            sans(theme::SMALL),
            colour,
        );
    }
    ready && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A button under a page, as [`deck_key`] draws it.
pub struct DeckKey<'a> {
    pub label: &'a str,
    /// Its state, under the label.
    pub word: &'a str,
    pub colour: Color32,
    /// It has a lamp along its foot, in the colour of the state.
    pub lamp: bool,
    /// Drawn as one the player can use.
    pub usable: bool,
    /// It takes a press begun now.
    pub ready: bool,
    /// It takes holding down, not a tap.
    pub takes_holding: bool,
    /// How much of the holding is done, from 0 to 1.
    pub held: f32,
}

/// A large button for a finger: its label, its state under that, and a lamp along its foot.
pub fn deck_key(ui: &Ui, rect: Rect, id: Id, key: &DeckKey<'_>) -> Response {
    let sense = if key.ready { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, key.usable, key.label));
    let painter = ui.painter_at(rect);
    let down = key.usable && response.is_pointer_button_down_on();
    let (fill, edge) = if down && !key.takes_holding {
        (TEAL, BRIGHT)
    } else if key.usable && response.hovered() {
        (STRIP, CYAN)
    } else if key.usable {
        (ROW, OFF)
    } else {
        (ROW, LINE)
    };
    painter.rect_filled(rect, ROUND, fill);
    if key.held > 0.0 {
        let done = Rect::from_min_size(rect.min, vec2(rect.width() * key.held, rect.height()));
        painter.rect_filled(done, ROUND, TEAL);
    }
    painter.rect_stroke(rect, ROUND, Stroke::new(1.2, edge), StrokeKind::Inside);

    let text = if key.usable { BRIGHT } else { DIM };
    let mut size = theme::BODY;
    let mut label = spaced(&painter, key.label, sans(size), text, 0.6);
    let room = rect.width() - 10.0;
    if label.size().x > room {
        size = (size * room / label.size().x).max(8.0);
        label = spaced(&painter, key.label, sans(size), text, 0.4);
    }
    let middle = rect.center();
    let mut word = LayoutJob::default();
    let mut say = |text: &str, colour| {
        let format = TextFormat::simple(sans(theme::SMALL - 1.0), colour);
        word.append(text, 0.0, format);
    };
    // Even an empty text would count as a line, and lift the label.
    if !key.word.is_empty() {
        say(key.word, key.colour);
    }
    if key.takes_holding {
        say(if key.word.is_empty() { "HOLD" } else { "  ·  HOLD" }, AMBER);
    }
    let lift = if word.is_empty() { 0.0 } else { 7.0 };
    painter.galley(pos2(middle.x, middle.y - lift) - label.size() / 2.0, label, text);
    if !word.is_empty() {
        let word = painter.layout_job(word);
        let at = pos2(middle.x, middle.y + 9.0) - word.size() / 2.0;
        painter.galley(at, word, key.colour);
    }
    if key.lamp {
        let lamp = Rect::from_min_max(
            pos2(rect.left() + 8.0, rect.bottom() - 5.0),
            pos2(rect.right() - 8.0, rect.bottom() - 2.5),
        );
        let colour = if key.colour == GREY { FAINT } else { key.colour };
        painter.rect_filled(lamp, CornerRadius::same(1), colour);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Large tab keys across the head of a page. Returns the one pressed.
pub fn tabs(ui: &mut Ui, labels: &[&str], chosen: usize) -> Option<usize> {
    let gap = ui.spacing().item_spacing.x;
    #[allow(clippy::cast_precision_loss)]
    let count = labels.len() as f32;
    let width = (ui.available_width() - gap * (count - 1.0)) / count;
    let mut pressed = None;
    ui.horizontal(|ui| {
        for (i, label) in labels.iter().enumerate() {
            if tab_key(ui, width, 44.0, label, i == chosen) {
                pressed = Some(i);
            }
        }
    });
    pressed
}

/// A key for a tab across the head of a page, filled when chosen. Returns whether it was pressed.
fn tab_key(ui: &mut Ui, width: f32, height: f32, label: &str, chosen: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Tab, true, chosen, label));
    let (fill, colour) = if chosen {
        (TEAL, BRIGHT)
    } else if response.hovered() || response.has_focus() {
        (STRIP, CYAN)
    } else {
        (ROW, CYAN)
    };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, ROUND, fill);
    painter.rect_stroke(rect, ROUND, Stroke::new(1.2, CYAN), StrokeKind::Inside);
    let galley = spaced(&painter, label, sans(theme::BODY + 1.0), colour, 2.0);
    painter.galley(rect.center() - galley.size() / 2.0, galley, colour);
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// A line of small text in a fixed height, so what is above it doesn't move when it changes.
pub fn footnote(ui: &mut Ui, height: f32, text: &str, colour: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter_at(rect).text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        text,
        sans(theme::SMALL),
        colour,
    );
}

/// An annunciator lamp: a cyan key when all is well, grey text when off, amber for minor
/// trouble and red for major, flashing when the game flashes it.
pub fn lamp(ui: &mut Ui, width: f32, label: &str, state: Option<AnnunciatorState>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 30.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let inner = rect.shrink(2.0);
    let lit = blink(ui);
    let clear = Color32::TRANSPARENT;
    let (fill, stroke, text) = match state {
        Some(AnnunciatorState::MinorOn) => (AMBER, AMBER, BG),
        Some(AnnunciatorState::MajorOn) => (RED, RED, BG),
        Some(AnnunciatorState::MinorFlashing) if lit => (AMBER, AMBER, BG),
        Some(AnnunciatorState::MajorFlashing) if lit => (RED, RED, BG),
        Some(AnnunciatorState::MinorFlashing) => (ROW, AMBER, AMBER),
        Some(AnnunciatorState::MajorFlashing) => (ROW, RED, RED),
        Some(AnnunciatorState::Nominal) => (ROW, CYAN, CYAN),
        Some(AnnunciatorState::Off | AnnunciatorState::Unspecified) => (clear, clear, GREY),
        None => (clear, FAINT, FAINT),
    };
    painter.rect_filled(inner, ROUND, fill);
    painter.rect_stroke(inner, ROUND, Stroke::new(1.5, stroke), StrokeKind::Inside);
    let galley = spaced(&painter, label, sans(theme::BODY), text, 1.0);
    painter.galley(inner.center() - galley.size() / 2.0, galley, text);
}

/// A compass tape centred on the heading, ticks every 5°, figures every 30°.
pub fn heading_tape(ui: &mut Ui, width: f32, heading: Option<f64>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, ROUND, ROW);
    painter.rect_stroke(rect, ROUND, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let Some(heading) = heading else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "HDG —",
            sans(theme::BODY),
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
            Stroke::new(1.0, MUTED),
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
                sans(theme::SMALL),
                MUTED,
            );
        }
        degree += 5;
    }
    let box_rect = Rect::from_center_size(pos2(rect.center().x, rect.top() + 10.0), vec2(48.0, 18.0));
    painter.rect_filled(box_rect, ROUND, PANEL);
    painter.rect_stroke(box_rect, ROUND, Stroke::new(1.0, CYAN), StrokeKind::Inside);
    #[allow(clippy::cast_possible_truncation)]
    let shown = (heading.round() as i64).rem_euclid(360);
    painter.text(
        box_rect.center(),
        Align2::CENTER_CENTER,
        format!("{shown:03}"),
        mono(theme::BODY),
        BRIGHT,
    );
    painter.line_segment(
        [
            pos2(rect.center().x, box_rect.bottom()),
            pos2(rect.center().x, rect.bottom()),
        ],
        Stroke::new(1.5, CYAN),
    );
}

/// The shield faces around a ship outline: front at the top. Each face is a band whose colour
/// and width follow its strength. `faces` is front, back, left, right, as fractions 0–1.
pub fn shield_plot(ui: &mut Ui, size: f32, faces: [Option<f64>; 4]) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let painter = ui.painter_at(rect);
    let c = rect.center();
    let ship = size * 0.18;
    painter.add(Shape::convex_polygon(
        vec![
            pos2(c.x, c.y - ship),
            pos2(c.x + ship * 0.7, c.y + ship),
            pos2(c.x - ship * 0.7, c.y + ship),
        ],
        Color32::TRANSPARENT,
        Stroke::new(1.5, MUTED),
    ));
    let reach = size * 0.36;
    let long = size * 0.5;
    let thick = |f: f64| {
        #[allow(clippy::cast_possible_truncation)]
        let f = f.clamp(0.0, 1.0) as f32;
        3.0 + 9.0 * f
    };
    let colour = |f: Option<f64>| match f {
        Some(f) if f >= 0.5 => CYAN,
        Some(f) if f >= 0.2 => AMBER,
        Some(f) if f > 0.0 => RED,
        _ => FAINT,
    };
    let text_colour = |f: Option<f64>| match colour(f) {
        c if c == CYAN => BRIGHT,
        c => c,
    };
    let [front, back, left, right] = faces;
    let band = |centre: Pos2, horizontal: bool, f: Option<f64>| {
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
        text_colour(front),
    );
    painter.text(
        pos2(c.x, rect.bottom()),
        Align2::CENTER_BOTTOM,
        pct(back),
        small.clone(),
        text_colour(back),
    );
    painter.text(
        // Above the band, clear of it.
        pos2(c.x - reach, c.y - long / 2.0 - 2.0),
        Align2::CENTER_BOTTOM,
        pct(left),
        small.clone(),
        text_colour(left),
    );
    painter.text(
        // Above the band, clear of it.
        pos2(c.x + reach, c.y - long / 2.0 - 2.0),
        Align2::CENTER_BOTTOM,
        pct(right),
        small,
        text_colour(right),
    );
}

/// A plain line of text in a given colour, in the monospace body size.
pub fn line(ui: &mut Ui, text: impl Into<String>, colour: Color32) {
    ui.label(RichText::new(text.into()).color(colour).font(mono(theme::BODY)));
}

/// A key and its value on one line; a long value wraps under itself.
pub fn pair(ui: &mut Ui, key: &str, value: &str, colour: Color32) {
    ui.horizontal_top(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(74.0, theme::BODY + 3.0), Sense::hover());
        ui.painter().text(
            rect.left_center(),
            Align2::LEFT_CENTER,
            key,
            sans(theme::SMALL + 1.0),
            MUTED,
        );
        ui.add(Label::new(RichText::new(value).font(mono(theme::BODY)).color(colour)).wrap());
    });
}

/// A row in a list, like a component row on the game's screens: a mark if `marked`, a name,
/// and a state at the right in its colour.
pub fn list_row(ui: &mut Ui, width: f32, marked: bool, name: &str, state: &str, colour: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 25.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let inner = rect.shrink2(vec2(0.0, 1.5));
    painter.rect_filled(inner, ROUND, ROW);
    let y = inner.center().y;
    if marked {
        painter.rect_filled(
            Rect::from_center_size(pos2(inner.left() + 10.0, y), vec2(6.0, 6.0)),
            CornerRadius::same(1),
            CYAN,
        );
    }
    let name_colour = if colour == GREY { GREY } else { BRIGHT };
    painter.text(
        pos2(inner.left() + 22.0, y),
        Align2::LEFT_CENTER,
        name,
        sans(theme::BODY - 1.0),
        name_colour,
    );
    let state_rect = painter.text(
        pos2(inner.right() - 8.0, y),
        Align2::RIGHT_CENTER,
        state,
        sans(theme::SMALL + 1.0),
        colour,
    );
    // Keep a long name off the state.
    painter.rect_filled(
        Rect::from_min_max(
            pos2(state_rect.left() - 10.0, inner.top()),
            pos2(state_rect.left() - 4.0, inner.bottom()),
        ),
        CornerRadius::ZERO,
        ROW,
    );
}

/// A line graph of recent values, newest at the right, across `slots` places. Each series is
/// its values, oldest first, with `None` for a gap. `top` is the value at the top edge; each
/// guide is a dashed line with its value.
pub fn graph(
    ui: &mut Ui,
    size: Vec2,
    slots: usize,
    top: f32,
    guides: &[f32],
    series: &[(&[Option<f32>], Color32)],
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, ROUND, ROW);
    painter.rect_stroke(rect, ROUND, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let plot = rect.shrink2(vec2(6.0, 6.0));
    let y_of = |v: f32| plot.bottom() - (v / top).clamp(0.0, 1.0) * plot.height();
    for &guide in guides {
        let y = y_of(guide);
        painter.extend(Shape::dashed_line(
            &[pos2(plot.left(), y), pos2(plot.right(), y)],
            Stroke::new(1.0, LINE),
            4.0,
            4.0,
        ));
        painter.text(
            pos2(plot.left() + 2.0, y - 1.0),
            Align2::LEFT_BOTTOM,
            format!("{guide:.0}"),
            mono(theme::SMALL - 1.0),
            MUTED,
        );
    }
    #[allow(clippy::cast_precision_loss)]
    let step = plot.width() / (slots.max(2) - 1) as f32;
    for (values, colour) in series {
        let skip = slots.saturating_sub(values.len());
        let mut run: Vec<Pos2> = Vec::new();
        let flush = |run: &mut Vec<Pos2>| {
            match run.len() {
                0 => {}
                1 => {
                    painter.circle_filled(run[0], 1.5, *colour);
                }
                _ => {
                    painter.add(Shape::line(std::mem::take(run), Stroke::new(1.5, *colour)));
                }
            }
            run.clear();
        };
        for (i, value) in values.iter().rev().take(slots).rev().enumerate() {
            #[allow(clippy::cast_precision_loss)]
            let x = plot.left() + (skip + i) as f32 * step;
            match value {
                Some(v) => run.push(pos2(x, y_of(*v))),
                None => flush(&mut run),
            }
        }
        flush(&mut run);
    }
}

/// The bar along the foot of the screen: the page's name between keys for the page before and
/// the page after. Returns -1 or 1 when one of them is clicked, else 0.
pub fn title_bar(ui: &mut Ui, title: &str) -> i32 {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 26.0), Sense::hover());
    let key = 42.0;
    let gap = 4.0;
    let before = Rect::from_min_size(rect.min, vec2(key, rect.height()));
    let after = Rect::from_min_max(pos2(rect.right() - key, rect.top()), rect.max);
    let bar = Rect::from_min_max(
        pos2(before.right() + gap, rect.top()),
        pos2(after.left() - gap, rect.bottom()),
    );
    let mut step = 0;
    for (area, glyph, delta) in [(before, "<", -1), (after, ">", 1)] {
        let response = ui
            .interact(area, ui.scope_id().with(("title_key", delta)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let fill = if response.hovered() { TEAL } else { STRIP };
        let painter = ui.painter();
        painter.rect_filled(area, ROUND, fill);
        painter.text(
            area.center(),
            Align2::CENTER_CENTER,
            glyph,
            sans(theme::BODY),
            CYAN,
        );
        if response.clicked() {
            step = delta;
        }
    }
    let painter = ui.painter();
    painter.rect_filled(bar, ROUND, TEAL);
    let stripes = Rect::from_min_max(bar.min, pos2(bar.left() + bar.width() * 0.2, bar.bottom()));
    let clipped = ui.painter_at(stripes);
    let mut x = stripes.left() - bar.height();
    while x < stripes.right() {
        clipped.line_segment(
            [pos2(x, bar.bottom()), pos2(x + bar.height(), bar.top())],
            Stroke::new(2.0, HATCH),
        );
        x += 7.0;
    }
    painter.line_segment([bar.left_top(), bar.left_bottom()], Stroke::new(2.0, CYAN));
    let galley = spaced(painter, title, sans(theme::BODY), BRIGHT, 3.0);
    painter.galley(bar.center() - galley.size() / 2.0, galley, BRIGHT);
    step
}

#[cfg(test)]
mod tests {
    use super::lit_pips;

    #[test]
    fn pips_light_to_the_fraction() {
        assert_eq!(lit_pips(0.0, 20), 0);
        assert_eq!(lit_pips(0.001, 20), 1, "anything above nothing shows");
        assert_eq!(lit_pips(0.5, 20), 10);
        assert_eq!(lit_pips(1.0, 20), 20);
        assert_eq!(lit_pips(1.7, 20), 20);
        assert_eq!(lit_pips(-0.3, 20), 0);
    }
}
