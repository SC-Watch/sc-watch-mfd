//! The MFD's own ship shapes: a handful of made-up hulls, each stretched to the proportions of the
//! ship the player is in. They are drawn from the numbers in this file; none of it is the game's
//! artwork.

use std::f32::consts::TAU;

use sc_telemetry_proto::v1::VehicleType;

use crate::holo::{Mesh, Panel, Point, Shine};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hull {
    /// A nose, two wings and two engines.
    Fighter,
    /// A cabin between two large engine pods.
    Twin,
    /// A cabin, a long hold and an engine block.
    Hauler,
    /// A long hull with a tower.
    Capital,
    Rover,
    Bike,
}

/// Length, beam and height in metres, as RSI publishes them in its ship list, read on 2026-12-27
/// (with length and height the right way round where the list has them swapped). They only set the
/// proportions.
type Size = (f32, f32, f32);

/// Part of the class name, the shape and the size. The first that fits counts.
#[rustfmt::skip]
const SHIPS: &[(&str, Hull, Size)] = &[
    ("avenger", Hull::Fighter, (20.0, 15.0, 6.5)),
    ("eclipse", Hull::Fighter, (24.5, 24.5, 5.0)),
    ("gladius", Hull::Fighter, (21.0, 17.5, 5.5)),
    ("hammerhead", Hull::Capital, (120.0, 72.0, 16.0)),
    ("idris", Hull::Capital, (243.0, 127.0, 57.5)),
    ("javelin", Hull::Capital, (475.0, 210.0, 85.0)),
    ("nautilus", Hull::Capital, (125.0, 72.0, 21.6)),
    ("reclaimer", Hull::Twin, (160.0, 120.0, 55.0)),
    ("redeemer", Hull::Twin, (51.0, 25.0, 14.0)),
    ("retaliator", Hull::Twin, (70.5, 44.0, 13.5)),
    ("sabre", Hull::Fighter, (24.5, 24.5, 5.0)),
    ("tiburon", Hull::Capital, (121.0, 68.0, 20.0)),
    ("vanguard", Hull::Twin, (48.0, 40.0, 9.5)),
    ("vulcan", Hull::Hauler, (38.5, 16.5, 10.0)),
    ("arrow", Hull::Fighter, (17.25, 12.25, 4.5)),
    ("asgard", Hull::Twin, (48.0, 38.0, 12.0)),
    ("pisces", Hull::Twin, (16.0, 12.0, 8.0)),
    ("carrack", Hull::Capital, (126.0, 74.0, 30.0)),
    ("crucible", Hull::Hauler, (90.0, 50.0, 20.0)),
    ("mk2_hornet", Hull::Fighter, (22.5, 22.0, 6.5)),
    ("hornet", Hull::Fighter, (28.25, 25.5, 7.5)),
    ("lightning", Hull::Fighter, (26.0, 25.0, 8.0)),
    ("gladiator", Hull::Fighter, (22.75, 21.0, 6.0)),
    ("ballista", Hull::Rover, (17.0, 7.0, 5.5)),
    ("centurion", Hull::Rover, (17.0, 7.0, 5.5)),
    ("spartan", Hull::Rover, (17.0, 7.0, 5.5)),
    ("auxilia", Hull::Rover, (17.0, 7.0, 5.5)),
    ("hawk", Hull::Fighter, (23.0, 17.0, 8.0)),
    ("hurricane", Hull::Fighter, (24.0, 18.5, 6.5)),
    ("legionnaire", Hull::Twin, (32.0, 24.0, 13.0)),
    ("liberator", Hull::Capital, (119.0, 67.0, 25.0)),
    ("paladin", Hull::Twin, (53.0, 37.5, 13.6)),
    ("terrapin", Hull::Twin, (20.0, 16.5, 7.5)),
    ("valkyrie", Hull::Twin, (48.0, 38.0, 12.0)),
    ("mole", Hull::Hauler, (45.0, 26.0, 15.0)),
    ("moth", Hull::Hauler, (45.0, 26.0, 15.0)),
    ("csv", Hull::Rover, (8.75, 6.0, 3.5)),
    ("mpuv", Hull::Hauler, (10.5, 9.0, 5.5)),
    ("raft", Hull::Hauler, (39.5, 23.0, 12.0)),
    ("srv", Hull::Hauler, (31.5, 21.5, 9.5)),
    ("defender", Hull::Fighter, (24.5, 24.5, 5.0)),
    ("merchantman", Hull::Capital, (160.0, 160.0, 65.0)),
    ("hoverquad", Hull::Bike, (5.15, 1.45, 1.32)),
    ("mustang", Hull::Fighter, (21.5, 18.0, 9.0)),
    ("nomad", Hull::Twin, (19.0, 27.0, 10.0)),
    ("spirit", Hull::Twin, (44.0, 47.5, 10.0)),
    ("starlifter", Hull::Twin, (70.0, 94.0, 23.0)),
    ("hercules", Hull::Twin, (70.0, 94.0, 23.0)),
    ("starfighter", Hull::Fighter, (27.0, 30.0, 6.0)),
    ("ares", Hull::Fighter, (27.0, 30.0, 6.0)),
    ("genesis", Hull::Twin, (85.0, 80.0, 25.0)),
    ("intrepid", Hull::Twin, (23.07, 20.18, 6.13)),
    ("star_runner", Hull::Twin, (51.0, 55.0, 19.0)),
    ("starrunner", Hull::Twin, (51.0, 55.0, 19.0)),
    ("mercury", Hull::Twin, (51.0, 55.0, 19.0)),
    ("buccaneer", Hull::Fighter, (15.25, 16.75, 5.5)),
    ("caterpillar", Hull::Hauler, (111.5, 39.5, 13.4)),
    ("command_module", Hull::Hauler, (26.0, 14.0, 8.0)),
    ("clipper", Hull::Twin, (26.5, 21.0, 18.0)),
    ("corsair", Hull::Twin, (53.0, 30.0, 25.0)),
    ("cutlass", Hull::Twin, (37.5, 26.5, 11.5)),
    ("cutter", Hull::Twin, (20.0, 16.0, 6.0)),
    ("dragonfly", Hull::Bike, (7.0, 2.5, 2.0)),
    ("golem", Hull::Hauler, (15.5, 7.0, 5.0)),
    ("herald", Hull::Fighter, (24.75, 12.5, 9.0)),
    ("ironclad", Hull::Hauler, (117.0, 50.0, 25.0)),
    ("kraken", Hull::Capital, (270.0, 104.0, 64.0)),
    ("marauder", Hull::Fighter, (20.0, 19.0, 6.0)),
    ("mule", Hull::Rover, (8.75, 6.0, 3.5)),
    ("pitbull", Hull::Fighter, (6.0, 6.0, 3.0)),
    ("vulture", Hull::Hauler, (34.0, 16.0, 9.0)),
    ("blade", Hull::Fighter, (20.5, 16.5, 5.5)),
    ("glaive", Hull::Fighter, (33.0, 24.0, 9.0)),
    ("scythe", Hull::Fighter, (33.0, 24.0, 9.0)),
    ("prowler", Hull::Twin, (34.0, 32.0, 15.0)),
    ("stinger", Hull::Fighter, (36.0, 32.0, 11.0)),
    ("talon", Hull::Fighter, (24.0, 15.0, 8.0)),
    ("hyun", Hull::Hauler, (36.8, 22.6, 31.9)),
    ("railen", Hull::Hauler, (67.0, 53.0, 52.0)),
    ("tyilui", Hull::Hauler, (67.25, 58.75, 52.0)),
    ("syulen", Hull::Fighter, (28.0, 25.0, 16.0)),
    ("basher", Hull::Fighter, (13.7, 11.3, 4.5)),
    ("shiv", Hull::Twin, (37.5, 26.5, 11.5)),
    ("mdc", Hull::Rover, (7.15, 5.25, 5.2)),
    ("mfc", Hull::Rover, (7.15, 5.25, 3.9)),
    ("mtc", Hull::Rover, (8.75, 6.0, 5.0)),
    ("ptv", Hull::Rover, (3.5, 2.5, 2.2)),
    ("roc", Hull::Rover, (6.0, 3.9, 3.5)),
    ("stv", Hull::Rover, (8.75, 6.0, 3.5)),
    ("utv", Hull::Rover, (4.0, 2.6, 2.5)),
    ("wolf", Hull::Fighter, (21.5, 10.5, 4.2)),
    ("merlin", Hull::Fighter, (12.0, 7.75, 3.25)),
    ("archimedes", Hull::Fighter, (12.0, 7.75, 3.25)),
    ("stingray", Hull::Fighter, (20.4, 15.1, 8.2)),
    ("endeavor", Hull::Capital, (200.0, 48.0, 20.0)),
    ("expanse", Hull::Hauler, (35.5, 21.2, 10.7)),
    ("fortune", Hull::Hauler, (26.5, 16.5, 8.0)),
    ("freelancer_max", Hull::Twin, (38.0, 34.0, 9.5)),
    ("freelancer", Hull::Twin, (38.0, 23.5, 9.5)),
    ("hull_a", Hull::Hauler, (30.0, 12.5, 8.0)),
    ("hull_b", Hull::Hauler, (71.0, 16.7, 10.7)),
    ("hull_c", Hull::Hauler, (91.2, 36.1, 26.3)),
    ("hull_d", Hull::Hauler, (209.0, 70.0, 70.0)),
    ("hull_e", Hull::Hauler, (372.0, 104.0, 104.0)),
    ("odyssey", Hull::Capital, (140.0, 90.0, 35.0)),
    ("prospector", Hull::Hauler, (26.5, 16.5, 8.0)),
    ("raptor", Hull::Rover, (3.5, 2.5, 2.2)),
    ("reliant", Hull::Fighter, (14.75, 28.5, 4.5)),
    ("starfarer", Hull::Hauler, (102.0, 48.5, 24.5)),
    ("starlancer_tac", Hull::Twin, (90.0, 60.0, 20.0)),
    ("starlancer", Hull::Twin, (83.0, 52.0, 16.0)),
    ("starlite", Hull::Twin, (32.0, 19.9, 9.1)),
    ("fury", Hull::Fighter, (7.0, 5.4, 2.6)),
    ("guardian", Hull::Fighter, (24.3, 16.3, 9.1)),
    ("pulse", Hull::Bike, (3.5, 1.5, 2.5)),
    ("razor", Hull::Fighter, (12.5, 9.0, 3.0)),
    ("100i", Hull::Fighter, (19.0, 12.0, 5.0)),
    ("125a", Hull::Fighter, (19.0, 12.0, 5.0)),
    ("135c", Hull::Fighter, (19.0, 12.0, 5.0)),
    ("300i", Hull::Fighter, (27.0, 17.0, 8.0)),
    ("315p", Hull::Fighter, (27.0, 17.0, 8.0)),
    ("325a", Hull::Fighter, (27.5, 17.0, 8.0)),
    ("350r", Hull::Fighter, (27.0, 17.0, 8.0)),
    ("400i", Hull::Twin, (56.0, 32.0, 12.5)),
    ("600i", Hull::Twin, (91.5, 52.0, 17.0)),
    ("85x", Hull::Fighter, (13.5, 14.0, 4.0)),
    ("890", Hull::Capital, (210.0, 80.0, 45.0)),
    ("g12", Hull::Rover, (7.2, 5.8, 2.7)),
    ("m50", Hull::Fighter, (11.5, 11.0, 3.5)),
    ("m60", Hull::Fighter, (11.5, 11.0, 3.5)),
    ("m80", Hull::Fighter, (11.5, 11.0, 3.5)),
    ("orig_x1", Hull::Bike, (5.19, 1.55, 1.87)),
    ("apollo", Hull::Twin, (54.0, 73.0, 14.0)),
    ("arrastra", Hull::Hauler, (124.0, 64.0, 21.0)),
    ("aurora_mk2", Hull::Fighter, (27.4, 27.7, 8.0)),
    ("aurora", Hull::Fighter, (19.0, 8.75, 4.5)),
    ("constellation_mk5", Hull::Twin, (82.5, 47.5, 20.25)),
    ("constellation_taurus", Hull::Twin, (69.0, 28.6, 16.3)),
    ("constellation", Hull::Twin, (62.0, 26.6, 16.3)),
    ("galaxy", Hull::Capital, (110.0, 60.0, 25.0)),
    ("hermes", Hull::Twin, (58.0, 73.0, 14.0)),
    ("lynx", Hull::Rover, (7.75, 5.7, 3.5)),
    ("mantis", Hull::Fighter, (30.0, 17.0, 7.5)),
    ("meteor", Hull::Fighter, (30.0, 17.0, 7.5)),
    ("orion", Hull::Capital, (170.0, 50.0, 50.0)),
    ("perseus", Hull::Capital, (100.0, 50.0, 25.0)),
    ("polaris", Hull::Capital, (181.0, 87.0, 40.0)),
    ("salvation", Hull::Hauler, (14.5, 8.5, 4.0)),
    ("scorpius", Hull::Fighter, (32.0, 24.0, 13.0)),
    ("skylark", Hull::Fighter, (7.0, 6.5, 3.5)),
    ("ursa", Hull::Rover, (8.75, 6.0, 3.5)),
    ("zeus", Hull::Twin, (46.0, 35.0, 9.0)),
    ("cyclone", Hull::Rover, (8.75, 6.0, 3.5)),
    ("nova", Hull::Rover, (20.0, 12.0, 11.0)),
    ("ranger", Hull::Bike, (3.7, 2.0, 2.0)),
    ("storm", Hull::Rover, (10.25, 7.65, 4.0)),
    ("nox", Hull::Bike, (5.15, 1.45, 1.32)),
    ("khartu", Hull::Fighter, (32.0, 13.5, 8.75)),
    ("xian_scout", Hull::Fighter, (32.0, 13.5, 8.75)),
    ("santokyai", Hull::Fighter, (24.0, 23.0, 23.0)),
];

