//! The SHIP page: the ship as a hologram in its shields on the left, or the wheel with all its
//! controls, and on the right how it flies, its power, its weapons and where it is going. It fills
//! the room it gets, whatever its shape.

use std::time::Instant;

use eframe::egui::{
    Align2, Color32, Mesh, Painter, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder,
    emath::GuiRounding, pos2, vec2,
};
use sc_telemetry_proto::v1::{
    QuantumTravelState, TelemetryStreamResponse, VehicleFlightInstruments, VehicleMasterMode, VehicleType,
};

use crate::alert::{self, Light};
use crate::buttons::{Hand, Touch, look};
use crate::control::{Control, Desk, Game, Press, Reading as Stands, Reads, ship};
use crate::controls::{self, ENGINES, POWER, SHIELDS, WEAPONS};
use crate::deck::{SETTLES, Situation};
use crate::hangar::Hangar;
use crate::holo::{self, Camera, Point};
use crate::read::{self, Level, Reading, Switch, reading};
use crate::theme::{
    AMBER, BRIGHT, CYAN, DIM, FAINT, GREY, LINE, MUTED, OFF, ON, ON_TRACK, PANEL, RED, ROUND, ROW, STRIP,
    TEAL, mono, sans,
};
use crate::tiles::{Tile, Under, arc, fill, heading, row, thousands, tile, tile_frame};
use crate::wheel::Wheel;
use crate::widgets::{Row, blink, fitted, level_colour, pips_of, shrunk, spaced};

/// The page's height where the window leaves it less: then it scrolls.
const LEAST: f32 = 375.0;
const GAP: f32 = 6.0;
/// How much of the width the ship takes.
const LEFT: f32 = 0.385;

/// The power cards: the control, and the warning light that tells how the system does.
static CARDS: [(Control, &str); 4] = [
    (POWER, "PWR"),
    (ENGINES, "THR"),
    (WEAPONS, "WPN"),
    (SHIELDS, "SHLD"),
];

/// The systems the player can't switch, with their fields.
const SYSTEMS: [(&str, &str); 5] = [
    ("COOLERS", "pwr_coolers"),
    ("LIFE SUPPORT", "pwr_life_support"),
    ("GRAVITY", "pwr_gravity_gen"),
    ("SENSORS", "pwr_sensors"),
    ("EMITTERS", "pwr_shield_emitters"),
];

/// The most speed seen of a ship in a master mode. The game doesn't tell what it can do.
struct Top {
    class: String,
    mode: i32,
    /// In m/s.
    speed: f32,
}

pub struct Cockpit {
    pub wheel: Wheel,
    hangar: Hangar,
    tops: Vec<Top>,
    /// When the page was last drawn, and since when it has been on the screen.
    drawn: Option<(Instant, Instant)>,
}

impl Cockpit {
    pub fn new(hangar: Hangar) -> Self {
        Self {
            wheel: Wheel::default(),
            hangar,
            tops: Vec::new(),
            drawn: None,
        }
    }

    /// A line on the player's ship models for the SYS page.
    pub fn models(&self) -> String {
        self.hangar.line()
    }

    /// Remembers the most speed there was. Call it for every frame, whichever page is shown.
    pub fn follow(&mut self, frame: &TelemetryStreamResponse) {
        let Some((class, mode)) = flown(frame) else { return };
        let speed = instruments(frame).map_or(0.0, |i| i.speed);
        if !speed.is_finite() || travelling(frame) {
            return;
        }
        match self.tops.iter_mut().find(|t| t.class == class && t.mode == mode) {
            Some(top) => top.speed = top.speed.max(speed),
            None => self.tops.push(Top {
                class: class.to_owned(),
                mode,
                speed,
            }),
        }
    }

    fn top(&self, frame: &TelemetryStreamResponse) -> Option<f32> {
        let (class, mode) = flown(frame).filter(|_| !travelling(frame))?;
        let top = self.tops.iter().find(|t| t.class == class && t.mode == mode)?;
        // A ship that hasn't moved has none.
        (top.speed >= 1.0).then_some(top.speed)
    }

