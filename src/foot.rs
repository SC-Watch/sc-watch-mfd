//! The PLT page: the player's body with its injuries and gear on the left, or the emote wheel, and
//! on the right what keeps them alive, where they stand and the tracked contract. It fills the
//! room it gets, whatever its shape.

use std::time::Instant;

use eframe::egui::{
    Align2, Color32, Painter, Pos2, Rect, Role, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo,
    pos2, vec2,
};
use sc_telemetry_client::TrackedContract;
use sc_telemetry_proto::v1::{ActorLocomotionState, ActorState, TelemetryStreamResponse};

use crate::buttons::Hand;
use crate::control::{Desk, Game, Press};
use crate::emotes;
use crate::figure::{Figure, Look};
use crate::gamelog::{Body, CARDS, Card, Part, Status};
use crate::pages::time_left;
use crate::read::{self, Level, Reading, reading};
use crate::theme::{
    AMBER, BRIGHT, CYAN, DIM, FAINT, LINE, MUTED, ON, PANEL, RED, ROUND, ROW, STRIP, TEAL, mono, sans,
};
use crate::tiles::{self, Tile, Under, arc, fill, heading, thousands, tile, tile_frame, value};
use crate::wheel::Wheel;
use crate::widgets::{blink, fitted, level_colour, paragraph, pips_of};

/// The page's height where the window leaves it less: then it scrolls.
const LEAST: f32 = 330.0;
const GAP: f32 = 10.0;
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
    /// The player wants to see more of the contract they track. The app takes it.
    pub contract: bool,
}

impl Foot {
    /// Draws the page. Returns the emote the player pressed, if any.
    pub fn page(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        game: &Game<'_>,
        desk: &mut Desk,
        hand: &mut Hand,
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
                self.contract |= environment(ui, right, view);
                if self.wheel.open {
                    let body = heading(ui, left, "EMOTES", None);
                    let groups: Vec<_> = emotes::GROUPS.iter().collect();
                    self.wheel.draw(ui, body, &groups, game, desk, hand, now)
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
    let arc = |from: f32, to: f32, colour: Color32| arc(painter, centre, radius, width, (from, to), colour);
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

/// The right side: eight tiles, and under them the player's standing and their contract.
/// Returns whether the tracked contract was touched.
fn environment(ui: &mut Ui, rect: Rect, view: &View<'_>) -> bool {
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
    contract(ui, below.with_min_x(split + GAP + 2.0), view)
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
        tiles::row(&painter, row, (label, MUTED), (&text, colour));
    }
}

/// The contract the player tracks, a key to all there is on it. Returns whether it was touched.
fn contract(ui: &mut Ui, rect: Rect, view: &View<'_>) -> bool {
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
        return false;
    };
    let response = ui.interact(rect, ui.scope_id().with("contract"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "MISSIONS"));
    if response.is_pointer_button_down_on() {
        painter.rect_filled(rect, ROUND, TEAL);
    }
    let room = rect.width();
    let foot = rect.bottom() - 9.0;
    let track = Rect::from_min_max(pos2(rect.left(), foot), pos2(rect.right(), foot + 8.0));
    let (done, total) = (details.objectives_completed, details.objectives_total);
    let count = if view.contract.is_some_and(TrackedContract::pending) {
        "UPDATING…".to_owned()
    } else {
        format!("{done} OF {total} OBJECTIVES DONE")
    };
    let open = if room > 200.0 { "WHAT IT GIVES  >" } else { ">" };
    let colour = if response.hovered() { BRIGHT } else { CYAN };
    let open = painter.layout_no_wrap(open.to_owned(), sans(11.5), colour);
    let count = fitted(&painter, &count, sans(11.5), MUTED, room - open.size().x - 8.0);
    let count_top = foot - count.size().y - 5.0;
    painter.galley(pos2(rect.right() - open.size().x, count_top), open, colour);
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
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use eframe::egui::{Context, RawInput, Vec2};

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
                    if open {
                        foot.wheel.open(emotes::GROUPS[0].name);
                    }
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
                        let press = {
                            let (desk, hand) = (&mut Desk::default(), &mut Hand::default());
                            foot.page(ui, &view, &game, desk, hand, Instant::now())
                        };
                        assert!(press.is_none());
                    });
                    assert!(!output.shapes.is_empty());
                    output.textures_delta.clear();
                }
            }
        }
    }
}