/// The shape for a ship, and its proportions if they are known.
fn choose(class: &str, kind: VehicleType) -> (Hull, Option<Size>) {
    let mut class = class.to_ascii_lowercase();
    // Its variant's name comes between: ANVL_Hornet_F7A_Mk2.
    if class.contains("hornet") && class.contains("mk2") {
        "mk2_hornet".clone_into(&mut class);
    }
    if let Some(&(_, hull, size)) = SHIPS.iter().find(|(part, ..)| class.contains(part)) {
        return (hull, Some(size));
    }
    let hull = match kind {
        VehicleType::Ground => Hull::Rover,
        VehicleType::Gravlev => Hull::Bike,
        VehicleType::Boat => Hull::Capital,
        VehicleType::Spaceship | VehicleType::Unspecified => Hull::Fighter,
    };
    (hull, None)
}

/// The MFD's own shape for a ship.
pub fn shape(class: &str, kind: VehicleType) -> Mesh {
    let (hull, size) = choose(class, kind);
    let mut mesh = build(hull);
    if let (Some((length, beam, height)), Some((least, most))) = (size, mesh.bounds()) {
        let wanted = [beam, height, length];
        for p in &mut mesh.points {
            for axis in 0..3 {
                p[axis] *= wanted[axis] / (most[axis] - least[axis]);
            }
        }
    }
    mesh.fitted().unwrap_or_default()
}