    /// Draws the page. Returns what the player pressed on the wheel or the power cards, if
    /// anything.
    pub fn page(
        &mut self,
        ui: &mut Ui,
        situation: Situation,
        game: &Game<'_>,
        desk: &mut Desk,
        hand: &mut Hand,
        now: Instant,
    ) -> Option<Press> {
        let since = match self.drawn {
            Some((last, since)) if now.saturating_duration_since(last) < SETTLES => since,
            _ => now,
        };
        self.drawn = Some((now, since));
        let settled = now.saturating_duration_since(since) >= SETTLES;

        let room = ui.available_rect_before_wrap();
        let split = room.left() + (room.width() * LEFT).round();
        let right = split + 12.0;
        let mut pressed = None;
        // The wheel stays whole where the rest has to scroll.
        let open = self.wheel.open;
        let scrolled = if open {
            let name = read::text(game.frame, "veh_name").to_uppercase();
            let body = heading(ui, room.with_max_x(split), "ALL CONTROLS", Some((&name, CYAN)));
            let groups = controls::groups(situation);
            pressed = self.wheel.draw(ui, body, &groups, game, desk, hand, now);
            room.with_min_x(right)
        } else {
            room
        };
        ui.scope_builder(UiBuilder::new().max_rect(scrolled), |ui| {
            ScrollArea::vertical()
                .id_salt("ship")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let size = vec2(ui.available_width(), ui.available_height().max(LEAST));
                    let (room, _) = ui.allocate_exact_size(size, Sense::hover());
                    if !open {
                        self.vehicle(ui, room.with_max_x(split), game.frame);
                    }
                    let right = room.with_min_x(right);
                    let height = (right.height() * 0.4).clamp(150.0, 240.0).round();
                    let tiles = right.with_max_y(right.top() + height);
                    self.flight(ui, tiles, game.frame);
                    let cards = (right.height() * 0.155).clamp(58.0, 90.0).round();
                    let power = Rect::from_min_size(
                        pos2(right.left(), tiles.bottom() + 8.0),
                        vec2(right.width(), 25.0 + cards + 20.0),
                    );
                    let press = systems(ui, power, game, desk, hand, settled, now);
                    pressed = press.or(pressed);
                    let below = right.with_min_y(power.bottom() + 6.0);
                    let middle = below.center().x;
                    weapons(ui, below.with_max_x(middle - 6.0), game.frame);
                    travel(ui, below.with_min_x(middle + 6.0), game.frame);
                });
        });
        pressed
    }

    /// The left side: the ship, and what keeps it and the player whole.
    fn vehicle(&mut self, ui: &mut Ui, rect: Rect, frame: &TelemetryStreamResponse) {
        let rect = heading(ui, rect, "ACTIVE VEHICLE", None);
        let painter = ui.painter_at(rect);
        let head = Rect::from_min_size(rect.min + vec2(0.0, 1.0), vec2(rect.width(), 19.0));
        chips(&painter, head, frame);

        let bars = (rect.height() * 0.22).clamp(78.0, 110.0);
        let bars = rect.with_min_y(rect.bottom() - bars);
        let name = Rect::from_min_max(
            pos2(rect.left(), bars.top() - 45.0),
            pos2(rect.right(), bars.top()),
        );
        let hologram = Rect::from_min_max(pos2(rect.left(), head.bottom()), name.right_top());
        self.hologram(ui, &painter, hologram, frame);

        let text = |id| reading(frame, id).map(|r| r.text.to_uppercase());
        let title = text("veh_name").unwrap_or_else(|| "—".to_owned());
        let title = fitted(&painter, &title, sans(21.0), BRIGHT, name.width());
        let foot = name.top() + title.size().y;
        painter.galley(name.min, title, BRIGHT);
        if let Some(maker) = text("veh_manufacturer") {
            let maker = spaced(&painter, &maker, sans(11.0), CYAN, 1.0);
            painter.galley(pos2(name.left(), foot - 1.0), maker, CYAN);
        }
        stores(&painter, bars, frame, blink(ui));
    }

    /// The ship in the ring of its shields.
    fn hologram(&mut self, ui: &Ui, painter: &Painter, area: Rect, frame: &TelemetryStreamResponse) {
        // A picture that sits between the screen's pixels would blur.
        let area = area.round_to_pixels(ui.pixels_per_point());
        let Some(state) = ship(frame) else {
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                "NO VEHICLE",
                sans(16.0),
                DIM,
            );
            return;
        };
        let inside = Camera {
            centre: pos2(area.width() * 0.5, area.height() * 0.42),
            scale: (area.width() / 6.4).min(area.height() / 3.85),
        };
        let camera = Camera {
            centre: area.min + inside.centre.to_vec2(),
            ..inside
        };
        floor(painter, &camera);
        let faces = Shields::of(frame);
        faces.draw(painter, &camera, true);
        let kind = VehicleType::try_from(state.r#type).unwrap_or(VehicleType::Unspecified);
        let picture = self
            .hangar
            .picture(ui.ctx(), &state.class_name, kind, area.size(), inside);
        if let Some(picture) = picture {
            let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            let colour = strength(state.health.unwrap_or(1.0));
            painter.image(picture.id(), area, whole, colour);
        }
        faces.draw(painter, &camera, false);
        faces.labels(painter, &camera, area);
    }

    /// The tiles at the upper right.
    fn flight(&self, ui: &Ui, rect: Rect, frame: &TelemetryStreamResponse) {
        let lit = blink(ui);
        let painter = ui.painter_at(rect);
        let (first, last) = ((rect.width() * 0.35).round(), (rect.width() * 0.235).round());
        let middle = (rect.width() - first - last - 3.0 * GAP) / 2.0;
        let height = (rect.height() - GAP) / 2.0;
        self.velocity(
            &painter,
            rect.with_max_x(rect.left() + first),
            frame,
            level_colour(Level::Critical, lit),
        );
        let area = |x: f32, width: f32, row: f32| {
            Rect::from_min_size(
                pos2(rect.left() + x, rect.top() + row * (height + GAP)),
                vec2(width, height),
            )
        };
        let (x2, x3) = (first + GAP, first + middle + 2.0 * GAP);
        let [altitude, climb, course, load, hydrogen, quantum] = tiles(frame);
        for (area, t) in [
            (area(x2, middle, 0.0), altitude),
            (area(x2, middle, 1.0), climb),
            (area(x3, middle, 0.0), course),
            (area(x3, middle, 1.0), load),
            (area(rect.width() - last, last, 0.0), hydrogen),
            (area(rect.width() - last, last, 1.0), quantum),
        ] {
            tile(&painter, area, &t, lit);
        }
    }

    fn velocity(&self, painter: &Painter, area: Rect, frame: &TelemetryStreamResponse, flash: Color32) {
        let inner = tile_frame(painter, area, "VELOCITY", None);
        let speed = instruments(frame).map(|i| i.speed).filter(|s| s.is_finite());
        let (number, unit) = speed.map_or(("—".to_owned(), "km/h"), velocity);
        let mut room = inner.width();
        if let Some(top) = self.top(frame) {
            let across = (inner.width() * 0.38).min(inner.height() * 0.5).min(96.0);
            let radius = across / 2.0;
            let centre = pos2(inner.right() - radius, inner.top() + radius);
            dial(painter, centre, radius, speed.unwrap_or(0.0), top);
            room -= across + 5.0;
        }
        let colour = if speed.is_some() { BRIGHT } else { FAINT };
        let size = (inner.height() * 0.42).min(76.0);
        let number = shrunk(painter, &number, mono(size), colour, room);
        let base = inner.top() + inner.height() * 0.6;
        let end = inner.left() + number.size().x;
        painter.galley(
            pos2(inner.left() - 2.0, base - number.size().y * 0.8),
            number,
            colour,
        );
        let unit = painter.layout_no_wrap(unit.to_owned(), sans(16.0), MUTED);
        let x = (end + 6.0).min(inner.right() - unit.size().x);
        painter.galley(pos2(x, base - unit.size().y * 0.8), unit, MUTED);

        let boost = reading(frame, "boost_reserves");
        let is = |id| read::state(frame, id) == Some(Switch::On);
        let (word, colour) = match boost {
            None => ("—", FAINT),
            Some(_) if is("boost_critical") => ("LOW", flash),
            Some(_) if is("boost_engaged") => ("BOOSTING", CYAN),
            Some(_) => ("READY", BRIGHT),
        };
        let bar = if is("boost_critical") { RED } else { CYAN };
        let track = Rect::from_min_max(
            pos2(inner.left(), inner.bottom() - 10.0),
            pos2(inner.right(), inner.bottom() - 2.0),
        );
        pips_of(painter, track, 7.5, boost.as_ref().and_then(|b| b.fraction), bar);
        let y = track.top() - 10.0;
        let label = painter.text(
            pos2(inner.left(), y),
            Align2::LEFT_CENTER,
            "BOOST",
            sans(11.0),
            MUTED,
        );
        let much = boost.and_then(|b| b.fraction);
        let much = much.map_or("—".to_owned(), |b| format!("{:.0}%", b * 100.0));
        painter.text(
            pos2(label.right() + 5.0, y),
            Align2::LEFT_CENTER,
            much,
            mono(12.5),
            BRIGHT,
        );
        painter.text(
            pos2(inner.right(), y),
            Align2::RIGHT_CENTER,
            word,
            mono(12.5),
            colour,
        );
    }
}

