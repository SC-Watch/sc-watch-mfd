//! What is wrong with the ship: the strip of warning lights along the foot of the screen, and the
//! red screen while a missile is on its way. Both only show what the game says. Neither presses
//! anything, however bad it gets.

use eframe::egui::{
    Align2, Color32, Context, CornerRadius, LayerId, Mesh, Rect, Stroke, StrokeKind, Ui,
    epaint::shape_transform::adjust_colors, layers::ShapeIdx, pos2, vec2,
};
use sc_telemetry_proto::v1::{TelemetryStreamResponse, vehicle_annunciator::AnnunciatorState};

use crate::cockpit;
use crate::control::ship;
use crate::read;
use crate::theme::{
    self, AMBER, BG, FAINT, GREY, LINE, MUTED, ON, PANEL, RED, ROUND, ROW, STRIP, mono, sans,
};
use crate::widgets::{blink, fitted, foot_bar, spaced};

/// The lights as the game's screens name them, and what each means when it isn't well.
const LIGHTS: [(&str, &str); 10] = [
    ("PWR", "POWER"),
    ("WPN", "WEAPONS"),
    ("THR", "ENGINES"),
    ("SHLD", "SHIELDS"),
    ("COOL", "COOLING"),
    ("QDRV", "QUANTUM DRIVE"),
    ("RADR", "RADAR"),
    ("PROX", "PROXIMITY"),
    ("HIT", "UNDER FIRE"),
    ("MISL", "MISSILE"),
];

/// How a warning light stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Light {
    Off,
    Well,
    Minor,
    Major,
}

/// A warning light by its name on the game's screens, and whether it flashes.
pub fn light(frame: &TelemetryStreamResponse, name: &str) -> Option<(Light, bool)> {
    let lights = ship(frame)?.annunciators.as_ref()?;
    let state = match name {
        "PWR" => lights.pwr,
        "WPN" => lights.wpn,
        "THR" => lights.thr,
        "SHLD" => lights.shld,
        "COOL" => lights.cool,
        "QDRV" => lights.qdrv,
        "RADR" => lights.radr,
        "PROX" => lights.prox,
        "HIT" => lights.hit,
        "MISL" => lights.misl,
        _ => return None,
    };
    Some(match AnnunciatorState::try_from(state).ok()? {
        AnnunciatorState::Unspecified => return None,
        AnnunciatorState::Off => (Light::Off, false),
        AnnunciatorState::Nominal => (Light::Well, false),
        AnnunciatorState::MinorFlashing => (Light::Minor, true),
        AnnunciatorState::MinorOn => (Light::Minor, false),
        AnnunciatorState::MajorFlashing => (Light::Major, true),
        AnnunciatorState::MajorOn => (Light::Major, false),
    })
}

/// Whether the game warns of an incoming missile.
pub fn missile(frame: &TelemetryStreamResponse) -> bool {
    light(frame, "MISL").is_some_and(|(light, _)| light == Light::Major)
}

/// What to say of all the lights: the worst first, and what hits the ship before the rest.
fn summary(frame: &TelemetryStreamResponse) -> (String, Color32) {
    let mut lights: Vec<_> = LIGHTS
        .iter()
        .rev()
        .filter_map(|(name, means)| Some((light(frame, name)?.0, *means)))
        .collect();
    lights.sort_by_key(|(light, _)| std::cmp::Reverse(*light));
    let trouble: Vec<&str> = lights
        .iter()
        .filter(|(light, _)| *light >= Light::Minor)
        .map(|(_, means)| *means)
        .collect();
    match lights.first() {
        None => ("NO DATA".to_owned(), FAINT),
        Some((Light::Off, _)) => ("SYSTEMS OFF".to_owned(), GREY),
        Some((Light::Well, _)) => ("ALL SYSTEMS NOMINAL".to_owned(), ON),
        Some((worst, _)) => {
            let colour = if *worst == Light::Major { RED } else { AMBER };
            let text = if trouble.len() > 3 {
                format!("{} · +{}", trouble[..2].join(" · "), trouble.len() - 2)
            } else {
                trouble.join(" · ")
            };
            (text, colour)
        }
    }
}