/// Puts a hull together out of tubes and plates.
#[derive(Default)]
struct Yard {
    mesh: Mesh,
    panels: u32,
}

/// A slice across a tube: how far along it is, its middle, and half its width and height.
type Slice = (f32, f32, f32, f32, f32);

/// How a tube is made of its slices.
#[derive(Clone, Copy)]
struct Tube {
    sides: u16,
    /// 2 is round, more is squarer.
    square: f32,
    shine: Shine,
    /// How its first end shines: an engine's, say.
    first: Shine,
}

const BODY: Tube = Tube {
    sides: 12,
    square: 2.6,
    shine: Shine::Hull,
    first: Shine::Hull,
};
const BOX: Tube = Tube {
    sides: 12,
    square: 7.0,
    ..BODY
};
const POD: Tube = Tube {
    sides: 10,
    square: 2.3,
    first: Shine::Engine,
    ..BODY
};
const GLASS: Tube = Tube {
    sides: 10,
    square: 2.3,
    shine: Shine::Glass,
    first: Shine::Glass,
};
const ROUND: Tube = Tube {
    sides: 14,
    square: 2.0,
    ..BODY
};

impl Yard {
    fn panel(&mut self, corners: &[Point], shine: Shine) {
        let Ok(first) = u32::try_from(self.mesh.points.len()) else {
            return;
        };
        self.panels += 1;
        self.mesh.points.extend_from_slice(corners);
        for i in 2..u32::try_from(corners.len()).unwrap_or(0) {
            self.mesh.faces.push([first, first + i - 1, first + i]);
            self.mesh.panels.push(Panel {
                number: self.panels,
                shine,
            });
        }
    }

