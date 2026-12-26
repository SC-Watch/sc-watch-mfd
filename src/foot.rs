//! The PLT page: the player's body with its injuries and gear on the left, or the emote wheel, and
//! on the right what keeps them alive, where they stand and the tracked contract. It fills the
//! room it gets, whatever its shape.

use std::time::Instant;

use eframe::egui::{
    Align2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind,
    Ui, UiBuilder, pos2, vec2,
};
use sc_telemetry_client::TrackedContract;
use sc_telemetry_proto::v1::{ActorLocomotionState, ActorState, TelemetryStreamResponse};

use crate::control::{Desk, Game, Press};
use crate::emotes::Wheel;
use crate::figure::{Figure, Look};
use crate::gamelog::{Body, CARDS, Card, Part, Status};
use crate::pages::time_left;
use crate::read::{self, Level, Reading, reading};
use crate::theme::{
    AMBER, BRIGHT, CYAN, DIM, FAINT, LINE, MUTED, ON, PANEL, RED, ROUND, ROW, STRIP, mono, sans,
};
use crate::widgets::{blink, fitted, level_colour, paragraph, pips_of, section_with_note};

/// The page's height where the window leaves it less: then it scrolls.
const LEAST: f32 = 330.0;
const GAP: f32 = 10.0;
/// The height of a heading.
const HEAD: f32 = 20.0;
/// How much of the width the body takes.
const LEFT: f32 = 0.42;
/// How many seconds of heartbeat the trace shows.
const TRACE: f64 = 3.0;

/// What the page draws from.
pub struct View<'a> {
    pub frame: &'a TelemetryStreamResponse,
    pub contract: Option<&'a TrackedContract>,
    pub log: &'a Status,
    /// The player turned the game log off.
    pub log_off: bool,
    pub stale: bool,
}

#[derive(Default)]
pub struct Foot {
    pub wheel: Wheel,
    /// Heartbeats since the start, for the trace.
    beats: f64,
    beaten: Option<Instant>,
}

impl Foot {
    /// Draws the page. Returns the emote the player pressed, if any.
    pub fn page(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        game: &Game<'_>,
        desk: &Desk,
        now: Instant,
    ) -> Option<Press> {
        self.beat(view, now);
        ScrollArea::vertical()
            .id_salt("foot")
            .auto_shrink(false)
            .show(ui, |ui| {
                let size = vec2(ui.available_width(), ui.available_height().max(LEAST));
                let (room, _) = ui.allocate_exact_size(size, Sense::hover());
                let split = room.left() + (room.width() * LEFT).round();
                let left = room.with_max_x(split);
                let right = room.with_min_x(split + GAP + 4.0);
                environment(ui, right, view);
                if self.wheel.open {
                    let body = heading(ui, left, "EMOTES", None);
                    self.wheel.draw(ui, body, game, desk)
                } else {
                    self.personal(ui, left, view);
                    None
                }
            })
            .inner
    }

    /// Moves the heartbeat on at the player's own rate.
    fn beat(&mut self, view: &View<'_>, now: Instant) {
        let rate = reading(view.frame, "heart_rate")
            .and_then(|r| r.number)
            .unwrap_or(0.0);
        if let Some(last) = self.beaten
            && !view.stale
        {
            let seconds = now.saturating_duration_since(last).as_secs_f64().min(0.25);
            self.beats += seconds * rate.clamp(0.0, 250.0) / 60.0;
        }
        self.beaten = Some(now);
    }

    fn personal(&self, ui: &mut Ui, rect: Rect, view: &View<'_>) {
        let name = read::text(view.frame, "player_name");
        let note = if view.log_off {
            ("GAME LOG OFF: NO GEAR", DIM)
        } else if view.log.channel.is_none() {
            ("NO GAME LOG: NO GEAR", DIM)
        } else {
            (name.as_str(), CYAN)
        };
        let rect = heading(ui, rect, "PERSONAL SYSTEMS", Some(note));
        let painter = ui.painter_at(rect);
        let place = where_line(&painter, view.frame, rect.width());
        painter.galley(rect.min, place, CYAN);

        let vitals = rect.with_min_y(rect.bottom() - 62.0);
        self.vitals(ui, &painter, vitals, view);
        let rect = Rect::from_min_max(
            pos2(rect.left(), rect.top() + 21.0),
            pos2(rect.right(), vitals.top() - 7.0),
        );
        let gear = rect.with_max_x(rect.left() + rect.width() * 0.4);
        cards(&painter, gear, &view.log.body.cards());
        let body = rect.with_min_x(gear.right() + 4.0);
        injuries(ui, &painter, body, view);
    }

