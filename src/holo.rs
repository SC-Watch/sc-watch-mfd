//! Ships as holograms. A ship's shape is drawn into a picture once, with the lines where its
//! surface turns or ends, and the SHIP page then only shows that picture: a shape of a million
//! triangles costs nothing more than a simple one after that.
//!
//! The space is the page's own: x to the right, y up, and z away from the viewer, where the ship's
//! nose points. The view is from above and behind, a little to the left.

use std::f32::consts::PI;

use eframe::egui::{Color32, ColorImage, Pos2, pos2};

pub type Point = [f32; 3];

/// How a face shines by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shine {
    #[default]
    Hull,
    Glass,
    Engine,
}

/// What a face is part of, for shapes that say so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Panel {
    /// Faces of one panel have no line between them, and those of two always have.
    pub number: u32,
    pub shine: Shine,
}

/// A ship's shape, in triangles.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub points: Vec<Point>,
    pub faces: Vec<[u32; 3]>,
    /// One for each face, or none at all.
    pub panels: Vec<Panel>,
}

/// How long a ship is drawn, or how wide if it is wider: the shield ring is 4.6 across.
const LENGTH: f32 = 3.9;

impl Mesh {
    /// The least and the most of each axis.
    pub fn bounds(&self) -> Option<(Point, Point)> {
        let first = *self.points.first()?;
        Some(
            self.points
                .iter()
                .fold((first, first), |(mut least, mut most), p| {
                    for axis in 0..3 {
                        least[axis] = least[axis].min(p[axis]);
                        most[axis] = most[axis].max(p[axis]);
                    }
                    (least, most)
                }),
        )
    }

    /// Moves the ship to the middle, and sizes it to fit into the shield ring. `None` for one
    /// with no size.
    pub fn fitted(mut self) -> Option<Mesh> {
        let (least, most) = self.bounds()?;
        let size = [0, 1, 2].map(|axis| most[axis] - least[axis]);
        // The ring has less room above and below.
        let largest = size[0].max(size[2]).max(size[1] * 1.8);
        if !largest.is_finite() || largest <= f32::EPSILON {
            return None;
        }
        let grow = LENGTH / largest;
        for p in &mut self.points {
            for axis in 0..3 {
                p[axis] = (p[axis] - f32::midpoint(least[axis], most[axis])) * grow;
            }
        }
        Some(self)
    }
}

const YAW: f32 = -34.0 / 180.0 * PI;
const PITCH: f32 = 27.0 / 180.0 * PI;
/// How far away the viewer is.
const DISTANCE: f32 = 7.0;

/// Where the middle of the hologram is, and how large one unit is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub centre: Pos2,
    pub scale: f32,
}

/// Turns the space to the viewer: z is then the distance from the middle.
fn turned([x, y, z]: Point) -> Point {
    let (x, z) = (x * YAW.cos() + z * YAW.sin(), -x * YAW.sin() + z * YAW.cos());
    [
        x,
        y * PITCH.cos() + z * PITCH.sin(),
        -y * PITCH.sin() + z * PITCH.cos(),
    ]
}

impl Camera {
    fn shown(&self, [x, y, z]: Point) -> Pos2 {
        let near = DISTANCE / (DISTANCE + z) * self.scale;
        pos2(self.centre.x + x * near, self.centre.y - y * near)
    }

    /// Where a point is on the screen.
    pub fn at(&self, point: Point) -> Pos2 {
        self.shown(turned(point))
    }
}

/// Whether a point is behind the middle of the ship.
pub fn is_far(point: Point) -> bool {
    turned(point)[2] > 0.0
}

fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: Point) -> Point {
    let length = dot(a, a).sqrt();
    if length > 0.0 { a.map(|x| x / length) } else { a }
}

/// The direction a face looks in, turned to the viewer.
fn facing([a, b, c]: [Point; 3]) -> Point {
    let (u, v) = (
        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
    );
    let normal = unit([
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ]);
    if dot(normal, [-a[0], -a[1], -DISTANCE - a[2]]) < 0.0 {
        normal.map(|x| -x)
    } else {
        normal
    }
}

/// How many times finer than the picture the ship is drawn, each way.
const FINE: usize = 2;
/// From the upper left, a little in front of the ship.
const LIGHT: Point = [-0.38, 0.86, -0.34];