fn instruments(frame: &TelemetryStreamResponse) -> Option<&VehicleFlightInstruments> {
    ship(frame)?.flight.as_ref()?.instruments.as_ref()
}

/// The ship and its master mode.
fn flown(frame: &TelemetryStreamResponse) -> Option<(&str, i32)> {
    let ship = ship(frame)?;
    Some((&ship.class_name, ship.master_mode.as_ref().map_or(0, |m| m.mode)))
}

fn quantum(frame: &TelemetryStreamResponse) -> Option<QuantumTravelState> {
    QuantumTravelState::try_from(ship(frame)?.quantum_travel.as_ref()?.state).ok()
}

fn travelling(frame: &TelemetryStreamResponse) -> bool {
    quantum(frame) == Some(QuantumTravelState::Traveling)
}

/// The master mode, as short as pilots say it.
pub fn mode(frame: &TelemetryStreamResponse) -> &'static str {
    let mode = ship(frame).and_then(|s| s.master_mode.as_ref()).map(|m| m.mode);
    match mode.map(VehicleMasterMode::try_from) {
        Some(Ok(VehicleMasterMode::Scm)) => "SCM",
        Some(Ok(VehicleMasterMode::Navigation)) => "NAV",
        _ => "—",
    }
}

/// A speed as the game's own screens show it, in km/h, or in km/s in quantum travel.
fn velocity(speed: f32) -> (String, &'static str) {
    let hourly = f64::from(speed) * 3.6;
    #[allow(clippy::cast_possible_truncation)]
    let whole = |x: f64| thousands(x.round() as i64);
    if hourly.abs() < 100_000.0 {
        (whole(hourly), "km/h")
    } else {
        (whole(f64::from(speed) / 1000.0), "km/s")
    }
}