    fn vitals(&self, ui: &Ui, painter: &Painter, rect: Rect, view: &View<'_>) {
        painter.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, LINE));
        let rect = rect.with_min_y(rect.top() + 7.0);
        let radius = rect.height() / 2.0;
        health(
            painter,
            rect.left_top() + vec2(radius, radius),
            radius - 3.0,
            view.frame,
            blink(ui),
        );

        let rate = reading(view.frame, "heart_rate");
        let x = rect.left() + radius * 2.0 + 12.0;
        painter.text(
            pos2(x, rect.top() + 6.0),
            Align2::LEFT_TOP,
            "HEART RATE",
            sans(11.0),
            MUTED,
        );
        let end = value(
            painter,
            pos2(x, rect.bottom() - 4.0),
            94.0,
            rate.as_ref(),
            25.0,
            "BPM",
            blink(ui),
        );
        let trace = Rect::from_min_max(pos2(end.max(x + 74.0) + 12.0, rect.top() + 6.0), rect.max);
        if trace.width() < 30.0 {
            return;
        }
        let colour = if rate.is_some() { CYAN } else { FAINT };
        let per_second = rate.and_then(|r| r.number).unwrap_or(0.0) / 60.0;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let points = (trace.width() * 2.0) as u16;
        let line = (0..=points)
            .map(|i| {
                let along = f32::from(i) / f32::from(points.max(1));
                let ago = f64::from(1.0 - along) * TRACE;
                let height = if per_second > 0.0 {
                    pulse(self.beats - ago * per_second)
                } else {
                    0.0
                };
                pos2(
                    trace.left() + trace.width() * along,
                    trace.top() + trace.height() * (0.72 - 0.66 * height),
                )
            })
            .collect();
        painter.add(Shape::line(line, Stroke::new(1.5, colour)));
    }
}

/// The height of a heartbeat's trace, from about -0.2 to 1, at a count of beats.
fn pulse(beats: f64) -> f32 {
    let at = beats.rem_euclid(1.0);
    let wave = |middle: f64, width: f64, height: f64| height * (-((at - middle) / width).powi(2)).exp();
    #[allow(clippy::cast_possible_truncation)]
    let height = wave(0.2, 0.035, 0.12) - wave(0.35, 0.012, 0.14) + wave(0.385, 0.014, 1.0)
        - wave(0.42, 0.014, 0.26)
        + wave(0.62, 0.05, 0.2);
    #[allow(clippy::cast_possible_truncation)]
    let height = height as f32;
    height
}

/// Draws a heading across the top of `rect` and returns the room under it.
fn heading(ui: &mut Ui, rect: Rect, title: &str, note: Option<(&str, Color32)>) -> Rect {
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        section_with_note(ui, title, note);
    });
    rect.with_min_y(rect.top() + HEAD + 5.0)
}

fn state(frame: &TelemetryStreamResponse) -> Option<&ActorState> {
    frame.actor.as_ref()?.state.as_ref()
}

/// Where the player is, from the system inwards, less the outer names if there is no room.
fn where_line(
    painter: &Painter,
    frame: &TelemetryStreamResponse,
    room: f32,
) -> std::sync::Arc<eframe::egui::Galley> {
    let names: Vec<String> = state(frame)
        .and_then(|s| s.location.as_ref())
        .map(|l| {
            l.hierarchy
                .iter()
                .map(|n| n.display_name.to_uppercase())
                .collect()
        })
        .unwrap_or_default();
    if names.is_empty() {
        return painter.layout_no_wrap("LOCATION UNKNOWN".to_owned(), sans(13.0), DIM);
    }
    for skip in 0..names.len() {
        let mut text = names[skip..].join(" › ");
        if skip > 0 {
            text.insert_str(0, "… › ");
        }
        let line = painter.layout_no_wrap(text, sans(13.0), CYAN);
        if line.size().x <= room {
            return line;
        }
    }
    fitted(painter, &names[names.len() - 1], sans(13.0), CYAN, room)
}

/// What the player carries, one card for each place.
fn cards(painter: &Painter, rect: Rect, cards: &[Card; CARDS]) {
    let gap = 4.0;
    #[allow(clippy::cast_precision_loss)]
    let height = (rect.height() - gap * (CARDS as f32 - 1.0)) / CARDS as f32;
    let mut top = rect.top();
    for card in cards {
        let area = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height));
        top += height + gap;
        let (fill, edge) = if card.in_hand { (STRIP, CYAN) } else { (ROW, LINE) };
        painter.rect_filled(area, ROUND, fill);
        painter.rect_stroke(area, ROUND, Stroke::new(1.0, edge), StrokeKind::Inside);
        let room = area.width() - 14.0;
        let label = painter.layout_no_wrap(card.label.to_owned(), sans(10.0), MUTED);
        let (text, colour) = match &card.item {
            Some(item) => (item.as_str(), BRIGHT),
            None => ("—", FAINT),
        };
        let item = fitted(painter, text, sans(13.5), colour, room);
        // Both lines, in the middle of the card.
        let both = label.size().y + item.size().y;
        let y = area.center().y - both / 2.0;
        let x = area.left() + 7.0;
        painter.galley(pos2(x, y + label.size().y), item, colour);
        painter.galley(pos2(x, y), label, MUTED);
    }
}