    /// A tube along an axis: `turn` puts a place (across, up, along) into the ship.
    fn along(&mut self, slices: &[Slice], tube: Tube, turn: impl Fn(Point) -> Point) {
        let rings: Vec<Vec<Point>> = slices
            .iter()
            .map(|&(along, x, y, width, height)| {
                (0..tube.sides)
                    .map(|i| {
                        let angle = (f32::from(i) + 0.5) / f32::from(tube.sides) * TAU;
                        let out = |a: f32| a.abs().powf(2.0 / tube.square).copysign(a);
                        turn([x + width * out(angle.cos()), y + height * out(angle.sin()), along])
                    })
                    .collect()
            })
            .collect();
        for pair in rings.windows(2) {
            for i in 0..pair[0].len() {
                let j = (i + 1) % pair[0].len();
                self.panel(&[pair[0][i], pair[0][j], pair[1][j], pair[1][i]], tube.shine);
            }
        }
        if let (Some(first), Some(last)) = (rings.first(), rings.last()) {
            self.panel(first, tube.first);
            self.panel(last, tube.shine);
        }
    }

    /// A tube along the ship.
    fn tube(&mut self, slices: &[Slice], tube: Tube) {
        self.along(slices, tube, |p| p);
    }

    /// The same on both sides of the ship.
    fn tubes(&mut self, slices: &[Slice], tube: Tube) {
        self.along(slices, tube, |p| p);
        self.along(slices, tube, |[x, y, z]| [-x, y, z]);
    }

