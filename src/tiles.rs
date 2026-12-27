//! The boxes the PLT and SHIP pages are made of: a heading, and a tile with a label, a value and
//! something under it.

use eframe::egui::{
    Align2, Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2,
    vec2,
};

use crate::read::{Level, Reading};
use crate::theme::{BRIGHT, CYAN, DIM, FAINT, LINE, MUTED, ROUND, ROW, mono, sans};
use crate::widgets::{fitted, level_colour, pips_of, section_with_note, shrunk};

/// The height of a heading.
const HEAD: f32 = 20.0;

/// Draws a heading across the top of `rect` and returns the room under it.
pub fn heading(ui: &mut Ui, rect: Rect, title: &str, note: Option<(&str, Color32)>) -> Rect {
    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        section_with_note(ui, title, note);
    });
    rect.with_min_y(rect.top() + HEAD + 5.0)
}

/// Splits `36.9 °C` into its number and its unit.
pub fn unit(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '−' | '+' | ' ')))
        .unwrap_or(text.len());
    (text[..end].trim(), text[end..].trim())
}

/// A large number standing on `foot`, with its unit. Returns where it ends.
pub fn value(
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
    let number = shrunk(painter, number, mono(size), colour, room - of.size().x - 5.0);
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
pub enum Under<'a> {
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
    /// A compass tape around a heading.
    Tape(Option<f64>),
    Nothing,
}

pub struct Tile<'a> {
    pub label: &'a str,
    /// A word on what the value means, at the right of the label where there is room.
    pub word: Option<(&'a str, Color32)>,
    pub reading: Option<Reading>,
    pub unit: &'a str,
    pub under: Under<'a>,
}

pub fn tile(painter: &Painter, area: Rect, tile: &Tile<'_>, lit: bool) {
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
            let mut x = inner.left() + label.size().x + 6.0;
            let whole = painter.layout_no_wrap(text.clone(), mono(13.0), *colour);
            // In a narrow tile the value matters more than its label.
            if whole.size().x * 0.75 > inner.right() - x {
                x = inner.left();
            } else {
                painter.galley(pos2(inner.left(), foot - label.size().y - 1.0), label, MUTED);
            }
            let text = shrunk(painter, text, mono(13.0), *colour, inner.right() - x);
            painter.galley(pos2(x, foot - text.size().y + 0.5), text, *colour);
        }
        Under::Tape(heading) => {
            let track = Rect::from_min_max(pos2(inner.left(), foot - 16.5), pos2(inner.right(), foot));
            tape(painter, track, *heading);
        }
        Under::Nothing => {}
    }
}

/// Draws a tile's box and label, and returns the room for the rest, from the label down.
pub fn tile_frame(painter: &Painter, area: Rect, label: &str, word: Option<(&str, Color32)>) -> Rect {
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

/// The colour of a bar at a level.
pub fn fill(level: Level) -> Color32 {
    if level == Level::Normal {
        CYAN
    } else {
        level_colour(level, true)
    }
}

/// A compass tape: ticks every 5°, figures every 30°, and a mark under the middle.
fn tape(painter: &Painter, track: Rect, heading: Option<f64>) {
    let Some(heading) = heading else { return };
    let across = 110.0;
    let first = ((heading - across / 2.0) / 5.0).ceil() * 5.0;
    let mut at = first;
    while at <= heading + across / 2.0 {
        #[allow(clippy::cast_possible_truncation)]
        let x = track.center().x + ((at - heading) / across) as f32 * track.width();
        let named = at.rem_euclid(30.0) < 0.5;
        let long = if named { 7.0 } else { 4.0 };
        painter.line_segment(
            [pos2(x, track.top()), pos2(x, track.top() + long)],
            Stroke::new(1.0, MUTED),
        );
        // Not under the mark, nor cut off at the ends.
        if named && (x - track.center().x).abs() > 13.0 && track.x_range().shrink(8.0).contains(x) {
            #[allow(clippy::cast_possible_truncation)]
            let text = match at.rem_euclid(360.0).round() as i32 {
                0 | 360 => "N".to_owned(),
                90 => "E".to_owned(),
                180 => "S".to_owned(),
                270 => "W".to_owned(),
                degrees => degrees.to_string(),
            };
            painter.text(
                pos2(x, track.bottom() + 2.0),
                Align2::CENTER_BOTTOM,
                text,
                sans(9.0),
                MUTED,
            );
        }
        at += 5.0;
    }
    let tip = pos2(track.center().x, track.top() + 8.0);
    painter.add(Shape::convex_polygon(
        vec![tip, tip + vec2(4.5, 7.5), tip + vec2(-4.5, 7.5)],
        CYAN,
        Stroke::NONE,
    ));
}

/// A part of a ring, from and to in turns, clockwise from the top.
pub fn arc(
    painter: &Painter,
    centre: Pos2,
    radius: f32,
    width: f32,
    (from, to): (f32, f32),
    colour: Color32,
) {
    const STEPS: u8 = 60;
    if to - from < 0.002 {
        return;
    }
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
}

/// A line of a list: a label at the left, what it is at the right, and a rule under them.
pub fn row(painter: &Painter, area: Rect, label: (&str, Color32), value: (&str, Color32)) {
    painter.line_segment([area.left_bottom(), area.right_bottom()], Stroke::new(1.0, FAINT));
    let room = area.width() - 4.0;
    let label = (
        fitted(painter, label.0, sans(11.5), label.1, room * 0.66),
        label.1,
    );
    let left = room - label.0.size().x - 10.0;
    let value = (fitted(painter, value.0, mono(12.5), value.1, left), value.1);
    let middle = |height: f32| area.center().y - height / 2.0;
    let x = area.right() - value.0.size().x - 2.0;
    painter.galley(
        pos2(area.left() + 2.0, middle(label.0.size().y)),
        label.0,
        label.1,
    );
    painter.galley(pos2(x, middle(value.0.size().y)), value.0, value.1);
}

/// A number with a comma for every thousand.
pub fn thousands(number: i64) -> String {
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

#[cfg(test)]
mod tests {
    use super::{thousands, unit};

    #[test]
    fn large_numbers_have_commas() {
        assert_eq!(thousands(1_284_650), "1,284,650");
        assert_eq!(thousands(-999), "-999");
        assert_eq!(thousands(0), "0");
    }

    #[test]
    fn numbers_and_units_come_apart() {
        assert_eq!(unit("36.9 °C"), ("36.9", "°C"));
        assert_eq!(unit("-15.2°C"), ("-15.2", "°C"));
        assert_eq!(unit("98%"), ("98", "%"));
        assert_eq!(unit("0.02"), ("0.02", ""));
    }
}