fn tier_colour(tier: u8) -> Color32 {
    if tier == 1 { RED } else { AMBER }
}

/// The body, with a label for each injured part.
fn injuries(ui: &Ui, painter: &Painter, rect: Rect, view: &View<'_>) {
    let body: &Body = &view.log.body;
    // The game lowers the maximum of an injured player's health, wherever the injury is.
    let unplaced = body.injuries().is_empty() && lowered(view.frame);
    let figure = Figure::within(rect);
    figure.draw(painter, ui.ctx().input(|i| i.time), |part| {
        match body.tier(part) {
            Some(tier) => Look {
                colour: tier_colour(tier),
                fill: if tier == 3 { 0.22 } else { 0.38 },
            },
            None => Look {
                colour: if unplaced { AMBER } else { CYAN },
                fill: 0.08,
            },
        }
    });
    let tag = |lines: &[&str], colour: Color32, anchor: Pos2, to_the_left: bool| {
        let lines: Vec<_> = lines
            .iter()
            .map(|line| painter.layout_no_wrap((*line).to_owned(), sans(10.5), colour))
            .collect();
        let width = lines.iter().map(|l| l.size().x).fold(0.0, f32::max);
        let height: f32 = lines.iter().map(|l| l.size().y).sum();
        let size = vec2(width + 10.0, height + 5.0);
        let x = if to_the_left {
            rect.left()
        } else {
            rect.right() - size.x
        };
        let area = Rect::from_min_size(pos2(x, anchor.y - size.y / 2.0), size);
        let near = if to_the_left { area.right() } else { area.left() };
        painter.line_segment([pos2(near, anchor.y), anchor], Stroke::new(1.0, colour));
        painter.rect_filled(area, ROUND, PANEL);
        painter.rect_stroke(area, ROUND, Stroke::new(1.0, colour), StrokeKind::Inside);
        let mut y = area.top() + 2.5;
        for line in lines {
            let height = line.size().y;
            painter.galley(pos2(area.left() + 5.0, y), line, colour);
            y += height;
        }
    };
    for &(part, tier) in body.injuries() {
        // The figure faces the player, so its left arm is on the right.
        let to_the_left = !matches!(part, Part::LeftArm | Part::LeftLeg);
        let tier_line = format!("TIER {tier}");
        tag(
            &[part.name(), &tier_line],
            tier_colour(tier),
            figure.anchor(part),
            to_the_left,
        );
    }
    if unplaced {
        tag(
            &["INJURED", "PART", "UNKNOWN"],
            AMBER,
            figure.anchor(Part::Head),
            true,
        );
    }
}

/// Whether the most health the player can have is less than whole.
fn lowered(frame: &TelemetryStreamResponse) -> bool {
    let health = frame.actor.as_ref().and_then(|a| a.vitals.as_ref()?.health);
    health.is_some_and(|h| h.max >= 1.0 && h.max < 99.5)
}

/// The health in a ring. What an injury has taken off the maximum is dark red.
fn health(painter: &Painter, centre: Pos2, radius: f32, frame: &TelemetryStreamResponse, lit: bool) {
    let gauge = frame.actor.as_ref().and_then(|a| a.vitals.as_ref()?.health);
    let read = reading(frame, "health");
    let width = 5.0;
    let arc = |from: f32, to: f32, colour: Color32| {
        if to - from < 0.002 {
            return;
        }
        const STEPS: u8 = 60;
        let mut mesh = Mesh::default();
        for i in 0..=STEPS {
            let turn = from + (to - from) * f32::from(i) / f32::from(STEPS);
            let angle = turn * std::f32::consts::TAU;
            let out = vec2(angle.sin(), -angle.cos());
            mesh.colored_vertex(centre + out * (radius - width / 2.0), colour);
            mesh.colored_vertex(centre + out * (radius + width / 2.0), colour);
            if i > 0 {
                let n = u32::from(i) * 2;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        painter.add(mesh);
    };
    arc(0.0, 1.0, STRIP);
    let (text, colour) = match (&read, gauge) {
        (Some(read), Some(gauge)) if gauge.max > 0.0 => {
            let whole = gauge.max.max(100.0);
            let colour = if read.level == Level::Normal {
                CYAN
            } else {
                level_colour(read.level, lit)
            };
            arc((gauge.max / whole).clamp(0.0, 1.0), 1.0, RED.gamma_multiply(0.45));
            arc(0.0, (gauge.current / whole).clamp(0.0, 1.0), colour);
            (format!("{:.0}", gauge.current), BRIGHT)
        }
        _ => ("—".to_owned(), FAINT),
    };
    painter.text(
        centre - vec2(0.0, 4.0),
        Align2::CENTER_CENTER,
        text,
        mono(19.0),
        colour,
    );
    painter.text(
        centre + vec2(0.0, 10.0),
        Align2::CENTER_CENTER,
        "HEALTH",
        sans(8.0),
        MUTED,
    );
}

/// Splits `36.9 °C` into its number and its unit.
fn unit(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '−' | '+' | ' ')))
        .unwrap_or(text.len());
    (text[..end].trim(), text[end..].trim())
}