/// The strip along the foot of the screen in a vehicle: what is wrong, the ten lights, and the
/// player's seat, between the keys for the page before and the page after. Returns -1 or 1 when
/// one of those is pressed, else 0.
pub fn strip(ui: &mut Ui, frame: &TelemetryStreamResponse) -> i32 {
    let (bar, step) = foot_bar(ui);
    let painter = ui.painter_at(bar);
    let lit = blink(ui);
    painter.rect_filled(bar, ROUND, ROW);
    let (text, colour) = summary(frame);
    let edge = Rect::from_min_max(bar.min, pos2(bar.left() + 2.5, bar.bottom()));
    painter.rect_filled(edge, CornerRadius::same(1), colour);

    let y = bar.center().y;
    let inner = bar.shrink2(vec2(9.0, 0.0));
    let seat = format!("{} · {}", read::text(frame, "crew_role"), cockpit::mode(frame));
    let seat = painter.layout_no_wrap(seat, sans(theme::SMALL - 1.0), MUTED);
    let gap = 4.0;
    #[allow(clippy::cast_precision_loss)]
    let count = LIGHTS.len() as f32;
    let width = ((inner.width() * 0.58) / count - gap).min(49.0);
    let lights = (width + gap) * count - gap;
    let message = 190.0;
    // In a narrow window the seat makes room for the rest.
    let seated = inner.width() >= message + lights + seat.size().x + 24.0;
    let end = if seated {
        painter.galley(
            pos2(inner.right() - seat.size().x, y - seat.size().y / 2.0),
            seat.clone(),
            MUTED,
        );
        inner.right() - seat.size().x - 16.0
    } else {
        inner.right()
    };
    let mut x = end - lights;
    let room = x - inner.left() - 18.0 - 8.0;
    for (name, _) in LIGHTS {
        let area = Rect::from_min_size(pos2(x, y - 9.0), vec2(width, 18.0));
        x += width + gap;
        let clear = Color32::TRANSPARENT;
        let (fill, line, text) = match light(frame, name) {
            Some((Light::Well, _)) => (clear, ON.gamma_multiply(0.45), ON),
            Some((Light::Off, _)) => (clear, LINE, GREY),
            None => (clear, FAINT, FAINT),
            Some((light, flashes)) => {
                let colour = if light == Light::Major { RED } else { AMBER };
                if lit || !flashes {
                    (colour, colour, BG)
                } else {
                    (clear, colour, colour)
                }
            }
        };
        painter.rect_filled(area, ROUND, fill);
        painter.rect_stroke(area, ROUND, Stroke::new(1.0, line), StrokeKind::Inside);
        let name = fitted(&painter, name, sans(10.5), text, width - 4.0);
        painter.galley(area.center() - name.size() / 2.0, name, text);
    }
    painter.circle_filled(pos2(inner.left() + 5.0, y), 4.0, colour);
    let mut said = spaced(&painter, &text, sans(theme::BODY - 1.0), colour, 1.2);
    if said.size().x > room {
        said = fitted(&painter, &text, sans(theme::BODY - 1.0), colour, room);
    }
    painter.galley(pos2(inner.left() + 16.0, y - said.size().y / 2.0), said, colour);
    step
}

/// How strong the red of the missile warning is now, from 0 to 1: it swells and fades once a
/// second.
fn pulse(ui: &Ui) -> f32 {
    let time = ui.ctx().input(|i| i.time);
    #[allow(clippy::cast_possible_truncation)]
    let wave = (time * std::f64::consts::TAU).cos() as f32;
    0.5 - 0.5 * wave
}