    /// A plate `thick` thick with these corners, on both sides of the ship.
    fn plates(&mut self, corners: &[Point], thick: f32) {
        for side in [1.0, -1.0] {
            let corners: Vec<Point> = corners.iter().map(|&[x, y, z]| [x * side, y, z]).collect();
            self.plate(&corners, thick);
        }
    }

    fn plate(&mut self, corners: &[Point], thick: f32) {
        let [a, b, c] = [corners[0], corners[1], corners[2]];
        let minus = |a: Point, b: Point| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        let (u, v) = (minus(b, a), minus(c, a));
        let across = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = across.iter().map(|x| x * x).sum::<f32>().sqrt().max(f32::EPSILON);
        let moved = |by: f32| -> Vec<Point> {
            corners
                .iter()
                .map(|p| [0, 1, 2].map(|i| p[i] + across[i] / length * by))
                .collect()
        };
        let (top, foot) = (moved(thick / 2.0), moved(-thick / 2.0));
        self.panel(&top, Shine::Hull);
        self.panel(&foot, Shine::Hull);
        for i in 0..corners.len() {
            let j = (i + 1) % corners.len();
            self.panel(&[top[i], top[j], foot[j], foot[i]], Shine::Hull);
        }
    }
}

fn build(hull: Hull) -> Mesh {
    let mut yard = Yard::default();
    match hull {
        Hull::Fighter => fighter(&mut yard),
        Hull::Twin => twin(&mut yard),
        Hull::Hauler => hauler(&mut yard),
        Hull::Capital => capital(&mut yard),
        Hull::Rover => rover(&mut yard),
        Hull::Bike => bike(&mut yard),
    }
    yard.mesh
}

#[rustfmt::skip]
fn fighter(y: &mut Yard) {
    y.tube(&[(-1.25, 0.0, 0.02, 0.20, 0.17), (-0.9, 0.0, 0.03, 0.30, 0.22), (-0.3, 0.0, 0.04, 0.33, 0.24), (0.35, 0.0, 0.02, 0.27, 0.2), (0.95, 0.0, -0.03, 0.17, 0.13), (1.5, 0.0, -0.07, 0.06, 0.05)], BODY);
    y.tube(&[(-0.25, 0.0, 0.24, 0.10, 0.03), (0.0, 0.0, 0.27, 0.15, 0.11), (0.3, 0.0, 0.23, 0.15, 0.11), (0.62, 0.0, 0.12, 0.09, 0.07), (0.85, 0.0, 0.05, 0.03, 0.03)], GLASS);
    y.tubes(&[(-1.45, 0.52, 0.0, 0.12, 0.12), (-1.3, 0.52, 0.0, 0.16, 0.16), (-0.6, 0.5, 0.0, 0.17, 0.17), (0.05, 0.47, -0.01, 0.13, 0.13), (0.3, 0.46, -0.02, 0.09, 0.09)], POD);
    y.plates(&[[0.62, -0.01, -0.95], [1.0, -0.06, -1.05], [1.85, -0.2, -0.95], [1.9, -0.21, -0.55], [1.05, -0.06, 0.05], [0.6, 0.0, 0.12]], 0.05);
    y.plates(&[[0.36, 0.12, -1.4], [0.58, 0.72, -1.62], [0.6, 0.74, -1.32], [0.42, 0.15, -0.65]], 0.04);
    y.tubes(&[(-1.0, 1.88, -0.2, 0.045, 0.045), (-0.2, 1.9, -0.2, 0.05, 0.05), (0.35, 1.9, -0.2, 0.022, 0.022)], ROUND);
    y.tubes(&[(-0.1, 0.98, -0.09, 0.05, 0.05), (0.62, 0.98, -0.09, 0.02, 0.02)], ROUND);
}