/// A spot of the finer picture.
#[derive(Clone, Copy)]
struct Spot {
    depth: f32,
    /// The face seen there, plus one.
    face: u32,
}

/// Draws a [`Mesh::fitted`] ship as white light on nothing: the page gives it its colour.
pub fn picture(mesh: &Mesh, size: [usize; 2], camera: Camera) -> ColorImage {
    let (width, height) = (size[0] * FINE, size[1] * FINE);
    #[allow(clippy::cast_precision_loss)]
    let fine = FINE as f32;
    let camera = Camera {
        centre: camera.centre * fine,
        scale: camera.scale * fine,
    };
    let points: Vec<Point> = mesh.points.iter().map(|p| turned(*p)).collect();
    let corners = |face: usize| mesh.faces[face].map(|i| points[i as usize]);
    let empty = Spot {
        depth: f32::MAX,
        face: 0,
    };
    let mut spots = vec![empty; width * height];
    #[allow(clippy::cast_possible_truncation)]
    for face in 0..mesh.faces.len() {
        fill(
            &mut spots,
            [width, height],
            &camera,
            corners(face),
            face as u32 + 1,
        );
    }

    // The faces' directions, row by row: a face covers many spots next to each other.
    let mut directions = vec![[0.0; 3]; width * height];
    for (row, spots) in directions.chunks_mut(width).zip(spots.chunks(width)) {
        let mut last = (0, [0.0; 3]);
        for (direction, spot) in row.iter_mut().zip(spots) {
            if spot.face != 0 && spot.face != last.0 {
                last = (spot.face, facing(corners(spot.face as usize - 1)));
            }
            *direction = last.1;
        }
    }
    let panel = |spot: Spot| mesh.panels.get((spot.face as usize).wrapping_sub(1));
    // How strong a line there is between two spots.
    let line = |a: usize, b: usize| -> f32 {
        let (spot, next) = (spots[a], spots[b]);
        if (spot.face == 0) != (next.face == 0) {
            return 1.0;
        }
        if spot.face == next.face {
            return 0.0;
        }
        if (spot.depth - next.depth).abs() > 0.035 {
            return 0.75;
        }
        let split = panel(spot).map(|p| p.number) != panel(next).map(|p| p.number);
        let turn = dot(directions[a], directions[b]) < 0.86;
        if split {
            0.5
        } else if turn && mesh.panels.is_empty() {
            0.4
        } else {
            0.0
        }
    };

    let mut light = vec![0.0_f32; size[0] * size[1]];
    let mut cover = vec![0.0_f32; size[0] * size[1]];
    for y in 0..height {
        for x in 0..width {
            let here = y * width + x;
            let mut edge = 0.0_f32;
            if x + 1 < width {
                edge = edge.max(line(here, here + 1));
            }
            if y + 1 < height {
                edge = edge.max(line(here, here + width));
            }
            let spot = spots[here];
            if spot.face == 0 && edge == 0.0 {
                continue;
            }
            let shade = if spot.face == 0 {
                0.0
            } else {
                let lit = dot(directions[here], LIGHT).max(0.0);
                match panel(spot).map(|p| p.shine) {
                    Some(Shine::Engine) => 0.95,
                    Some(Shine::Glass) => 0.42 + 0.38 * lit,
                    _ => 0.12 + 0.34 * lit,
                }
            };
            let into = y / FINE * size[0] + x / FINE;
            light[into] += (shade + edge * 0.8).min(1.0);
            cover[into] += 1.0;
        }
    }
    let share = 1.0 / (fine * fine);
    let pixels = light
        .into_iter()
        .zip(cover)
        .map(|(light, cover)| {
            let [light, cover] = [light, cover].map(|x| {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let byte = (x * share * 255.0).round() as u8;
                byte
            });
            Color32::from_rgba_premultiplied(light, light, light, cover)
        })
        .collect();
    ColorImage::new(size, pixels)
}