/// A large number standing on `foot`, with its unit. Returns where it ends.
fn value(
    painter: &Painter,
    foot: Pos2,
    room: f32,
    reading: Option<&Reading>,
    size: f32,
    of: &str,
    lit: bool,
) -> f32 {
    let (number, colour) = match reading {
        Some(r) => (unit(&r.text).0, level_colour(r.level, lit)),
        None => ("—", FAINT),
    };
    let of = painter.layout_no_wrap(of.to_owned(), sans(size * 0.48), MUTED);
    let number = fitted(painter, number, mono(size), colour, room - of.size().x - 5.0);
    // Letters stand a little above the foot of their line.
    let drop = |height: f32| height * 0.2;
    let end = foot.x + number.size().x + 5.0;
    let last = end + of.size().x;
    painter.galley(pos2(end, foot.y - of.size().y + drop(of.size().y)), of, MUTED);
    let up = number.size().y - drop(number.size().y);
    painter.galley(pos2(foot.x, foot.y - up), number, colour);
    last
}

/// What is under a tile's value.
enum Under<'a> {
    /// Pips lit to a fraction.
    Pips(Option<f64>, Color32),
    /// A coloured scale with a mark on it.
    Scale {
        at: Option<f64>,
        from: f64,
        to: f64,
        colours: &'a [(f32, Color32)],
        digits: usize,
    },
    /// A label and a value.
    Line(&'a str, String, Color32),
    Nothing,
}

const COLD: Color32 = Color32::from_rgb(0x2f, 0x6f, 0xd0);
/// 33 to 41 °C, by the catalog's limits: 34, 35 and 35.5 below, 38, 39 and 40 above.
const BODY_SCALE: &[(f32, Color32)] = &[
    (0.0, RED),
    (0.2, AMBER),
    (0.36, ON),
    (0.58, ON),
    (0.72, AMBER),
    (0.88, RED),
    (1.0, RED),
];
const OUTSIDE_SCALE: &[(f32, Color32)] = &[(0.0, COLD), (0.42, STRIP), (0.62, STRIP), (0.8, RED), (1.0, RED)];
const PRESSURE_SCALE: &[(f32, Color32)] = &[(0.0, STRIP), (0.5, CYAN), (1.0, CYAN)];

struct Tile<'a> {
    label: &'a str,
    /// A word on what the value means, at the right of the label where there is room.
    word: Option<(&'a str, Color32)>,
    reading: Option<Reading>,
    unit: &'a str,
    under: Under<'a>,
}