#[rustfmt::skip]
fn twin(y: &mut Yard) {
    y.tube(&[(-1.35, 0.0, 0.06, 0.34, 0.20), (-1.1, 0.0, 0.05, 0.44, 0.27), (0.1, 0.0, 0.04, 0.46, 0.28), (0.75, 0.0, 0.0, 0.40, 0.24), (1.3, 0.0, -0.05, 0.27, 0.16), (1.7, 0.0, -0.09, 0.12, 0.07)], Tube { square: 4.0, ..BODY });
    // The cockpit, and a dorsal turret.
    y.tube(&[(0.62, 0.0, 0.18, 0.24, 0.06), (0.85, 0.0, 0.17, 0.27, 0.12), (1.2, 0.0, 0.07, 0.21, 0.10), (1.5, 0.0, -0.01, 0.11, 0.05)], GLASS);
    y.tube(&[(-0.62, 0.0, 0.34, 0.12, 0.05), (-0.45, 0.0, 0.36, 0.16, 0.09), (-0.22, 0.0, 0.35, 0.12, 0.05)], BODY);
    // The engine pods, on short wings.
    y.tubes(&[(-1.55, 1.08, 0.05, 0.20, 0.20), (-1.35, 1.08, 0.05, 0.27, 0.27), (-0.5, 1.08, 0.04, 0.30, 0.30), (0.1, 1.06, 0.02, 0.24, 0.24), (0.3, 1.05, 0.01, 0.15, 0.15)], POD);
    y.plates(&[[0.40, 0.08, -1.0], [0.86, 0.06, -1.05], [0.86, 0.04, -0.1], [0.40, 0.06, 0.25]], 0.09);
    y.plates(&[[1.3, 0.06, -1.2], [1.78, -0.12, -1.35], [1.8, -0.12, -0.95], [1.32, 0.05, -0.3]], 0.05);
    y.plates(&[[1.05, 0.28, -1.35], [1.16, 0.74, -1.6], [1.18, 0.75, -1.28], [1.08, 0.3, -0.6]], 0.05);
    y.plates(&[[0.36, -0.02, 0.8], [0.74, -0.06, 0.72], [0.74, -0.06, 0.95], [0.32, -0.02, 1.2]], 0.04);
    y.tubes(&[(0.5, 0.52, -0.16, 0.05, 0.05), (1.3, 0.52, -0.16, 0.02, 0.02)], ROUND);
}

#[rustfmt::skip]
fn hauler(y: &mut Yard) {
    // The cabin.
    y.tube(&[(1.0, 0.0, 0.05, 0.36, 0.30), (1.25, 0.0, 0.03, 0.42, 0.32), (1.55, 0.0, -0.02, 0.36, 0.25), (1.85, 0.0, -0.08, 0.20, 0.13)], Tube { square: 4.0, ..BODY });
    y.tube(&[(1.3, 0.0, 0.26, 0.24, 0.06), (1.48, 0.0, 0.2, 0.27, 0.1), (1.7, 0.0, 0.05, 0.18, 0.09)], GLASS);
    // The spine, and what it carries.
    y.tube(&[(-1.2, 0.0, 0.1, 0.16, 0.16), (1.05, 0.0, 0.1, 0.16, 0.16)], BOX);
    for i in 0..4_u8 {
        let from = -1.05 + 0.51 * f32::from(i);
        y.tubes(&[(from, 0.38, -0.02, 0.33, 0.33), (from + 0.45, 0.38, -0.02, 0.33, 0.33)], BOX);
    }
    // The engine block.
    y.tube(&[(-1.6, 0.0, 0.06, 0.52, 0.32), (-1.45, 0.0, 0.06, 0.62, 0.38), (-1.1, 0.0, 0.05, 0.58, 0.36)], Tube { square: 5.0, ..BODY });
    y.tubes(&[(-1.82, 0.28, 0.06, 0.15, 0.15), (-1.55, 0.28, 0.06, 0.20, 0.20)], POD);
    y.tubes(&[(-1.75, 0.82, 0.08, 0.15, 0.15), (-1.55, 0.82, 0.08, 0.20, 0.20), (-1.0, 0.82, 0.06, 0.17, 0.17), (-0.8, 0.82, 0.05, 0.10, 0.10)], POD);
    y.plates(&[[0.5, 0.36, -1.55], [0.62, 0.72, -1.72], [0.64, 0.73, -1.45], [0.52, 0.38, -1.1]], 0.05);
}

