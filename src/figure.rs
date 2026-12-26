//! The body on the PLT page: a wire figure standing on a ring, drawn here from a few outlines, with
//! the injured parts in their own colour.

use std::f32::consts::TAU;

use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, vec2};

use crate::gamelog::Part;
use crate::theme::CYAN;

/// One piece of the figure, as rows of `(y, left, right)` from its top to its foot, joined by
/// smooth curves. The figure is 600 high, `x` counts from its middle line, and what is drawn is the
/// side of its left arm: the other side is the mirror image. A piece on the middle line starts at 0.
struct Piece {
    part: fn(bool) -> Part,
    rows: &'static [(f32, f32, f32)],
    /// How far its rings hang down in the middle, which gives it its roundness.
    sag: f32,
}

fn head(_: bool) -> Part {
    Part::Head
}

fn torso(_: bool) -> Part {
    Part::Torso
}

fn arm(left: bool) -> Part {
    if left { Part::LeftArm } else { Part::RightArm }
}

fn leg(left: bool) -> Part {
    if left { Part::LeftLeg } else { Part::RightLeg }
}

const PIECES: [Piece; 11] = [
    Piece {
        part: head,
        rows: &[
            (-300.0, 0.0, 9.0),
            (-296.0, 0.0, 22.0),
            (-286.0, 0.0, 32.0),
            (-268.0, 0.0, 37.0),
            (-250.0, 0.0, 37.0),
            (-232.0, 0.0, 33.0),
            (-216.0, 0.0, 24.0),
            (-207.0, 0.0, 14.0),
        ],
        sag: 7.0,
    },
    Piece {
        part: head,
        rows: &[(-203.0, 0.0, 16.0), (-194.0, 0.0, 18.0), (-186.0, 0.0, 27.0)],
        sag: 4.0,
    },
    Piece {
        part: torso,
        rows: &[
            (-183.0, 0.0, 34.0),
            (-176.0, 0.0, 58.0),
            (-162.0, 0.0, 70.0),
            (-138.0, 0.0, 71.0),
            (-105.0, 0.0, 64.0),
            (-72.0, 0.0, 55.0),
            (-48.0, 0.0, 53.0),
            (-28.0, 0.0, 55.0),
        ],
        sag: 9.0,
    },
    Piece {
        part: torso,
        rows: &[
            (-24.0, 0.0, 55.0),
            (-8.0, 0.0, 60.0),
            (10.0, 0.0, 62.0),
            (22.0, 0.0, 50.0),
            (34.0, 0.0, 24.0),
            (41.0, 0.0, 7.0),
        ],
        sag: 7.0,
    },
    Piece {
        part: arm,
        rows: &[
            (-170.0, 76.0, 84.0),
            (-162.0, 74.0, 93.0),
            (-144.0, 74.0, 100.0),
            (-116.0, 75.0, 101.0),
            (-90.0, 77.0, 99.0),
            (-68.0, 80.0, 97.0),
        ],
        sag: 4.0,
    },
    Piece {
        part: arm,
        rows: &[
            (-64.0, 80.0, 98.0),
            (-42.0, 79.0, 101.0),
            (-14.0, 81.0, 100.0),
            (8.0, 84.0, 97.0),
        ],
        sag: 4.0,
    },
    Piece {
        part: arm,
        rows: &[
            (12.0, 83.0, 98.0),
            (26.0, 82.0, 101.0),
            (42.0, 85.0, 99.0),
            (55.0, 90.0, 95.0),
        ],
        sag: 2.0,
    },
    Piece {
        part: leg,
        rows: &[
            (20.0, 59.0, 63.0),
            (31.0, 38.0, 65.0),
            (44.0, 8.0, 66.0),
            (72.0, 9.0, 65.0),
            (104.0, 14.0, 60.0),
            (130.0, 19.0, 55.0),
        ],
        sag: 6.0,
    },
    Piece {
        part: leg,
        rows: &[(134.0, 19.0, 55.0), (146.0, 18.0, 56.0), (157.0, 20.0, 54.0)],
        sag: 4.0,
    },
    Piece {
        part: leg,
        rows: &[
            (161.0, 20.0, 54.0),
            (184.0, 17.0, 57.0),
            (212.0, 20.0, 54.0),
            (236.0, 24.0, 49.0),
            (249.0, 25.0, 48.0),
        ],
        sag: 5.0,
    },
    Piece {
        part: leg,
        rows: &[
            (253.0, 23.0, 50.0),
            (266.0, 22.0, 53.0),
            (279.0, 20.0, 60.0),
            (287.0, 20.0, 64.0),
        ],
        sag: 3.0,
    },
];