fn tile(painter: &Painter, area: Rect, tile: &Tile<'_>, lit: bool) {
    let inner = tile_frame(painter, area, tile.label, tile.word);
    value(
        painter,
        pos2(inner.left(), inner.top() + inner.height() * 0.62 + 2.0),
        inner.width(),
        tile.reading.as_ref(),
        25.0,
        tile.unit,
        lit,
    );
    let foot = inner.bottom();
    match &tile.under {
        Under::Pips(fraction, colour) => {
            let track = Rect::from_min_max(pos2(inner.left(), foot - 10.0), pos2(inner.right(), foot - 3.0));
            pips_of(painter, track, 6.0, *fraction, *colour);
        }
        Under::Scale {
            at,
            from,
            to,
            colours,
            digits,
        } => {
            let track = Rect::from_min_max(pos2(inner.left(), foot - 15.0), pos2(inner.right(), foot - 10.0));
            gradient(painter, track, colours, if at.is_some() { 1.0 } else { 0.3 });
            for (align, x, number) in [
                (Align2::LEFT_BOTTOM, track.left(), *from),
                (Align2::CENTER_BOTTOM, track.center().x, f64::midpoint(*from, *to)),
                (Align2::RIGHT_BOTTOM, track.right(), *to),
            ] {
                painter.text(
                    pos2(x, foot + 2.0),
                    align,
                    format!("{number:.digits$}"),
                    sans(8.5),
                    DIM,
                );
            }
            if let Some(at) = at {
                #[allow(clippy::cast_possible_truncation)]
                let along = ((at - from) / (to - from)).clamp(0.0, 1.0) as f32;
                let x = track.left() + track.width() * along;
                let mark = Rect::from_center_size(pos2(x, track.center().y), vec2(2.5, 12.0));
                painter.rect_filled(mark, CornerRadius::same(1), BRIGHT);
            }
        }
        Under::Line(label, text, colour) => {
            let label = painter.layout_no_wrap((*label).to_owned(), sans(10.5), MUTED);
            let x = inner.left() + label.size().x + 6.0;
            painter.galley(pos2(inner.left(), foot - label.size().y - 1.0), label, MUTED);
            let text = fitted(painter, text, mono(13.0), *colour, inner.right() - x);
            painter.galley(pos2(x, foot - text.size().y + 0.5), text, *colour);
        }
        Under::Nothing => {}
    }
}

/// Draws a tile's box and label, and returns the room for the rest, from the label down.
fn tile_frame(painter: &Painter, area: Rect, label: &str, word: Option<(&str, Color32)>) -> Rect {
    painter.rect_filled(area, ROUND, ROW);
    painter.rect_stroke(area, ROUND, Stroke::new(1.0, LINE), StrokeKind::Inside);
    let inner = area.shrink2(vec2(7.0, 6.0));
    let label = fitted(painter, label, sans(11.0), MUTED, inner.width());
    let used = label.size().x;
    if let Some((word, colour)) = word {
        let word = painter.layout_no_wrap(word.to_owned(), sans(9.5), colour);
        if used + word.size().x + 5.0 <= inner.width() {
            painter.galley(
                pos2(inner.right() - word.size().x, inner.top() + 1.0),
                word,
                colour,
            );
        }
    }
    painter.galley(inner.min, label, MUTED);
    inner
}

fn gradient(painter: &Painter, track: Rect, colours: &[(f32, Color32)], strength: f32) {
    let mut mesh = Mesh::default();
    for (i, &(at, colour)) in colours.iter().enumerate() {
        let x = track.left() + track.width() * at;
        let colour = colour.gamma_multiply(strength);
        mesh.colored_vertex(pos2(x, track.top()), colour);
        mesh.colored_vertex(pos2(x, track.bottom()), colour);
        if i > 0 {
            #[allow(clippy::cast_possible_truncation)]
            let n = i as u32 * 2;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    painter.add(mesh);
}

/// The right side: eight tiles, and under them the player's standing and their contract.
fn environment(ui: &mut Ui, rect: Rect, view: &View<'_>) {
    let frame = view.frame;
    let lit = blink(ui);
    let gap = 6.0;
    let tiles = rect.with_max_y(rect.top() + (rect.height() * 0.5).clamp(162.0, 230.0));
    let size = vec2((tiles.width() - gap * 3.0) / 4.0, (tiles.height() - gap) / 2.0);
    let area = |column: u8, row: u8| {
        let step = vec2(
            f32::from(column) * (size.x + gap),
            f32::from(row) * (size.y + gap),
        );
        Rect::from_min_size(tiles.min + step, size)
    };
    let painter = ui.painter_at(rect);
    for (i, t) in air_and_food(frame).iter().enumerate() {
        #[allow(clippy::cast_possible_truncation)]
        let i = i as u8;
        tile(&painter, area(i % 4, i / 4), t, lit);
    }
    atmosphere(&painter, area(3, 1), frame);

    let below = rect.with_min_y(tiles.bottom() + GAP);
    let split = below.left() + (below.width() * 0.44).round();
    standing(ui, below.with_max_x(split), frame);
    contract(ui, below.with_min_x(split + GAP + 2.0), view);
}

/// How full the player is: the game says nothing of limits, so the MFD's own are a quarter and a
/// tenth.
fn stomach<'a>(
    frame: &TelemetryStreamResponse,
    id: &str,
    label: &'a str,
    soon: &'a str,
    now: &'a str,
) -> Tile<'a> {
    let mut reading = reading(frame, id);
    let mut word = None;
    if let Some(r) = &mut reading {
        let left = r.fraction.unwrap_or(1.0);
        r.text = format!("{:.0}", left * 100.0);
        if left <= 0.1 {
            r.level = Level::Danger;
            word = Some((now, RED));
        } else if left <= 0.25 {
            r.level = Level::Warning;
            word = Some((soon, AMBER));
        }
    }
    let colour = reading.as_ref().map_or(FAINT, |r| fill(r.level));
    Tile {
        label,
        word,
        under: Under::Pips(reading.as_ref().and_then(|r| r.fraction), colour),
        reading,
        unit: "%",
    }
}