#[rustfmt::skip]
fn capital(y: &mut Yard) {
    y.tube(&[(-1.7, 0.0, 0.0, 0.34, 0.15), (-1.5, 0.0, 0.0, 0.44, 0.19), (-0.7, 0.0, 0.0, 0.48, 0.2), (0.3, 0.0, 0.0, 0.36, 0.17), (1.2, 0.0, -0.02, 0.24, 0.12), (1.85, 0.0, -0.05, 0.10, 0.05)], Tube { square: 3.6, ..BODY });
    // The upper deck and the tower with its windows.
    y.tube(&[(-1.4, 0.0, 0.2, 0.22, 0.06), (-0.4, 0.0, 0.2, 0.24, 0.07), (0.6, 0.0, 0.16, 0.13, 0.05)], BOX);
    y.tube(&[(-1.05, 0.0, 0.32, 0.12, 0.08), (-0.75, 0.0, 0.34, 0.15, 0.1), (-0.5, 0.0, 0.31, 0.11, 0.06)], BOX);
    y.tube(&[(-0.52, 0.0, 0.35, 0.11, 0.025), (-0.45, 0.0, 0.34, 0.1, 0.022)], Tube { shine: Shine::Glass, first: Shine::Glass, ..BOX });
    y.plate(&[[0.0, 0.42, -0.95], [0.0, 0.62, -1.0], [0.0, 0.62, -0.92], [0.0, 0.42, -0.75]], 0.02);
    // Wings of armour along the sides, with engines at their ends.
    y.tubes(&[(-1.45, 0.66, -0.02, 0.17, 0.11), (-0.8, 0.68, -0.02, 0.2, 0.12), (0.2, 0.55, -0.02, 0.13, 0.09), (0.9, 0.38, -0.03, 0.05, 0.05)], Tube { square: 3.6, ..BODY });
    y.tubes(&[(-1.72, 0.66, -0.02, 0.10, 0.085), (-1.45, 0.66, -0.02, 0.14, 0.11)], POD);
    y.tubes(&[(-1.92, 0.18, 0.0, 0.12, 0.10), (-1.68, 0.18, 0.0, 0.15, 0.13)], POD);
    y.plates(&[[0.82, 0.0, -1.35], [1.02, -0.06, -1.5], [1.03, -0.06, -1.15], [0.84, 0.0, -0.5]], 0.04);
    // Turrets.
    for (z, x, up) in [(0.55, 0.0, 0.21), (-0.2, 0.33, 0.19), (-1.25, 0.33, 0.21)] {
        let slices = [(up - 0.02, x, -z, 0.075, 0.075), (up + 0.05, x, -z, 0.055, 0.055)];
        for side in [1.0, -1.0] {
            y.along(&slices, ROUND, |[x, z, up]| [x * side, up, -z]);
        }
        y.tubes(&[(z, x + 0.02, up + 0.02, 0.012, 0.012), (z + 0.2, x + 0.02, up + 0.02, 0.01, 0.01)], ROUND);
    }
}

#[rustfmt::skip]
fn rover(y: &mut Yard) {
    y.tube(&[(-1.6, 0.0, 0.12, 0.56, 0.26), (-1.4, 0.0, 0.14, 0.66, 0.34), (0.5, 0.0, 0.14, 0.66, 0.34), (0.95, 0.0, 0.05, 0.60, 0.25), (1.6, 0.0, -0.05, 0.46, 0.13)], BOX);
    y.tube(&[(0.42, 0.0, 0.42, 0.50, 0.05), (0.55, 0.0, 0.36, 0.52, 0.12), (1.0, 0.0, 0.2, 0.46, 0.1)], Tube { square: 5.0, ..GLASS });
    y.tube(&[(-1.3, 0.0, 0.52, 0.42, 0.06), (0.2, 0.0, 0.52, 0.42, 0.06)], BOX);
    // Wheels, whose tubes run across.
    for z in [-1.1, 0.0, 1.1] {
        let slices = [(0.62, z, -0.22, 0.28, 0.28), (0.68, z, -0.22, 0.36, 0.36), (0.94, z, -0.22, 0.36, 0.36), (1.0, z, -0.22, 0.26, 0.26)];
        for side in [1.0, -1.0] {
            y.along(&slices, ROUND, |[z, y, x]| [x * side, y, z]);
        }
    }
}