/// How the speed compares with the most there has been.
fn dial(painter: &Painter, centre: Pos2, radius: f32, speed: f32, top: f32) {
    const FROM: f32 = -0.375;
    let whole = 0.75;
    let part = if top > 0.0 {
        (speed / top).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let width = (radius * 0.14).max(3.0);
    let ring = radius - width / 2.0;
    arc(painter, centre, ring, width, (FROM, FROM + whole), STRIP);
    arc(painter, centre, ring, width, (FROM, FROM + whole * part), CYAN);
    for i in 0..=10_u8 {
        let angle = (FROM + whole * f32::from(i) / 10.0) * std::f32::consts::TAU;
        let out = vec2(angle.sin(), -angle.cos());
        painter.line_segment(
            [centre + out * (radius * 0.76), centre + out * (radius * 0.82)],
            Stroke::new(1.0, MUTED),
        );
    }
    let (number, _) = velocity(top);
    let room = radius * 1.3;
    let number = shrunk(painter, &number, mono(radius * 0.4), BRIGHT, room);
    painter.galley(centre - number.size() / 2.0, number, BRIGHT);
    for (text, y) in [("TOP", -0.38), ("SO FAR", 0.38)] {
        painter.text(
            centre + vec2(0.0, radius * y),
            Align2::CENTER_CENTER,
            text,
            sans((radius * 0.23).max(7.5)),
            MUTED,
        );
    }
}

/// The six tiles beside the speed.
fn tiles(frame: &TelemetryStreamResponse) -> [Tile<'static>; 6] {
    let plain = |text: String, number: f64| Reading {
        text,
        number: Some(number),
        fraction: None,
        level: Level::Normal,
    };
    let number = |id| reading(frame, id).and_then(|r| r.number);
    #[allow(clippy::cast_possible_truncation)]
    let metres = |m: f64| thousands(m.round() as i64);
    // The height over the ground means nothing where the game sends no altitude: in space.
    let altitude = number("alt");
    let ground = altitude.and_then(|_| number("radar_alt"));
    let climb = number("vsi").filter(|_| altitude.is_some());
    let course = number("heading").map(|h| h.rem_euclid(360.0));
    let bar = |id| {
        let reading = reading(frame, id);
        let colour = reading.as_ref().map_or(FAINT, |r| fill(r.level));
        (
            Under::Pips(reading.as_ref().and_then(|r| r.fraction), colour),
            reading,
        )
    };
    let (hydrogen_bar, hydrogen) = bar("h2_fuel");
    let (quantum_bar, quantum_fuel) = bar("qt_fuel");
    [
        Tile {
            label: "ALTITUDE",
            word: ship(frame)
                .filter(|_| altitude.is_none())
                .map(|_| ("SPACE", MUTED)),
            reading: altitude.map(|a| plain(metres(a), a)),
            unit: "m",
            under: ground.map_or(Under::Nothing, |g| {
                Under::Line("GROUND", format!("{} m", metres(g)), BRIGHT)
            }),
        },
        Tile {
            label: "VERTICAL SPEED",
            word: None,
            reading: climb.map(|c| {
                let text = if c.abs() < 0.05 {
                    "0.0".to_owned()
                } else {
                    format!("{c:+.1}").replace('-', "−")
                };
                plain(text, c)
            }),
            unit: "m/s",
            under: match climb {
                None => Under::Nothing,
                Some(c) if c >= 1.0 => Under::Line("CLIMBING", String::new(), MUTED),
                Some(c) if c <= -1.0 => Under::Line("DESCENDING", String::new(), MUTED),
                Some(_) => Under::Line("LEVEL", String::new(), MUTED),
            },
        },
        Tile {
            label: "HEADING",
            word: None,
            reading: course.map(|h| plain(format!("{:03.0}", h.round().rem_euclid(360.0)), h)),
            unit: "°",
            under: Under::Tape(course),
        },
        Tile {
            label: "G-LOAD",
            word: None,
            reading: reading(frame, "g_current"),
            unit: "G",
            under: reading(frame, "g_max").map_or(Under::Nothing, |r| Under::Line("PEAK", r.text, BRIGHT)),
        },
        Tile {
            label: "HYDROGEN",
            word: None,
            reading: hydrogen,
            unit: "%",
            under: hydrogen_bar,
        },
        Tile {
            label: "QUANTUM",
            word: drive(frame).filter(|(word, _)| *word != "READY"),
            reading: quantum_fuel,
            unit: "%",
            under: quantum_bar,
        },
    ]
}

/// The quantum drive in a word.
fn drive(frame: &TelemetryStreamResponse) -> Option<(&'static str, Color32)> {
    Some(match quantum(frame)? {
        QuantumTravelState::Unspecified => return None,
        QuantumTravelState::Off => ("OFF", GREY),
        QuantumTravelState::Idle => ("READY", BRIGHT),
        QuantumTravelState::Aligning => ("ALIGNING", CYAN),
        QuantumTravelState::Traveling => ("TRAVELING", CYAN),
        QuantumTravelState::Cooldown => ("COOLING", AMBER),
    })
}

/// The colour of a shield or a hull at a strength from 0 to 1.
fn strength(left: f32) -> Color32 {
    if left < 0.25 {
        RED
    } else if left < 0.5 {
        AMBER
    } else {
        CYAN
    }
}

/// How the ship is set, in a row of boxes.
fn chips(painter: &Painter, area: Rect, frame: &TelemetryStreamResponse) {
    let mut chips: Vec<(&str, Color32, bool)> = Vec::new();
    let state = ship(frame);
    let moving = instruments(frame).is_some_and(|i| i.speed > 60.0);
    let landed = state
        .and_then(|s| s.flight.as_ref()?.state.as_ref())
        .is_none_or(|f| f.is_landed);
    if let Some(master) = state.and_then(|s| s.master_mode.as_ref()) {
        chips.push((mode(frame), if master.spooled { CYAN } else { AMBER }, true));
    }
    match Reads::Field("ifcs_coupled").read(frame) {
        Some(Stands::On) => chips.push(("COUPLED", CYAN, false)),
        Some(Stands::Off) => chips.push(("DECOUPLED", AMBER, false)),
        _ => {}
    }
    let locked = Reads::Locks.read(frame);
    match Reads::Doors.read(frame) {
        Some(Stands::On) => chips.push(("DOORS OPEN", if landed { CYAN } else { AMBER }, false)),
        Some(_) if locked == Some(Stands::On) => chips.push(("DOORS LOCKED", CYAN, false)),
        Some(_) => chips.push(("DOORS CLOSED", CYAN, false)),
        None => {}
    }
    match Reads::Gear.read(frame) {
        // At speed it is likely forgotten.
        Some(Stands::On) => chips.push(("GEAR DOWN", if moving { AMBER } else { CYAN }, false)),
        Some(Stands::Off) => chips.push(("GEAR UP", CYAN, false)),
        Some(Stands::Moving(_)) => chips.push(("GEAR MOVING", AMBER, false)),
        _ => {}
    }
    let (pad, gap) = (6.5, 5.0);
    let wide = |size: f32| -> f32 {
        let text = |t: &str| painter.layout_no_wrap(t.to_owned(), sans(size), CYAN).size().x;
        chips.iter().map(|(t, ..)| text(t) + pad * 2.0 + gap).sum::<f32>() - gap
    };
    let mut size = 10.5;
    while size > 7.5 && wide(size) > area.width() {
        size -= 0.25;
    }
    let mut x = area.left();
    for (text, colour, filled) in chips {
        let text = painter.layout_no_wrap(text.to_owned(), sans(size), colour);
        let chip = Rect::from_min_size(
            pos2(x, area.top()),
            vec2(text.size().x + pad * 2.0, area.height()),
        );
        if chip.right() > area.right() + 0.5 {
            break;
        }
        let (fill, line) = if filled {
            (STRIP, colour)
        } else {
            (Color32::TRANSPARENT, colour.gamma_multiply(0.55))
        };
        painter.rect_filled(chip, ROUND, fill);
        painter.rect_stroke(chip, ROUND, Stroke::new(1.0, line), StrokeKind::Inside);
        painter.galley(chip.center() - text.size() / 2.0, text, colour);
        x = chip.right() + gap;
    }
}

/// How far the shields' ring is from the middle, and where it stands and ends.
const RING: f32 = 2.3;
const RING_FOOT: f32 = -0.42;
const RING_HEAD: f32 = -0.08;
const FLOOR: f32 = -0.44;

/// A place on a circle around the ship, `turn` degrees from its right side to its nose.
fn around(radius: f32, height: f32, turn: f32) -> Point {
    let angle = turn.to_radians();
    [radius * angle.cos(), height, radius * angle.sin()]
}

/// The floor the ship stands over: a glow and three rings.
fn floor(painter: &Painter, camera: &Camera) {
    let edge = |radius: f32| -> Vec<Pos2> {
        (0..72_u16)
            .map(|i| camera.at(around(radius, FLOOR, f32::from(i) * 5.0)))
            .collect()
    };
    let mut glow = Mesh::default();
    glow.colored_vertex(camera.at([0.0, FLOOR, 0.0]), CYAN.gamma_multiply(0.16));
    let rim = edge(RING);
    #[allow(clippy::cast_possible_truncation)]
    let count = rim.len() as u32;
    for (i, at) in (0..count).zip(rim) {
        glow.colored_vertex(at, Color32::TRANSPARENT);
        glow.add_triangle(0, i + 1, (i + 1) % count + 1);
    }
    painter.add(glow);
    let line = |strength: f32| Stroke::new(0.9, CYAN.gamma_multiply(strength));
    for radius in [RING + 0.3, RING * 0.72, RING * 0.38] {
        painter.add(Shape::closed_line(edge(radius), line(0.3)));
    }
    for i in 0..36_u16 {
        let turn = f32::from(i) * 10.0;
        let mark = [RING + 0.3, RING + 0.4].map(|r| camera.at(around(r, FLOOR, turn)));
        painter.line_segment(mark, line(0.45));
    }
}

/// The shields' faces.
struct Shields {
    /// Each with its name, its middle and its width in degrees, and how much is left of it.
    faces: Vec<(&'static str, f32, f32, f32)>,
}

impl Shields {
    /// A ship has one face, all round it, or two or four of them.
    fn of(frame: &TelemetryStreamResponse) -> Self {
        let left = ship(frame)
            .and_then(|s| s.shields.as_ref())
            .map(|s| s.faces.as_slice())
            .unwrap_or_default();
        let places: &[(&str, f32, f32)] = match left.len() {
            0 => &[],
            1 => &[("SHIELD", 90.0, 360.0)],
            2 | 3 => &[("FRONT", 90.0, 168.0), ("BACK", 270.0, 168.0)],
            _ => &[
                ("FRONT", 90.0, 78.0),
                ("BACK", 270.0, 78.0),
                ("LEFT", 180.0, 78.0),
                ("RIGHT", 0.0, 78.0),
            ],
        };
        let whole = |left: f32| {
            if left.is_finite() {
                left.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        Self {
            faces: places
                .iter()
                .zip(left)
                .map(|(&(name, middle, width), &left)| (name, middle, width, whole(left)))
                .collect(),
        }
    }

    /// Draws what is behind the ship, or what is in front of it.
    fn draw(&self, painter: &Painter, camera: &Camera, far: bool) {
        let mut walls = Mesh::default();
        let mut lines = Vec::new();
        for &(_, middle, width, left) in &self.faces {
            let colour = if left > 0.0 { strength(left) } else { DIM };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let steps = (width / 3.25).round() as u16;
            let turn = |i: u16| middle - width / 2.0 + width * f32::from(i) / f32::from(steps);
            for i in 0..steps {
                let half = f32::midpoint(turn(i), turn(i + 1));
                if holo::is_far(around(RING, RING_FOOT, half)) != far {
                    continue;
                }
                let [a, b] = [i, i + 1]
                    .map(|i| [RING_FOOT, RING_HEAD].map(|height| camera.at(around(RING, height, turn(i)))));
                #[allow(clippy::cast_possible_truncation)]
                let n = walls.vertices.len() as u32;
                for at in a.into_iter().chain(b) {
                    walls.colored_vertex(at, colour.gamma_multiply(0.05 + 0.16 * left));
                }
                walls.add_triangle(n, n + 1, n + 2);
                walls.add_triangle(n + 1, n + 2, n + 3);
                let thin = Stroke::new(0.7, colour.gamma_multiply(0.32));
                lines.push((a, thin, i % 2 == 0));
                lines.push((b, thin, i + 1 == steps));
                lines.push(([a[0], b[0]], thin, true));
                lines.push(([a[1], b[1]], Stroke::new(1.7, colour), true));
            }
        }
        painter.add(walls);
        for (ends, stroke, _) in lines.into_iter().filter(|(.., drawn)| *drawn) {
            painter.line_segment(ends, stroke);
        }
    }

    fn labels(&self, painter: &Painter, camera: &Camera, area: Rect) {
        for &(name, middle, _, left) in &self.faces {
            let nudge = match name {
                "BACK" => vec2(0.0, 24.0),
                "LEFT" => vec2(-23.0, -46.0),
                "RIGHT" => vec2(16.0, -13.0),
                _ => vec2(0.0, -14.0),
            };
            let colour = match strength(left) {
                CYAN => BRIGHT,
                worse => worse,
            };
            let name = painter.layout_no_wrap(name.to_owned(), sans(10.0), MUTED);
            let much = painter.layout_no_wrap(format!("{:.0}", left * 100.0), mono(12.0), colour);
            let width = name.size().x + 4.0 + much.size().x;
            let at = camera.at(around(RING + 0.12, -0.1, middle)) + nudge;
            let x = (at.x - width / 2.0).clamp(area.left(), (area.right() - width).max(area.left()));
            let y = at.y.clamp(area.top() + 8.0, area.bottom() - 8.0);
            let after = x + name.size().x + 4.0;
            painter.galley(pos2(x, y - name.size().y / 2.0), name, MUTED);
            painter.galley(pos2(after, y - much.size().y / 2.0), much, colour);
        }
    }
}

/// Hull, shields and countermeasures, and how the player does.
fn stores(painter: &Painter, area: Rect, frame: &TelemetryStreamResponse, lit: bool) {
    let gap = 11.0;
    let size = vec2((area.width() - gap) / 2.0, area.height() / 3.0);
    let place = |column: f32, row: f32| {
        Rect::from_min_size(
            area.min + vec2(column * (size.x + gap), row * size.y),
            vec2(size.x, size.y - 4.0),
        )
    };
    // The catalog has limits for the player's health only.
    let judged = |id: &str, soon: f64, now: f64| {
        reading(frame, id).map(|mut r| {
            let left = r.fraction.unwrap_or(1.0);
            if left < now {
                r.level = Level::Danger;
            } else if left < soon {
                r.level = Level::Warning;
            }
            r.text = format!("{:.0}", left * 100.0);
            r
        })
    };
    for (column, row, label, reading) in [
        (0.0, 0.0, "HULL", judged("hull", 0.5, 0.25)),
        (0.0, 1.0, "SHIELDS", judged("shields", 0.5, 0.25)),
        (1.0, 0.0, "HEALTH", judged("health", 0.0, 0.0)),
        (1.0, 1.0, "NUTRITION", judged("hunger", 0.25, 0.1)),
        (1.0, 2.0, "HYDRATION", judged("thirst", 0.25, 0.1)),
    ] {
        let place = place(column, row);
        painter.text(place.min, Align2::LEFT_TOP, label, sans(11.0), MUTED);
        let (text, colour, bar) = reading.as_ref().map_or(("—", FAINT, FAINT), |r| {
            (r.text.as_str(), level_colour(r.level, lit), fill(r.level))
        });
        let unit = painter.layout_no_wrap("%".to_owned(), sans(9.0), MUTED);
        let end = place.right() - unit.size().x;
        painter.galley(pos2(end, place.top() + 3.5), unit, MUTED);
        painter.text(
            pos2(end - 1.0, place.top() - 0.5),
            Align2::RIGHT_TOP,
            text,
            mono(12.5),
            colour,
        );
        let track = Rect::from_min_max(pos2(place.left(), place.bottom() - 7.0), place.right_bottom());
        pips_of(
            painter,
            track,
            8.0,
            reading.as_ref().and_then(|r| r.fraction),
            bar,
        );
    }
    let place = place(0.0, 2.0);
    let count = |label: &str, id: &str, right: bool| {
        let left = reading(frame, id);
        let (text, colour) = match &left {
            Some(r) if r.number == Some(0.0) => (r.text.as_str(), RED),
            Some(r) => (r.text.as_str(), BRIGHT),
            None => ("—", FAINT),
        };
        let label = painter.layout_no_wrap(label.to_owned(), sans(11.0), MUTED);
        let text = painter.layout_no_wrap(text.to_owned(), mono(14.0), colour);
        let width = label.size().x + 5.0 + text.size().x;
        let x = if right {
            place.right() - width
        } else {
            place.left()
        };
        let y = place.top() + 8.0;
        let after = x + label.size().x + 5.0;
        painter.galley(pos2(x, y - label.size().y / 2.0), label, MUTED);
        painter.galley(pos2(after, y - text.size().y / 2.0), text, colour);
    };
    count("DECOYS", "wpn_decoys", false);
    count("NOISE", "wpn_noise", true);
}

/// The power of the ship: four cards to press, and the systems that only show.
fn systems(
    ui: &mut Ui,
    rect: Rect,
    game: &Game<'_>,
    desk: &mut Desk,
    hand: &mut Hand,
    settled: bool,
    now: Instant,
) -> Option<Press> {
    let holds = CARDS.iter().any(|(control, _)| {
        matches!(desk.row(game, control), Row::Ready(on) if game.takes_holding(&control.press(on)))
    });
    let note = holds.then_some(("HOLD TO SWITCH OFF IN FLIGHT", DIM));
    let rect = heading(ui, rect, "POWER", note);
    #[allow(clippy::cast_precision_loss)]
    let count = CARDS.len() as f32;
    let size = vec2((rect.width() - GAP * (count - 1.0)) / count, rect.height() - 20.0);
    let mut at = rect.min;
    let mut pressed = None;
    for (control, lamp) in &CARDS {
        let area = Rect::from_min_size(at, size);
        at.x += size.x + GAP;
        pressed = card(ui, area, control, lamp, game, desk, hand, settled, now).or(pressed);
    }
    let painter = ui.painter_at(rect);
    #[allow(clippy::cast_precision_loss)]
    let step = rect.width() / SYSTEMS.len() as f32;
    let mut x = rect.left();
    for (name, id) in SYSTEMS {
        let y = rect.bottom() - 8.0;
        let (dot, text) = match read::state(game.frame, id) {
            Some(Switch::On) => (ON, MUTED),
            Some(_) => (OFF, DIM),
            None => (FAINT, FAINT),
        };
        let centre = pos2(x + 4.0, y);
        if dot == ON {
            painter.circle_filled(centre, 3.2, dot);
        } else {
            painter.circle_stroke(centre, 2.8, Stroke::new(1.0, dot));
        }
        let name = fitted(&painter, name, sans(10.5), text, step - 16.0);
        painter.galley(pos2(x + 12.0, y - name.size().y / 2.0), name, text);
        x += step;
    }
    pressed
}

/// One system of the ship: how it does, and a key to switch it. All of the card is the key.
#[allow(clippy::too_many_arguments)]
fn card(
    ui: &Ui,
    area: Rect,
    control: &'static Control,
    lamp: &str,
    game: &Game<'_>,
    desk: &mut Desk,
    hand: &mut Hand,
    settled: bool,
    now: Instant,
) -> Option<Press> {
    let id = ui.scope_id().with(("power", control.name));
    let row = desk.row(game, control);
    let press = match row {
        Row::Ready(on) => Some(control.press(on)),
        _ => None,
    };
    let sense = if press.is_some() && settled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(area, id, sense);
    let takes_holding = press.is_some_and(|p| game.takes_holding(&p));
    let on = control.reads.read(game.frame).and_then(Stands::on);
    let (state, colour) = match (on, alert::light(game.frame, lamp)) {
        (None, _) => ("—", FAINT),
        (Some(false), _) => ("OFFLINE", GREY),
        (_, Some((Light::Major, _))) => ("FAULT", RED),
        (_, Some((Light::Minor, _))) => ("CAUTION", AMBER),
        _ => ("ONLINE", ON),
    };
    let painter = ui.painter_at(area);
    let down = press.is_some() && response.is_pointer_button_down_on();
    let fill = if press.is_some() && response.hovered() {
        STRIP
    } else {
        ROW
    };
    painter.rect_filled(area, ROUND, fill);
    painter.rect_stroke(
        area,
        ROUND,
        Stroke::new(1.0, colour.gamma_multiply(0.45)),
        StrokeKind::Inside,
    );
    let inner = area.shrink2(vec2(6.0, 5.0));
    let state = painter.layout_no_wrap(state.to_owned(), sans(10.0), colour);
    let room = inner.width() - state.size().x - 5.0;
    let name = fitted(&painter, control.name, sans(11.0), MUTED, room);
    painter.galley(
        pos2(inner.right() - state.size().x, inner.top() + 0.5),
        state,
        colour,
    );
    painter.galley(inner.min, name, MUTED);

    let key = inner.with_min_y(inner.top() + 17.0);
    let look = look(control, row, game);
    let (fill, line, text) = match (row, on) {
        _ if down && !takes_holding => (TEAL, BRIGHT, BRIGHT),
        (Row::Waiting(_), _) => (PANEL, AMBER, AMBER),
        (Row::Ready(_), Some(true)) => (ON_TRACK, ON.gamma_multiply(0.7), ON),
        (Row::Ready(_), _) => (PANEL, OFF, GREY),
        (Row::Locked(..), Some(true)) => (PANEL, LINE, ON),
        (Row::Locked(..), _) => (PANEL, LINE, DIM),
    };
    painter.rect_filled(key, ROUND, fill);
    let held = hand.progress(id, now);
    if held > 0.0 {
        let done = Rect::from_min_size(key.min, vec2(key.width() * held, key.height()));
        painter.rect_filled(done, ROUND, TEAL);
    }
    painter.rect_stroke(key, ROUND, Stroke::new(1.0, line), StrokeKind::Inside);
    let word = fitted(&painter, look.word, sans(14.0), text, key.width() - 8.0);
    painter.galley(key.center() - word.size() / 2.0, word, text);

    let touch = Touch::of(ui, area, &response);
    let response = response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand);
    response.widget_info(|| {
        eframe::egui::WidgetInfo::selected(
            eframe::egui::Role::Switch,
            press.is_some(),
            on == Some(true),
            control.name,
        )
    });
    hand.press(ui.ctx(), id, press?, takes_holding, touch, desk, now)
}

/// Weapons of one kind, on one line.
struct Battery<'a> {
    name: &'a str,
    chosen: bool,
    count: usize,
    powered: usize,
    ready: usize,
}

/// The ship's weapons: one a line, or one kind a line where that needs too many.
fn batteries(frame: &TelemetryStreamResponse, lines: usize) -> Vec<Battery<'_>> {
    let all = frame
        .weapons
        .as_ref()
        .map(|w| w.weapons.as_slice())
        .unwrap_or_default();
    let apart = all.len() <= lines;
    let mut list: Vec<Battery<'_>> = Vec::new();
    for gun in all {
        let (powered, ready) = (
            usize::from(gun.is_powered),
            usize::from(gun.is_powered && gun.ready_to_fire),
        );
        let same = list
            .iter_mut()
            .find(|b| !apart && b.name == gun.name && b.chosen == gun.contained_in_preset);
        match same {
            Some(battery) => {
                battery.count += 1;
                battery.powered += powered;
                battery.ready += ready;
            }
            None => list.push(Battery {
                name: &gun.name,
                chosen: gun.contained_in_preset,
                count: 1,
                powered,
                ready,
            }),
        }
    }
    list
}

/// The height of a line in the lists at the foot.
const LINE_HEIGHT: f32 = 21.5;

fn weapons(ui: &mut Ui, rect: Rect, frame: &TelemetryStreamResponse) {
    let preset = read::text(frame, "wpn_preset_name").to_uppercase();
    let note = (frame.weapons.is_some() && preset.chars().any(char::is_alphanumeric))
        .then_some((preset.as_str(), MUTED));
    let rect = heading(ui, rect, "WEAPONS", note).translate(vec2(0.0, -4.0));
    let painter = ui.painter_at(rect);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let lines = ((rect.height() / LINE_HEIGHT).floor() as usize).max(1);
    let list = batteries(frame, lines);
    let line = |i: usize| {
        #[allow(clippy::cast_precision_loss)]
        let top = rect.top() + i as f32 * LINE_HEIGHT;
        Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), LINE_HEIGHT))
    };
    if list.is_empty() {
        let text = if frame.weapons.is_some() {
            "No weapons"
        } else {
            "—"
        };
        row(&painter, line(0), (text, DIM), ("", DIM));
        return;
    }
    let mixed = list.iter().any(|b| b.chosen) && list.iter().any(|b| !b.chosen);
    let shown = if list.len() > lines { lines - 1 } else { list.len() };
    for (i, battery) in list.iter().take(shown).enumerate() {
        let (state, colour) = match battery {
            b if b.powered == 0 => ("OFF".to_owned(), GREY),
            b if b.ready == b.count => ("READY".to_owned(), CYAN),
            b if b.ready == 0 => ("CHARGING".to_owned(), AMBER),
            b => (format!("{} READY", b.ready), AMBER),
        };
        let name = if battery.count > 1 {
            format!("{}× {}", battery.count, battery.name)
        } else {
            battery.name.to_owned()
        };
        // Those the trigger doesn't fire now are dim.
        let plain = if battery.powered == 0 || (mixed && !battery.chosen) {
            MUTED
        } else {
            BRIGHT
        };
        row(&painter, line(i), (&name, plain), (&state, colour));
    }
    if shown < list.len() {
        let more: usize = list[shown..].iter().map(|b| b.count).sum();
        row(&painter, line(shown), (&format!("{more} more"), DIM), ("", DIM));
    }
}