fn fill(level: Level) -> Color32 {
    if level == Level::Normal {
        CYAN
    } else {
        level_colour(level, true)
    }
}

fn air_and_food(frame: &TelemetryStreamResponse) -> [Tile<'_>; 7] {
    let oxygen = reading(frame, "oxygen");
    let body = reading(frame, "body_temp");
    let outside = reading(frame, "ext_temp");
    let number = |r: &Option<Reading>| r.as_ref().and_then(|r| r.number);
    let word = |r: &Option<Reading>, middle: f64, fine: Option<(&'static str, Color32)>| {
        let r = r.as_ref()?;
        if r.level == Level::Normal {
            return fine;
        }
        let word = if r.number? < middle { "COLD" } else { "HOT" };
        Some((word, level_colour(r.level, true)))
    };
    // The game sends atmospheres; the catalog makes hectopascals of them.
    let pressure = frame
        .actor
        .as_ref()
        .and_then(|a| a.vitals.as_ref())
        .map(|v| Reading {
            text: format!("{:.2}", v.pressure),
            number: Some(f64::from(v.pressure)),
            fraction: None,
            level: Level::Normal,
        });
    let radiation = reading(frame, "ambient_radiation");
    [
        Tile {
            label: "OXYGEN",
            word: oxygen
                .as_ref()
                .filter(|r| r.level != Level::Normal)
                .map(|r| ("LOW", level_colour(r.level, true))),
            under: Under::Pips(
                oxygen.as_ref().and_then(|r| r.fraction),
                oxygen.as_ref().map_or(FAINT, |r| fill(r.level)),
            ),
            reading: oxygen,
            unit: "%",
        },
        Tile {
            label: "BODY TEMP",
            word: word(&body, 36.8, Some(("NORMAL", ON))),
            under: Under::Scale {
                at: number(&body),
                from: 33.0,
                to: 41.0,
                colours: BODY_SCALE,
                digits: 0,
            },
            reading: body,
            unit: "°C",
        },
        stomach(frame, "thirst", "HYDRATION", "DRINK SOON", "DRINK"),
        stomach(frame, "hunger", "NUTRITION", "EAT SOON", "EAT"),
        Tile {
            label: "OUTSIDE",
            word: word(&outside, 10.0, None),
            under: Under::Scale {
                at: number(&outside),
                from: -80.0,
                to: 80.0,
                colours: OUTSIDE_SCALE,
                digits: 0,
            },
            reading: outside,
            unit: "°C",
        },
        Tile {
            label: "PRESSURE",
            word: None,
            under: Under::Scale {
                at: number(&pressure),
                from: 0.0,
                to: 2.0,
                colours: PRESSURE_SCALE,
                digits: 0,
            },
            reading: pressure,
            unit: "ATM",
        },
        Tile {
            label: "GRAVITY",
            word: None,
            under: match &radiation {
                Some(r) => Under::Line("RAD", r.text.clone(), level_colour(r.level, true)),
                None => Under::Nothing,
            },
            reading: reading(frame, "gravity"),
            unit: "G",
        },
    ]
}

fn atmosphere(painter: &Painter, area: Rect, frame: &TelemetryStreamResponse) {
    let inner = tile_frame(painter, area, "ATMOSPHERE", None);
    let breathable = frame
        .actor
        .as_ref()
        .and_then(|a| a.environment.as_ref())
        .map(|e| e.breathable_atmosphere);
    let (word, advice, colour) = match breathable {
        Some(true) => ("BREATHABLE", "HELMET OPTIONAL", ON),
        Some(false) => ("NOT BREATHABLE", "KEEP HELMET ON", AMBER),
        None => ("—", "", FAINT),
    };
    // Two lines for the two words, each as large as the longer one allows.
    let longest = painter
        .layout_no_wrap("BREATHABLE".to_owned(), sans(16.0), colour)
        .size()
        .x;
    let size = (16.0 * inner.width() / longest).min(16.0);
    let word = paragraph(painter, word, sans(size), colour, inner.width() + 1.0, 2);
    let advice = fitted(painter, advice, sans(10.5), MUTED, inner.width());
    let (top, foot) = (inner.top() + 15.0, inner.bottom() - advice.size().y - 1.0);
    let y = f32::midpoint(top, foot) - word.size().y / 2.0;
    painter.galley(pos2(inner.left(), y.max(top - 1.0)), word, colour);
    painter.galley(pos2(inner.left(), foot), advice, MUTED);
}