#[rustfmt::skip]
fn bike(y: &mut Yard) {
    y.tube(&[(-1.5, 0.0, 0.1, 0.16, 0.10), (-1.0, 0.0, 0.12, 0.24, 0.17), (-0.2, 0.0, 0.04, 0.20, 0.16), (0.5, 0.0, 0.1, 0.22, 0.19), (1.1, 0.0, 0.02, 0.16, 0.12), (1.6, 0.0, -0.05, 0.05, 0.04)], BODY);
    y.tube(&[(0.4, 0.0, 0.3, 0.12, 0.03), (0.6, 0.0, 0.3, 0.15, 0.1), (0.95, 0.0, 0.16, 0.09, 0.05)], GLASS);
    y.tubes(&[(0.24, 0.3, 0.25, 0.03, 0.03), (0.42, 0.2, 0.25, 0.03, 0.03), (0.6, 0.1, 0.22, 0.03, 0.03)], ROUND);
    // The pods it floats on.
    y.tubes(&[(-1.75, 0.40, -0.04, 0.11, 0.09), (-1.55, 0.40, -0.04, 0.16, 0.13), (-0.7, 0.40, -0.05, 0.14, 0.11), (-0.45, 0.39, -0.06, 0.07, 0.05)], POD);
    y.tubes(&[(0.55, 0.34, -0.1, 0.10, 0.08), (0.8, 0.34, -0.1, 0.13, 0.10), (1.55, 0.27, -0.12, 0.06, 0.05)], POD);
    y.plates(&[[0.18, 0.04, 0.7], [0.32, -0.06, 0.7], [0.3, -0.06, 1.15], [0.12, 0.02, 1.05]], 0.05);
    y.plates(&[[0.18, 0.1, -1.4], [0.36, 0.0, -1.4], [0.36, 0.0, -0.7], [0.18, 0.08, -0.6]], 0.05);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proportions(class: &str, kind: VehicleType) -> Point {
        let (least, most) = shape(class, kind).bounds().expect("a shape");
        [0, 1, 2].map(|axis| most[axis] - least[axis])
    }

    #[test]
    fn a_shape_takes_the_ships_proportions() {
        let [beam, height, length] = proportions("DRAK_Caterpillar", VehicleType::Spaceship);
        assert!((length / beam - 111.5 / 39.5).abs() < 0.01);
        assert!((length / height - 111.5 / 13.4).abs() < 0.05);
        let [beam, _, length] = proportions("CRUS_Starlifter_C2", VehicleType::Spaceship);
        assert!(beam > length, "wider than long");
    }

    #[test]
    fn class_names_find_their_ship() {
        let of = |class: &str| choose(class, VehicleType::Spaceship);
        assert_eq!(of("RSI_Aurora_MR"), (Hull::Fighter, Some((19.0, 8.75, 4.5))));
        assert_eq!(of("RSI_Aurora_Mk2"), (Hull::Fighter, Some((27.4, 27.7, 8.0))));
        assert_eq!(of("ANVL_Hornet_F7C"), (Hull::Fighter, Some((28.25, 25.5, 7.5))));
        assert_eq!(
            of("ANVL_Hornet_F7CM_Mk2"),
            (Hull::Fighter, Some((22.5, 22.0, 6.5)))
        );
        assert_eq!(of("MISC_Freelancer_MAX").1, Some((38.0, 34.0, 9.5)));
        assert_eq!(of("MISC_Hull_C").1, Some((91.2, 36.1, 26.3)));
        assert_eq!(of("RSI_Constellation_Andromeda").0, Hull::Twin);
        assert_eq!(of("RSI_Ursa_Rover").0, Hull::Rover);
        assert_eq!(of("ORIG_x1_Velocity").0, Hull::Bike);
        assert_eq!(of("GRIN_ROC").0, Hull::Rover);
    }

    #[test]
    fn a_ship_the_table_lacks_still_gets_a_shape() {
        for (kind, hull) in [
            (VehicleType::Spaceship, Hull::Fighter),
            (VehicleType::Ground, Hull::Rover),
            (VehicleType::Gravlev, Hull::Bike),
            (VehicleType::Boat, Hull::Capital),
        ] {
            assert_eq!(choose("NEW_Thing", kind), (hull, None));
            assert!(!shape("", kind).faces.is_empty());
        }
    }

    /// Each part of the table is reached: nothing before it takes its ships.
    #[test]
    fn no_ship_of_the_table_hides_another() {
        for (part, hull, size) in SHIPS {
            assert_eq!(
                choose(part, VehicleType::Unspecified),
                (*hull, Some(*size)),
                "{part}"
            );
        }
    }

    #[test]
    fn every_hull_is_whole_and_simple() {
        for hull in [
            Hull::Fighter,
            Hull::Twin,
            Hull::Hauler,
            Hull::Capital,
            Hull::Rover,
            Hull::Bike,
        ] {
            let mesh = build(hull);
            assert_eq!(mesh.faces.len(), mesh.panels.len());
            assert!((200..6000).contains(&mesh.faces.len()), "{hull:?}");
            assert!(mesh.points.iter().flatten().all(|x| x.is_finite()));
            let count = u32::try_from(mesh.points.len()).expect("small");
            assert!(mesh.faces.iter().flatten().all(|i| *i < count));
            // Both sides are the same.
            let (least, most) = mesh.bounds().expect("points");
            assert!((least[0] + most[0]).abs() < 0.03, "{hull:?} leans to a side");
        }
    }
}