/// The red behind everything while a missile is on its way. Draw it first.
pub fn glow(ui: &Ui, window: Rect) {
    let strength = 0.45 + 0.55 * pulse(ui);
    let painter = ui.painter();
    painter.rect_filled(window, CornerRadius::ZERO, Color32::from_rgb(0x2a, 0x0a, 0x12));
    let (edge, middle) = (RED.gamma_multiply(0.85 * strength), RED.gamma_multiply(0.0));
    let inner = window.shrink(window.width().min(window.height()) * 0.2);
    let corners = |r: Rect| [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    let mut mesh = Mesh::default();
    for (a, b) in corners(window).into_iter().zip(corners(inner)) {
        mesh.colored_vertex(a, edge);
        mesh.colored_vertex(b, middle);
    }
    for i in 0..4_u32 {
        let (a, b) = (i * 2, (i * 2 + 2) % 8);
        mesh.add_triangle(a, a + 1, b);
        mesh.add_triangle(a + 1, b, b + 1);
    }
    painter.add(mesh);
}

/// The words of the missile warning, as large as fits in `area`, and the red edge of the window.
pub fn banner(ui: &Ui, area: Rect, window: Rect) {
    let painter = ui.ctx().layer_painter(ui.layer_id());
    let strength = pulse(ui);
    let line = RED.gamma_multiply(0.6 + 0.4 * strength);
    painter.rect_stroke(
        window,
        CornerRadius::ZERO,
        Stroke::new(3.0, line),
        StrokeKind::Inside,
    );
    let mut size = 21.0;
    let mut text = spaced(&painter, "INCOMING MISSILE", sans(size), RED, 3.5);
    let room = area.width() - 28.0;
    if text.size().x > room {
        size = (size * room / text.size().x).max(9.0);
        text = spaced(&painter, "INCOMING MISSILE", sans(size), RED, size / 6.0);
    }
    let middle = area.center();
    let sign = Rect::from_center_size(middle, vec2(text.size().x + 28.0, area.height()));
    painter.rect_filled(sign, ROUND, BG);
    painter.rect_stroke(sign, ROUND, Stroke::new(1.5 + strength, line), StrokeKind::Inside);
    painter.galley(middle - text.size() / 2.0, text, RED);
}

/// The screen's dark blues as they are in the missile warning. Everything else keeps its colour.
fn reddened(colour: &mut Color32) {
    *colour = match *colour {
        PANEL => Color32::from_rgb(0x19, 0x0a, 0x11),
        ROW => Color32::from_rgb(0x22, 0x0e, 0x17),
        STRIP => Color32::from_rgb(0x47, 0x20, 0x2b),
        LINE => Color32::from_rgb(0x7a, 0x33, 0x41),
        FAINT => Color32::from_rgb(0x4a, 0x25, 0x30),
        _ => return,
    };
}

/// Turns what has been drawn on a layer red, whichever page it is.
pub fn redden(ctx: &Context, layer: LayerId) {
    ctx.graphics_mut(|graphics| {
        if let Some(list) = graphics.get_mut(layer) {
            for i in 0..list.next_idx().0 {
                list.mutate_shape(ShapeIdx(i), |s| adjust_colors(&mut s.shape, reddened));
            }
        }
    });
}

/// Says that the values on screen are old.
pub fn no_new_data(ui: &Ui, area: Rect) {
    ui.painter().text(
        area.right_top(),
        Align2::RIGHT_TOP,
        "NO NEW DATA",
        mono(theme::MID),
        AMBER,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn a_missile_warning_is_what_the_game_marks_as_major() {
        assert!(!missile(&demo::frame_at(75.0, 1)));
        assert!(missile(&demo::frame_at(77.0, 1)));
        assert!(!missile(&demo::frame_at(81.0, 1)));
        assert!(!missile(&TelemetryStreamResponse::default()));
        let mut frame = demo::frame_at(77.0, 1);
        let mut set = |state: AnnunciatorState| {
            let ship = frame.vehicle.as_mut().and_then(|v| v.state.as_mut());
            ship.and_then(|s| s.annunciators.as_mut()).expect("lights").misl = state as i32;
            missile(&frame)
        };
        assert!(set(AnnunciatorState::MajorOn));
        assert!(!set(AnnunciatorState::MinorFlashing));
        assert!(!set(AnnunciatorState::Off));
    }

    #[test]
    fn the_strip_names_the_worst_first() {
        let says = |t| summary(&demo::frame_at(t, 1));
        assert_eq!(says(50.0), ("ALL SYSTEMS NOMINAL".to_owned(), ON));
        assert_eq!(says(8.5), ("SYSTEMS OFF".to_owned(), GREY));
        assert_eq!(says(38.0), ("COOLING".to_owned(), AMBER));
        assert_eq!(says(75.0), ("UNDER FIRE · SHIELDS".to_owned(), RED));
        assert_eq!(says(78.0), ("MISSILE · UNDER FIRE · +2".to_owned(), RED));
        assert_eq!(summary(&TelemetryStreamResponse::default()).0, "NO DATA");
    }
}