fn standing(ui: &mut Ui, rect: Rect, frame: &TelemetryStreamResponse) {
    let rect = heading(ui, rect, "STATUS", None);
    let place = state(frame).and_then(|s| s.location.as_ref());
    let doing = state(frame).map_or(("—".to_owned(), FAINT), |s| {
        let seated = s.locomotion == ActorLocomotionState::Seated as i32;
        let doing = read::text(frame, "locomotion").replace('_', " ");
        let role = read::text(frame, "crew_role");
        if seated && role.chars().any(char::is_alphabetic) {
            (role, BRIGHT)
        } else {
            (doing, BRIGHT)
        }
    });
    let zone = match place.map(|l| l.armistice_zone) {
        Some(true) => ("ARMISTICE".to_owned(), ON),
        Some(false) => ("OPEN".to_owned(), BRIGHT),
        None => ("—".to_owned(), FAINT),
    };
    let law = place
        .and_then(|l| l.jurisdiction.as_ref())
        .map_or(("NONE".to_owned(), DIM), |j| {
            (j.display_name.to_uppercase(), BRIGHT)
        });
    let crime = state(frame).map_or(("—".to_owned(), FAINT), |s| {
        let colour = match s.crime_stat {
            0 => BRIGHT,
            1 | 2 => AMBER,
            _ => RED,
        };
        (s.crime_stat.to_string(), colour)
    });
    let drunk = reading(frame, "intoxication").map_or(("—".to_owned(), FAINT), |r| {
        let level = frame
            .actor
            .as_ref()
            .and_then(|a| a.vitals.as_ref())
            .map_or(0, |v| v.intoxication_level);
        let colour = match level {
            i32::MIN..=0 => BRIGHT,
            1 | 2 => AMBER,
            _ => RED,
        };
        (r.text, colour)
    });
    // The game's 0 means that it doesn't know.
    let money = match state(frame).map_or(0, |s| s.uec_balance) {
        0 => ("—".to_owned(), FAINT),
        auec => (format!("{} aUEC", thousands(auec)), BRIGHT),
    };
    let rows = [
        ("STATE", doing),
        ("ZONE", zone),
        ("JURISDICTION", law),
        ("CRIMESTAT", crime),
        ("INTOXICATION", drunk),
        ("BALANCE", money),
    ];
    let painter = ui.painter_at(rect);
    #[allow(clippy::cast_precision_loss)]
    let height = (rect.height() / rows.len() as f32).min(27.0);
    let mut top = rect.top();
    for (label, (text, colour)) in rows {
        let row = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), height));
        top += height;
        painter.line_segment([row.left_bottom(), row.right_bottom()], Stroke::new(1.0, FAINT));
        let label = painter.layout_no_wrap(label.to_owned(), sans(11.5), MUTED);
        let room = row.width() - label.size().x - 14.0;
        let text = fitted(&painter, &text, mono(12.5), colour, room);
        let middle = |height: f32| row.center().y - height / 2.0;
        painter.galley(pos2(row.left() + 2.0, middle(label.size().y)), label, MUTED);
        painter.galley(
            pos2(row.right() - text.size().x - 2.0, middle(text.size().y)),
            text,
            colour,
        );
    }
}

fn thousands(number: i64) -> String {
    let digits = number.unsigned_abs().to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    if number < 0 { format!("-{text}") } else { text }
}