/// How high and how wide the figure and its ring are, in its own units.
const HEIGHT: f32 = 618.0;
const WIDTH: f32 = 236.0;
const MIDDLE: f32 = 4.0;

/// The piece's edges at `y`, smooth between its rows.
fn edges(rows: &[(f32, f32, f32)], y: f32) -> (f32, f32) {
    let next = rows
        .iter()
        .position(|r| r.0 >= y)
        .unwrap_or(rows.len() - 1)
        .max(1);
    let (a, b) = (rows[next - 1], rows[next]);
    let before = rows[next.saturating_sub(2)];
    let after = rows[(next + 1).min(rows.len() - 1)];
    let t = ((y - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    // Cubic Hermite, with each row's slope taken from its neighbours.
    let curve = |p0: f32, p1: f32, p2: f32, p3: f32| {
        let step = b.0 - a.0;
        let slope = |lo: f32, hi: f32, over: f32| if over > 0.0 { (hi - lo) / over * step } else { 0.0 };
        let (m1, m2) = (slope(p0, p2, b.0 - before.0), slope(p1, p3, after.0 - a.0));
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * p1
            + (t3 - 2.0 * t2 + t) * m1
            + (3.0 * t2 - 2.0 * t3) * p2
            + (t3 - t2) * m2
    };
    (
        curve(before.1, a.1, b.1, after.1),
        curve(before.2, a.2, b.2, after.2),
    )
}

/// How to draw a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub colour: Color32,
    /// How strongly it is filled, from 0 to 1.
    pub fill: f32,
}

/// The figure as it stands in `rect`: as large as fits.
#[derive(Clone, Copy)]
pub struct Figure {
    centre: Pos2,
    scale: f32,
}

impl Figure {
    pub fn within(rect: Rect) -> Self {
        Self {
            centre: rect.center(),
            scale: (rect.height() / HEIGHT).min(rect.width() / WIDTH),
        }
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.centre + vec2(x, y - MIDDLE) * self.scale
    }

    /// Where a label's line touches a part: its outer edge.
    pub fn anchor(&self, part: Part) -> Pos2 {
        let (x, y) = match part {
            Part::Head => (-36.0, -258.0),
            Part::Torso => (-66.0, -128.0),
            Part::LeftArm => (100.0, -108.0),
            Part::RightArm => (-101.0, -36.0),
            Part::LeftLeg => (62.0, 88.0),
            Part::RightLeg => (-62.0, 88.0),
        };
        self.at(x, y)
    }

    pub fn draw(&self, painter: &Painter, seconds: f64, look: impl Fn(Part) -> Look) {
        self.ring(painter);
        // A light that runs down the figure.
        #[allow(clippy::cast_possible_truncation)]
        let light = -340.0 + 760.0 * (seconds / 5.0).fract() as f32;
        for left in [true, false] {
            for piece in &PIECES {
                self.piece(painter, piece, left, look((piece.part)(left)), light);
            }
        }
        self.visor(painter, look(Part::Head).colour);
    }

    fn piece(&self, painter: &Painter, piece: &Piece, left: bool, look: Look, light: f32) {
        const STEP: f32 = 4.0;
        let side = if left { 1.0 } else { -1.0 };
        let (top, foot) = (piece.rows[0].0, piece.rows[piece.rows.len() - 1].0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let steps = ((foot - top) / STEP).ceil() as u16;
        let ys = (0..=steps).map(|i| top + (foot - top) * f32::from(i) / f32::from(steps));
        let rows: Vec<(f32, f32, f32)> = ys
            .map(|y| {
                let (a, b) = edges(piece.rows, y);
                (y, a, b)
            })
            .collect();
        let glow = |y: f32| (1.0 - (y - light).abs() / 46.0).max(0.0);

        let mut mesh = Mesh::default();
        for (i, &(y, a, b)) in rows.iter().enumerate() {
            let fill = look.colour.gamma_multiply((look.fill + 0.16 * glow(y)).min(1.0));
            mesh.colored_vertex(self.at(a * side, y), fill);
            mesh.colored_vertex(self.at(b * side, y), fill);
            if i > 0 {
                #[allow(clippy::cast_possible_truncation)]
                let n = i as u32 * 2;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        painter.add(mesh);

        let thin = (0.9 * self.scale / 0.5).clamp(0.5, 1.0);
        let wire = |strength: f32| Stroke::new(thin, look.colour.gamma_multiply(strength));
        // Down the piece, closer together towards its edges as on something round.
        let middle = rows.iter().all(|r| r.1.abs() < 0.5);
        let across: &[f32] = if middle {
            &[0.0, 0.38, 0.72]
        } else {
            &[0.18, 0.5, 0.82]
        };
        for part in across {
            let line = rows
                .iter()
                .map(|&(y, a, b)| self.at((a + (b - a) * part) * side, y))
                .collect();
            painter.add(Shape::line(line, wire(0.28)));
        }
        // And round it.
        for &(y, a, b) in rows.iter().skip(2).step_by(3) {
            let ring = (0..=6_u8).map(|i| {
                let t = f32::from(i) / 6.0;
                // A piece on the middle line is half of its ring.
                let u = if middle { t } else { 2.0 * t - 1.0 };
                self.at(
                    (a + (b - a) * t) * side,
                    (y + piece.sag * (1.0 - u * u)).min(foot),
                )
            });
            painter.add(Shape::line(ring.collect(), wire(0.3 + 0.5 * glow(y))));
        }

        // The outline, without the middle line that both halves share.
        let mut outline: Vec<Pos2> = rows.iter().map(|&(y, _, b)| self.at(b * side, y)).collect();
        outline.insert(0, self.at(rows[0].1 * side, top));
        outline.push(self.at(rows[rows.len() - 1].1 * side, foot));
        if !middle {
            outline.extend(rows.iter().rev().map(|&(y, a, _)| self.at(a * side, y)));
        }
        painter.add(Shape::line(
            outline.clone(),
            Stroke::new(4.0, look.colour.gamma_multiply(0.14)),
        ));
        painter.add(Shape::line(
            outline,
            Stroke::new(1.2, look.colour.gamma_multiply(0.9)),
        ));
    }

    fn visor(&self, painter: &Painter, colour: Color32) {
        let points: Vec<Pos2> = [
            (-27.0, -262.0),
            (-14.0, -269.0),
            (14.0, -269.0),
            (27.0, -262.0),
            (23.0, -241.0),
            (0.0, -233.0),
            (-23.0, -241.0),
        ]
        .into_iter()
        .map(|(x, y)| self.at(x, y))
        .collect();
        painter.add(Shape::convex_polygon(
            points,
            colour.gamma_multiply(0.22),
            Stroke::new(1.0, colour.gamma_multiply(0.9)),
        ));
    }

    /// The ring it stands on.
    fn ring(&self, painter: &Painter) {
        for (radius, strength) in [(114.0, 0.8), (92.0, 0.45), (70.0, 0.25)] {
            let line: Vec<Pos2> = (0..48_u8)
                .map(|i| {
                    let angle = f32::from(i) / 48.0 * TAU;
                    self.at(radius * angle.cos(), 288.0 + radius * 0.17 * angle.sin())
                })
                .collect();
            painter.add(Shape::closed_line(
                line,
                Stroke::new(1.2, CYAN.gamma_multiply(strength)),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curves_pass_through_the_rows_and_stay_near_them() {
        for piece in &PIECES {
            for pair in piece.rows.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(b.0 > a.0, "rows go down");
                let (left, right) = edges(piece.rows, b.0);
                assert!((left - b.1).abs() < 0.01 && (right - b.2).abs() < 0.01);
                let (left, right) = edges(piece.rows, f32::midpoint(a.0, b.0));
                assert!(left < right + 0.01, "the edges never cross");
                assert!(right <= a.2.max(b.2) + 4.0 && left >= a.1.min(b.1) - 6.0);
            }
        }
    }

    #[test]
    fn every_part_of_the_body_is_drawn() {
        for part in Part::ALL {
            let drawn = PIECES
                .iter()
                .any(|p| (p.part)(true) == part || (p.part)(false) == part);
            assert!(drawn, "{part:?}");
        }
    }
}