/// Where the ship is, or is going.
fn travel(ui: &mut Ui, rect: Rect, frame: &TelemetryStreamResponse) {
    let rect = heading(ui, rect, "TRAVEL", None).translate(vec2(0.0, -4.0));
    let painter = ui.painter_at(rect);
    let mut top = rect.top();
    let mut say = |label: &str, value: &str, colour: Color32| {
        let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), LINE_HEIGHT));
        if line.bottom() <= rect.bottom() + 0.5 {
            row(&painter, line, (label, MUTED), (value, colour));
        }
        top += LINE_HEIGHT;
    };
    let (state, colour) = drive(frame).unwrap_or(("—", FAINT));
    say("DRIVE", state, colour);
    let text = |id| reading(frame, id).map(|r| r.text);
    let now = quantum(frame);
    // The game may name a destination before the drive aligns.
    let to = text("qt_dest")
        .map(|t| t.to_uppercase())
        .filter(|t| !t.is_empty());
    let going = matches!(
        now,
        Some(QuantumTravelState::Aligning | QuantumTravelState::Traveling)
    );
    if going || to.is_some() {
        say("TO", to.as_deref().unwrap_or("—"), BRIGHT);
    }
    if now == Some(QuantumTravelState::Traveling) {
        for (label, id) in [("TIME LEFT", "qt_eta"), ("DISTANCE", "qt_dist")] {
            say(label, text(id).as_deref().unwrap_or("—"), BRIGHT);
        }
        return;
    }
    if now == Some(QuantumTravelState::Aligning) {
        let gap = 11.0;
        let width = (rect.width() - gap) / 2.0;
        for (i, label, id) in [(0.0, "SPOOL", "qt_spool"), (1.0, "CALIBRATION", "qt_calib")] {
            let reading = reading(frame, id);
            let left = rect.left() + i * (width + gap);
            let y = top + 6.0;
            let much = reading.as_ref().map_or("—", |r| r.text.as_str());
            let much = painter.text(pos2(left + width, y), Align2::RIGHT_TOP, much, mono(11.5), BRIGHT);
            let label = fitted(&painter, label, sans(11.0), MUTED, much.left() - left - 4.0);
            painter.galley(pos2(left, y), label, MUTED);
            let track = Rect::from_min_size(pos2(left, y + 17.0), vec2(width, 7.0));
            pips_of(&painter, track, 9.0, reading.and_then(|r| r.fraction), CYAN);
        }
        return;
    }
    let place = frame
        .actor
        .as_ref()
        .and_then(|a| a.state.as_ref()?.location.as_ref());
    let name = place.and_then(|p| Some(p.hierarchy.last()?.display_name.to_uppercase()));
    match name.as_deref() {
        Some(name) => say("PLACE", name, BRIGHT),
        None => say("PLACE", "—", FAINT),
    }
    match place {
        Some(place) => {
            let law = place.jurisdiction.as_ref();
            let law = law.map_or("NO LAW".to_owned(), |j| j.display_name.to_uppercase());
            let (zone, colour) = if place.armistice_zone {
                ("ARMISTICE", ON)
            } else {
                ("OPEN", BRIGHT)
            };
            say("ZONE", &format!("{zone} · {law}"), colour);
        }
        None => say("ZONE", "—", FAINT),
    }
    match reading(frame, "atmo_density") {
        Some(air) if air.number.is_some_and(|n| n < 0.0005) => say("AIR", "NONE", DIM),
        Some(air) => say("AIR", &air.text, BRIGHT),
        None => say("AIR", "—", FAINT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::tests::{flying_frame, offered};
    use crate::touch::{self, tests::finger};
    use crate::{demo, theme};
    use eframe::egui::{Context, Event, RawInput, Vec2};
    use sc_telemetry_proto::v1::{VehicleState, WeaponState};
    use std::time::Duration;

    fn vehicle(frame: &mut TelemetryStreamResponse) -> &mut VehicleState {
        let ship = frame.vehicle.as_mut().and_then(|v| v.state.as_mut());
        ship.expect("a ship")
    }

    /// A page on a screen and with a clock of its own.
    struct Screen {
        ctx: Context,
        cockpit: Cockpit,
        hand: Hand,
        desk: Desk,
        start: Instant,
        size: Vec2,
    }

    impl Screen {
        fn new(size: Vec2) -> Self {
            let ctx = Context::default();
            theme::install(&ctx);
            touch::install(&ctx);
            Self {
                ctx,
                cockpit: Cockpit::new(Hangar::new(Some("/nowhere".into()))),
                hand: Hand::default(),
                desk: Desk::default(),
                start: Instant::now(),
                size,
            }
        }

        /// Draws the page `ms` after the start, and returns what would go to the game.
        fn draw(
            &mut self,
            ms: u64,
            frame: &TelemetryStreamResponse,
            events: Vec<Event>,
        ) -> Option<&'static str> {
            let actions = offered();
            let game = Game {
                frame,
                actions: &actions,
                stale: false,
            };
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                events,
                ..RawInput::default()
            };
            let now = self.start + Duration::from_millis(ms);
            self.cockpit.follow(frame);
            let situation = Situation::of(frame, None);
            let mut pressed = None;
            let mut output = self.ctx.run_ui(input, |ui| {
                pressed = self
                    .cockpit
                    .page(ui, situation, &game, &mut self.desk, &mut self.hand, now)
                    .or(pressed);
                self.hand.lift(ui.ctx());
            });
            assert!(!output.shapes.is_empty());
            output.textures_delta.clear();
            pressed.map(|p| p.action())
        }
    }

    #[test]
    fn the_page_draws_in_any_window() {
        for size in [
            vec2(300.0, 200.0),
            vec2(636.0, 300.0),
            vec2(948.0, 385.0),
            vec2(2400.0, 700.0),
        ] {
            let mut screen = Screen::new(size);
            let mut frames: Vec<_> = (0..37).map(|i| demo::frame_at(f64::from(i) * 5.0, 1)).collect();
            frames.push(TelemetryStreamResponse::default());
            for (i, frame) in (0_u64..).zip(&frames) {
                for open in [false, true] {
                    screen.cockpit.wheel.close();
                    if open {
                        let situation = Situation::of(frame, None);
                        screen.cockpit.wheel.open(controls::first(situation));
                    }
                    let ms = i * 1000 + u64::from(open) * 500;
                    assert_eq!(screen.draw(ms, frame, Vec::new()), None);
                }
            }
        }
    }

    #[test]
    fn a_ship_has_one_two_or_four_shield_faces() {
        let mut frame = flying_frame();
        let mut screen = Screen::new(vec2(948.0, 385.0));
        for (faces, count) in [
            (vec![], 0),
            (vec![0.4], 1),
            (vec![1.0, 0.0], 2),
            (vec![1.0, 0.1, f32::NAN, 2.0], 4),
        ] {
            vehicle(&mut frame).shields.as_mut().expect("shields").faces = faces;
            assert_eq!(Shields::of(&frame).faces.len(), count);
            assert_eq!(screen.draw(0, &frame, Vec::new()), None);
        }
    }

    #[test]
    fn a_power_card_takes_holding_in_flight_and_a_tap_on_the_ground() {
        let (air, ground) = (flying_frame(), demo::frame_at(12.0, 1));
        let mut screen = Screen::new(vec2(948.0, 385.0));
        // The first of the cards: ALL POWER.
        let at = pos2(948.0 * LEFT + 12.0 + 60.0, 150.0 + 8.0 + 25.0 + 40.0);
        screen.draw(0, &ground, Vec::new());
        // The page has only just come up.
        screen.draw(100, &ground, finger(at, true));
        assert_eq!(screen.draw(300, &ground, finger(at, false)), None);
        screen.draw(500, &ground, Vec::new());
        screen.draw(600, &ground, finger(at, true));
        assert_eq!(
            screen.draw(700, &ground, finger(at, false)),
            Some("v_power_set_off")
        );
        screen.draw(800, &air, finger(at, true));
        assert_eq!(screen.draw(900, &air, finger(at, false)), None, "a tap");
        screen.draw(1000, &air, finger(at, true));
        screen.draw(1300, &air, Vec::new());
        screen.draw(1650, &air, Vec::new());
        assert_eq!(screen.draw(1950, &air, Vec::new()), None);
        assert_eq!(screen.draw(2100, &air, Vec::new()), Some("v_power_set_off"));
        assert_eq!(screen.draw(2400, &air, finger(at, false)), None, "let go");
    }

    #[test]
    fn the_top_speed_is_that_of_the_ship_and_its_mode() {
        let mut cockpit = Cockpit::new(Hangar::new(Some("/nowhere".into())));
        let mut frame = flying_frame();
        let mut fly = |speed: f32, class: &str, state: QuantumTravelState| {
            let ship = vehicle(&mut frame);
            ship.class_name = class.to_owned();
            ship.quantum_travel.as_mut().expect("a drive").state = state as i32;
            let flight = ship.flight.as_mut().and_then(|f| f.instruments.as_mut());
            flight.expect("instruments").speed = speed;
            cockpit.follow(&frame);
            cockpit.top(&frame)
        };
        use QuantumTravelState::{Idle, Traveling};
        assert_eq!(fly(200.0, "A", Idle), Some(200.0));
        assert_eq!(fly(150.0, "A", Idle), Some(200.0));
        assert_eq!(fly(90.0, "B", Idle), Some(90.0));
        assert_eq!(fly(6e7, "A", Traveling), None);
        assert_eq!(fly(10.0, "A", Idle), Some(200.0), "not that of quantum travel");
        assert_eq!(fly(f32::NAN, "A", Idle), Some(200.0));
    }

    #[test]
    fn speeds_read_as_on_the_ships_own_screens() {
        assert_eq!(velocity(215.3), ("775".to_owned(), "km/h"));
        assert_eq!(velocity(400.0), ("1,440".to_owned(), "km/h"));
        assert_eq!(velocity(59_958_492.0), ("59,958".to_owned(), "km/s"));
    }

    #[test]
    fn many_weapons_share_lines() {
        let mut frame = flying_frame();
        assert_eq!(batteries(&frame, 4).len(), 4);
        let grouped = batteries(&frame, 3);
        assert_eq!(grouped.len(), 2);
        assert_eq!((grouped[0].count, grouped[0].ready), (2, 2));
        let guns = &mut frame.weapons.as_mut().expect("weapons").weapons;
        guns[0] = WeaponState {
            is_powered: false,
            ..guns[0].clone()
        };
        let grouped = batteries(&frame, 3);
        assert_eq!((grouped[0].powered, grouped[0].ready), (1, 1));
    }
}