fn contract(ui: &mut Ui, rect: Rect, view: &View<'_>) {
    let details = view.contract.and_then(|c| c.details.as_deref());
    // In a narrow window the heading needs all the room.
    let left = details
        .filter(|_| rect.width() > 230.0)
        .and_then(|d| time_left(view.frame, d));
    let left = left.map(|(text, seconds)| {
        let colour = if seconds < 300 { AMBER } else { MUTED };
        (format!("{text} LEFT"), colour)
    });
    let rect = heading(
        ui,
        rect,
        "TRACKED CONTRACT",
        left.as_ref().map(|(text, colour)| (text.as_str(), *colour)),
    );
    let painter = ui.painter_at(rect);
    let Some(details) = details else {
        let text = if view.contract.is_some() {
            "Waiting for the contract details…"
        } else {
            "No tracked contract"
        };
        painter.text(
            rect.left_top() + vec2(0.0, 4.0),
            Align2::LEFT_TOP,
            text,
            sans(14.0),
            DIM,
        );
        return;
    };
    let room = rect.width();
    let foot = rect.bottom() - 9.0;
    let track = Rect::from_min_max(pos2(rect.left(), foot), pos2(rect.right(), foot + 8.0));
    let (done, total) = (details.objectives_completed, details.objectives_total);
    let count = if view.contract.is_some_and(TrackedContract::pending) {
        "UPDATING…".to_owned()
    } else {
        format!("{done} OF {total} OBJECTIVES DONE")
    };
    let count = fitted(&painter, &count, sans(11.5), MUTED, room);
    let count_top = foot - count.size().y - 5.0;
    painter.galley(pos2(rect.left(), count_top), count, MUTED);
    let fraction = (total > 0).then(|| f64::from(done) / f64::from(total));
    pips_of(&painter, track, 12.0, fraction, CYAN);

    let above = painter.with_clip_rect(rect.with_max_y(count_top));
    let mut y = rect.top() + 2.0;
    let mut say = |text: &str, size: f32, colour: Color32, rows: usize, space: f32| {
        if !text.is_empty() {
            let text = paragraph(&above, text, sans(size), colour, room, rows);
            let height = text.size().y;
            above.galley(pos2(rect.left(), y), text, colour);
            y += height + space;
        }
    };
    say(&details.title, 16.0, BRIGHT, 2, 2.0);
    say(&details.giver_name.to_uppercase(), 11.0, MUTED, 1, 8.0);
    if let Some(objective) = &details.current_objective {
        say(&format!("› {}", objective.text), 14.0, CYAN, 3, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use eframe::egui::{Context, RawInput, Vec2};

    #[test]
    fn numbers_and_units_come_apart() {
        assert_eq!(unit("36.9 °C"), ("36.9", "°C"));
        assert_eq!(unit("-15.2°C"), ("-15.2", "°C"));
        assert_eq!(unit("98%"), ("98", "%"));
        assert_eq!(unit("0.02"), ("0.02", ""));
        assert_eq!(thousands(1_284_650), "1,284,650");
        assert_eq!(thousands(-999), "-999");
        assert_eq!(thousands(0), "0");
    }

    #[test]
    fn a_heartbeat_peaks_once_a_beat() {
        let trace: Vec<f32> = (0..200).map(|i| pulse(f64::from(i) / 100.0)).collect();
        let peaks = trace
            .windows(3)
            .filter(|w| w[1] > 0.8 && w[1] >= w[0] && w[1] > w[2])
            .count();
        assert_eq!(peaks, 2);
        assert!((pulse(0.3) - pulse(7.3)).abs() < 0.001);
    }

    #[test]
    fn only_a_lowered_maximum_means_an_injury() {
        let mut frame = demo::frame_at(3.0, 1);
        assert!(!lowered(&frame));
        let vitals = frame
            .actor
            .as_mut()
            .and_then(|a| a.vitals.as_mut())
            .expect("vitals");
        let health = vitals.health.as_mut().expect("health");
        health.current = 40.0;
        assert!(!lowered(&frame), "wounded is not injured");
        let vitals = frame
            .actor
            .as_mut()
            .and_then(|a| a.vitals.as_mut())
            .expect("vitals");
        vitals.health.as_mut().expect("health").max = 90.0;
        assert!(lowered(&frame));
        assert!(!lowered(&TelemetryStreamResponse::default()));
    }

    /// Draws the page in every state and in windows from the smallest to very wide ones.
    #[test]
    fn the_page_draws_in_any_window() {
        let ctx = Context::default();
        let mut hurt = Status {
            channel: Some("LIVE".to_owned()),
            ..Status::default()
        };
        for (i, part) in Part::ALL.into_iter().enumerate() {
            hurt.body.injure(part, u8::try_from(i % 3 + 1).expect("small"));
        }
        let none = Status::default();
        let actions = crate::control::tests::offered();
        for size in [
            vec2(300.0, 200.0),
            vec2(636.0, 300.0),
            vec2(948.0, 385.0),
            vec2(2000.0, 500.0),
        ] {
            for frame in [
                demo::frame_at(3.0, 1),
                demo::frame_at(90.0, 1),
                demo::frame_at(180.0, 1),
                TelemetryStreamResponse::default(),
            ] {
                for (log, open) in [(&hurt, false), (&none, false), (&hurt, true)] {
                    let mut foot = Foot::default();
                    foot.wheel.open = open;
                    let game = Game {
                        frame: &frame,
                        actions: &actions,
                        stale: false,
                    };
                    let view = View {
                        frame: &frame,
                        contract: None,
                        log,
                        log_off: false,
                        stale: false,
                    };
                    let input = RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size + Vec2::splat(16.0))),
                        ..RawInput::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        let press = foot.page(ui, &view, &game, &Desk::default(), Instant::now());
                        assert!(press.is_none());
                    });
                    assert!(!output.shapes.is_empty());
                    output.textures_delta.clear();
                }
            }
        }
    }
}