/// Draws one face where it is the nearest so far.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn fill(spots: &mut [Spot], [width, height]: [usize; 2], camera: &Camera, corners: [Point; 3], face: u32) {
    let [a, b, c] = corners.map(|p| camera.shown(p));
    let (ab, ac) = (b - a, c - a);
    let area = ab.x * ac.y - ac.x * ab.y;
    if area == 0.0 || !area.is_finite() {
        return;
    }
    let range = |a: f32, b: f32, c: f32, end: usize| {
        let least = a.min(b).min(c).floor().max(0.0) as usize;
        let most = (a.max(b).max(c).ceil().max(0.0) as usize).min(end);
        least..most
    };
    let depth = corners.map(|p| p[2]);
    for y in range(a.y, b.y, c.y, height) {
        for x in range(a.x, b.x, c.x, width) {
            let from = pos2(x as f32 + 0.5, y as f32 + 0.5) - a;
            let to_b = (from.x * ac.y - ac.x * from.y) / area;
            let to_c = (ab.x * from.y - from.x * ab.y) / area;
            if to_b < 0.0 || to_c < 0.0 || to_b + to_c > 1.0 {
                continue;
            }
            let depth = depth[0] + to_b * (depth[1] - depth[0]) + to_c * (depth[2] - depth[0]);
            let spot = &mut spots[y * width + x];
            if depth < spot.depth {
                *spot = Spot { depth, face };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box from -1 to 1 but twice as long.
    fn block() -> Mesh {
        let points = (0..8)
            .map(|i| {
                let side = |bit: u32| if i >> bit & 1 == 0 { -1.0 } else { 1.0 };
                [side(0), side(1), side(2) * 2.0 + 5.0]
            })
            .collect();
        let sides = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        Mesh {
            points,
            faces: sides
                .iter()
                .flat_map(|s| [[s[0], s[1], s[2]], [s[0], s[2], s[3]]])
                .collect(),
            panels: Vec::new(),
        }
    }

    #[test]
    fn a_ship_is_moved_to_the_middle_and_sized() {
        let mesh = block().fitted().expect("it has a size");
        let (least, most) = mesh.bounds().expect("points");
        assert!((most[2] - LENGTH / 2.0).abs() < 0.001 && (least[2] + LENGTH / 2.0).abs() < 0.001);
        assert!((most[0] - LENGTH / 4.0).abs() < 0.001);
        assert!(Mesh::default().fitted().is_none());
        let point = Mesh {
            points: vec![[1.0; 3]; 3],
            faces: vec![[0, 1, 2]],
            panels: Vec::new(),
        };
        assert!(point.fitted().is_none(), "no size");
    }

    #[test]
    fn the_nose_points_away_and_right_stays_right() {
        let camera = Camera {
            centre: pos2(100.0, 100.0),
            scale: 40.0,
        };
        assert_eq!(camera.at([0.0; 3]), pos2(100.0, 100.0));
        let (nose, tail) = (camera.at([0.0, 0.0, 2.0]), camera.at([0.0, 0.0, -2.0]));
        assert!(
            nose.y < tail.y && nose.x < tail.x,
            "seen from behind, on the left"
        );
        assert!(camera.at([1.0, 0.0, 0.0]).x > 100.0);
        assert!(camera.at([0.0, 1.0, 0.0]).y < 100.0);
        assert!(is_far([0.0, 0.0, 1.0]) && !is_far([0.0, 0.0, -1.0]));
    }

    #[test]
    fn a_picture_has_the_ship_in_the_middle_and_nothing_at_the_edges() {
        let mesh = block().fitted().expect("a size");
        let camera = Camera {
            centre: pos2(100.0, 60.0),
            scale: 25.0,
        };
        let picture = picture(&mesh, [200, 120], camera);
        let at = |x: usize, y: usize| picture.pixels[y * 200 + x];
        assert_eq!(at(100, 60).a(), 255);
        assert!(at(100, 60).r() > 0);
        assert_eq!(at(2, 2), Color32::TRANSPARENT);
        assert_eq!(at(197, 117), Color32::TRANSPARENT);
    }

    #[test]
    fn faces_off_the_screen_and_broken_ones_are_no_trouble() {
        let mesh = Mesh {
            points: vec![
                [-90.0, 0.0, 0.0],
                [90.0, 0.0, 0.0],
                [0.0, f32::NAN, 0.0],
                [0.0, 90.0, 0.0],
            ],
            faces: vec![[0, 1, 2], [0, 1, 3], [0, 0, 0]],
            panels: Vec::new(),
        };
        let camera = Camera {
            centre: pos2(10.0, 10.0),
            scale: 10.0,
        };
        assert_eq!(picture(&mesh, [20, 20], camera).pixels.len(), 400);
        assert_eq!(picture(&Mesh::default(), [20, 20], camera).pixels.len(), 400);
    }
}
