//! Reads the shape out of a glTF model in one file (`.glb`): its triangles, with its parts where
//! the model puts them. Colours, pictures and movement are passed over.
//!
//! The file is the player's own, so nothing in it is taken on trust: a number that points outside
//! the file makes it unreadable, not the MFD.

use meshopt_rs::index::buffer::decode_index_buffer;
use meshopt_rs::vertex::buffer::decode_vertex_buffer;
use serde_json::Value;

use crate::holo::{Mesh, Point};

/// The largest file read, and the most that may come out of it.
pub const LARGEST: usize = 256 << 20;
const MOST_POINTS: usize = 40_000_000;

type Result<T> = std::result::Result<T, String>;

/// Three axes and where they start.
type Place = [Point; 4];
const HERE: Place = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]];

fn put(place: &Place, [x, y, z]: Point) -> Point {
    [0, 1, 2].map(|i| place[0][i] * x + place[1][i] * y + place[2][i] * z + place[3][i])
}

/// A place inside another.
fn inside(outer: &Place, inner: &Place) -> Place {
    let turned = |axis: Point| {
        let end = put(outer, axis);
        [0, 1, 2].map(|i| end[i] - outer[3][i])
    };
    [
        turned(inner[0]),
        turned(inner[1]),
        turned(inner[2]),
        put(outer, inner[3]),
    ]
}

fn numbers<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let list = value.as_array().filter(|l| l.len() == N)?;
    let mut numbers = [0.0; N];
    for (number, value) in numbers.iter_mut().zip(list) {
        #[allow(clippy::cast_possible_truncation)]
        let value = value.as_f64()? as f32;
        *number = value;
    }
    Some(numbers)
}

fn place_of(node: &Value) -> Place {
    if let Some(m) = numbers::<16>(&node["matrix"]) {
        return [0, 1, 2, 3].map(|c| [m[c * 4], m[c * 4 + 1], m[c * 4 + 2]]);
    }
    let moved = numbers(&node["translation"]).unwrap_or([0.0; 3]);
    let [x, y, z, w] = numbers(&node["rotation"]).unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let size: Point = numbers(&node["scale"]).unwrap_or([1.0; 3]);
    let axes = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y + z * w),
            2.0 * (x * z - y * w),
        ],
        [
            2.0 * (x * y - z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z + x * w),
        ],
        [
            2.0 * (x * z + y * w),
            2.0 * (y * z - x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    [
        axes[0].map(|a| a * size[0]),
        axes[1].map(|a| a * size[1]),
        axes[2].map(|a| a * size[2]),
        moved,
    ]
}

/// What a part's name says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Hull,
    /// Seen only when the ship is damaged, or never. What is on it may still be hull.
    Hidden,
    /// Landing gear, with all that is on it: the ship is shown in flight.
    Gear,
}

fn part(name: &str) -> Part {
    let name = name.to_ascii_lowercase();
    let word = |word: &str| name.split(['_', '-', '.', ' ']).any(|w| w == word);
    if name.contains("landing_gear")
        || name.contains("landinggear")
        || (name.starts_with("lg_") && !name.starts_with("lg_door"))
    {
        Part::Gear
    } else if name.contains("intdmg")
        || word("dmg")
        || ["_damaged", "proxy", "collision", "shadow"]
            .iter()
            .any(|w| name.contains(w))
    {
        Part::Hidden
    } else {
        Part::Hull
    }
}

struct Reader<'a> {
    json: &'a Value,
    /// The file's own data.
    data: &'a [u8],
    /// The buffer views, unpacked as they are needed.
    views: Vec<Option<Vec<u8>>>,
}

fn whole(value: &Value) -> usize {
    value.as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(0)
}

fn listed<'a>(json: &'a Value, list: &str, index: &Value) -> Result<&'a Value> {
    index
        .as_u64()
        .and_then(|i| json[list].get(usize::try_from(i).ok()?))
        .ok_or_else(|| format!("it points to {list} it doesn't have"))
}

/// A row of numbers in a view: where it starts, how many, how far apart, and of what type.
struct Row {
    view: usize,
    start: usize,
    count: usize,
    step: usize,
    kind: u64,
}

impl Reader<'_> {
    fn slice(&self, view: &Value) -> Result<&[u8]> {
        if whole(&view["buffer"]) != 0 {
            return Err("it keeps its shape in other files: export it as one .glb file".to_owned());
        }
        let start = whole(&view["byteOffset"]);
        start
            .checked_add(whole(&view["byteLength"]))
            .and_then(|end| self.data.get(start..end))
            .ok_or_else(|| "it is cut short".to_owned())
    }

    fn unpack(&self, index: usize) -> Result<Vec<u8>> {
        let view = &self.json["bufferViews"][index];
        let packed = ["EXT_meshopt_compression", "KHR_meshopt_compression"]
            .iter()
            .map(|name| &view["extensions"][name])
            .find(|v| v.is_object());
        let Some(packed) = packed else {
            return self.slice(view).map(<[u8]>::to_vec);
        };
        let from = self.slice(packed)?;
        let (count, step) = (whole(&packed["count"]), whole(&packed["byteStride"]));
        if count > MOST_POINTS {
            return Err("it is too large".to_owned());
        }
        let broken = || "its packed data can't be unpacked".to_owned();
        let filter = packed["filter"].as_str().unwrap_or("NONE");
        match (packed["mode"].as_str(), step) {
            (Some("TRIANGLES"), 2 | 4) => {
                let mut to = vec![0_u32; count];
                decode_index_buffer(&mut to, from).map_err(|_| broken())?;
                Ok(if step == 2 {
                    #[allow(clippy::cast_possible_truncation)]
                    to.iter().flat_map(|i| (*i as u16).to_le_bytes()).collect()
                } else {
                    to.iter().flat_map(|i| i.to_le_bytes()).collect()
                })
            }
            // The steps a position is packed in: whole numbers of 2 bytes, or of 4.
            (Some("ATTRIBUTES"), 8) if filter == "NONE" => {
                let mut to = vec![[0_u8; 8]; count];
                decode_vertex_buffer(&mut to, from).map_err(|_| broken())?;
                Ok(to.concat())
            }
            (Some("ATTRIBUTES"), 12) if filter == "NONE" => {
                let mut to = vec![[0_u8; 12]; count];
                decode_vertex_buffer(&mut to, from).map_err(|_| broken())?;
                Ok(to.concat())
            }
            (Some("ATTRIBUTES"), 16) if filter == "NONE" => {
                let mut to = vec![[0_u8; 16]; count];
                decode_vertex_buffer(&mut to, from).map_err(|_| broken())?;
                Ok(to.concat())
            }
            _ => Err("it is packed in a way the MFD can't read".to_owned()),
        }
    }

    /// Finds an accessor's numbers, `each` at a time, and makes sure that all are there.
    fn row(&mut self, index: &Value, each: usize) -> Result<Row> {
        let accessor = listed(self.json, "accessors", index)?;
        let view = listed(self.json, "bufferViews", &accessor["bufferView"])?;
        let kind = accessor["componentType"].as_u64().unwrap_or(0);
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return Err("it has numbers of an unknown type".to_owned()),
        };
        let row = Row {
            view: whole(&accessor["bufferView"]),
            start: whole(&accessor["byteOffset"]),
            count: whole(&accessor["count"]),
            step: Some(whole(&view["byteStride"]))
                .filter(|s| *s > 0)
                .unwrap_or(size * each),
            kind,
        };
        if self.views[row.view].is_none() {
            self.views[row.view] = Some(self.unpack(row.view)?);
        }
        let there = self.views[row.view].as_ref().map_or(0, Vec::len);
        let needs = match row.count {
            0 => Some(0),
            count => (count - 1)
                .checked_mul(row.step)
                .and_then(|n| n.checked_add(row.start)?.checked_add(size * each)),
        };
        if needs.is_none_or(|n| n > there) {
            return Err("it is cut short".to_owned());
        }
        Ok(row)
    }

    fn points(&mut self, index: &Value) -> Result<Vec<Point>> {
        let row = self.row(index, 3)?;
        let normal = listed(self.json, "accessors", index)?["normalized"] == true;
        let bytes = self.views[row.view].as_deref().unwrap_or_default();
        let scale = |most: f32| if normal { 1.0 / most } else { 1.0 };
        let read = |at: usize| -> f32 {
            match row.kind {
                5120 => f32::from(i8::from_le_bytes([bytes[at]])) * scale(127.0),
                5121 => f32::from(bytes[at]) * scale(255.0),
                5122 => f32::from(i16::from_le_bytes([bytes[at], bytes[at + 1]])) * scale(32767.0),
                5123 => f32::from(u16::from_le_bytes([bytes[at], bytes[at + 1]])) * scale(65535.0),
                _ => f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]),
            }
        };
        if !matches!(row.kind, 5120..=5123 | 5126) {
            return Err("it has points of an unknown type".to_owned());
        }
        let size = match row.kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            _ => 4,
        };
        Ok((0..row.count)
            .map(|i| [0, 1, 2].map(|axis| read(row.start + i * row.step + axis * size)))
            .collect())
    }

    fn corners(&mut self, index: &Value) -> Result<Vec<u32>> {
        let row = self.row(index, 1)?;
        let bytes = self.views[row.view].as_deref().unwrap_or_default();
        Ok((0..row.count)
            .map(|i| {
                let at = row.start + i * row.step;
                match row.kind {
                    5121 => u32::from(bytes[at]),
                    5123 => u32::from(u16::from_le_bytes([bytes[at], bytes[at + 1]])),
                    _ => u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]),
                }
            })
            .collect())
    }

    /// Adds a mesh's triangles.
    fn add(&mut self, mesh: &mut Mesh, index: &Value, place: &Place) -> Result<()> {
        let shapes = listed(self.json, "meshes", index)?["primitives"].as_array();
        for shape in shapes.into_iter().flatten() {
            // Anything but triangles is lines, points, or a rarely used order of them.
            if shape["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            if shape["extensions"]["KHR_draco_mesh_compression"].is_object() {
                return Err("it is packed with Draco: export it without compression".to_owned());
            }
            let points = self.points(&shape["attributes"]["POSITION"])?;
            let count = points.len();
            if mesh.points.len() + count > MOST_POINTS {
                return Err("it is too large".to_owned());
            }
            #[allow(clippy::cast_possible_truncation)]
            let corners = if shape["indices"].is_null() {
                (0..count as u32).collect()
            } else {
                self.corners(&shape["indices"])?
            };
            if mesh.faces.len() + corners.len() / 3 > MOST_POINTS {
                return Err("it is too large".to_owned());
            }
            if corners.iter().any(|i| *i as usize >= count) {
                return Err("its triangles point to corners it doesn't have".to_owned());
            }
            #[allow(clippy::cast_possible_truncation)]
            let first = mesh.points.len() as u32;
            // The model's nose is at -z, and the page's space goes away from the viewer.
            mesh.points.extend(points.into_iter().map(|p| {
                let [x, y, z] = put(place, p);
                [x, y, -z]
            }));
            mesh.faces
                .extend(corners.as_chunks::<3>().0.iter().map(|f| f.map(|i| first + i)));
        }
        Ok(())
    }
}

/// Reads a `.glb` file's shape: x to the right, y up, z where the nose points.
pub fn read(file: &[u8]) -> Result<Mesh> {
    let number = |at: usize| -> Option<usize> {
        let bytes = file.get(at..at + 4)?;
        usize::try_from(u32::from_le_bytes(bytes.try_into().ok()?)).ok()
    };
    if file.get(..4) != Some(b"glTF") {
        return Err("it is no .glb file".to_owned());
    }
    if number(4) != Some(2) {
        return Err("it is not glTF version 2".to_owned());
    }
    // The description first, then the data.
    let short = || "it is cut short".to_owned();
    let length = number(12).ok_or_else(short)?;
    let json = file.get(20..).and_then(|f| f.get(..length)).ok_or_else(short)?;
    let json: Value = serde_json::from_slice(json).map_err(|_| "its description can't be read".to_owned())?;
    let data = match number(20 + length) {
        Some(size) => file
            .get(28 + length..)
            .and_then(|f| f.get(..size))
            .ok_or_else(short)?,
        None => &[],
    };
    let nodes = json["nodes"].as_array().map_or(&[][..], Vec::as_slice);
    let mut reader = Reader {
        json: &json,
        data,
        views: vec![None; json["bufferViews"].as_array().map_or(0, Vec::len)],
    };
    let mut mesh = Mesh::default();
    // Each part once, whatever the file says, so that a loop in it ends.
    let mut seen = vec![false; nodes.len()];
    let scene = &json["scenes"][whole(&json["scene"])]["nodes"];
    let mut next: Vec<(usize, Place)> = scene
        .as_array()
        .into_iter()
        .flatten()
        .map(|i| (whole(i), HERE))
        .collect();
    while let Some((index, outer)) = next.pop() {
        let (Some(node), Some(seen)) = (nodes.get(index), seen.get_mut(index)) else {
            continue;
        };
        if std::mem::replace(seen, true) {
            continue;
        }
        let part = part(node["name"].as_str().unwrap_or_default());
        if part == Part::Gear {
            continue;
        }
        let place = inside(&outer, &place_of(node));
        if part == Part::Hull && !node["mesh"].is_null() {
            reader.add(&mut mesh, &node["mesh"], &place)?;
        }
        let children = node["children"].as_array().into_iter().flatten();
        next.extend(children.map(|i| (whole(i), place)));
    }
    if mesh.faces.is_empty() {
        return Err("it has no triangles".to_owned());
    }
    if !mesh.points.iter().flatten().all(|x| x.is_finite()) {
        return Err("it has points that are no numbers".to_owned());
    }
    Ok(mesh)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use meshopt_rs::index::buffer::{encode_index_buffer, encode_index_buffer_bound};
    use meshopt_rs::vertex::buffer::{encode_vertex_buffer, encode_vertex_buffer_bound};
    use serde_json::json;

    fn glb(json: &Value, data: &[u8]) -> Vec<u8> {
        let mut json = json.to_string().into_bytes();
        while !json.len().is_multiple_of(4) {
            json.push(b' ');
        }
        let word = |n: usize| u32::try_from(n).expect("small").to_le_bytes();
        let mut file = b"glTF".to_vec();
        file.extend(word(2));
        file.extend(word(28 + json.len() + data.len()));
        file.extend(word(json.len()));
        file.extend(b"JSON");
        file.extend(json);
        file.extend(word(data.len()));
        file.extend(b"BIN\0");
        file.extend(data);
        file
    }

    /// A flat made-up dart: its nose at -z, its left wing up.
    const DART: [[f32; 3]; 4] = [
        [0.0, 0.0, -3.0],
        [1.0, 0.0, 1.0],
        [-1.0, 0.5, 1.0],
        [0.0, 0.0, 0.5],
    ];

    fn description(nodes: &Value) -> Value {
        json!({
            "scenes": [{"nodes": [0]}],
            "nodes": nodes,
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3"},
                {"bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR"},
            ],
            "bufferViews": [
                {"buffer": 0, "byteLength": 48},
                {"buffer": 0, "byteOffset": 48, "byteLength": 12},
            ],
        })
    }

    fn data() -> Vec<u8> {
        let corners = [0_u16, 1, 3, 0, 3, 2];
        let points = DART.iter().flatten().flat_map(|x| x.to_le_bytes());
        points
            .chain(corners.iter().flat_map(|i| i.to_le_bytes()))
            .collect()
    }

    /// The dart as a file.
    pub fn dart() -> Vec<u8> {
        glb(&description(&json!([{"mesh": 0}])), &data())
    }

    #[test]
    fn a_plain_file_is_read() {
        let mesh = read(&dart()).expect("a model");
        assert_eq!(mesh.faces, [[0, 1, 3], [0, 3, 2]]);
        assert_eq!(mesh.points[0], [0.0, 0.0, 3.0], "the nose points away");
        assert_eq!(mesh.points[1], [1.0, 0.0, -1.0], "right stays right");
    }

    #[test]
    fn parts_sit_where_the_model_puts_them() {
        let nodes = json!([
            {"translation": [10.0, 0.0, 0.0], "children": [1]},
            // A quarter turn about y, twice as large.
            {"rotation": [0.0, 0.707_106_77, 0.0, 0.707_106_77], "scale": [2.0, 2.0, 2.0], "mesh": 0},
        ]);
        let mesh = read(&glb(&description(&nodes), &data())).expect("a model");
        // -z turns to -x.
        let nose = mesh.points[0];
        assert!((nose[0] - 4.0).abs() < 0.001 && nose[2].abs() < 0.001, "{nose:?}");
        let matrix = json!([{"mesh": 0, "matrix":
            [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 5.0, 6.0, 7.0, 1.0]}]);
        let mesh = read(&glb(&description(&matrix), &data())).expect("a model");
        assert_eq!(mesh.points[0], [5.0, 6.0, -4.0]);
    }

    #[test]
    fn damage_and_landing_gear_are_left_out() {
        let with = |name: &str| {
            let nodes = json!([{"children": [1, 2]}, {"mesh": 0}, {"name": name, "mesh": 0, "children": [3]}, {"mesh": 0}]);
            read(&glb(&description(&nodes), &data()))
                .expect("a model")
                .faces
                .len()
                / 2
        };
        assert_eq!(with("Wing_Left"), 3);
        // The game's name for outer parts that can break off.
        assert_eq!(with("Wing_Left_Debris"), 3);
        assert_eq!(with("LG_Door_Front"), 3);
        assert_eq!(with("Landing_Gear_Front"), 1, "with all that is on it");
        assert_eq!(with("LG_Front"), 1);
        assert_eq!(with("Wing_Left_intDmg"), 2, "but not what is on it");
        assert_eq!(with("dmg_Wing"), 2);
        assert_eq!(with("Hull_dmg_01"), 2);
    }

    #[test]
    fn a_packed_file_is_read() {
        // Points in 16-bit steps, as a packer writes them.
        let points: Vec<[i16; 4]> = DART
            .iter()
            .map(|p| {
                #[allow(clippy::cast_possible_truncation)]
                let [x, y, z] = p.map(|x| (x / 3.0 * 32767.0) as i16);
                [x, y, z, 0]
            })
            .collect();
        let corners = [0_u32, 1, 3, 0, 3, 2];
        let mut packed = vec![0; encode_vertex_buffer_bound(4, 8)];
        let first = encode_vertex_buffer(
            &mut packed,
            &points,
            meshopt_rs::vertex::VertexEncodingVersion::V0,
        )
        .expect("room");
        packed.truncate(first);
        let mut rest = vec![0; encode_index_buffer_bound(6, 4)];
        let second = encode_index_buffer(&mut rest, &corners, meshopt_rs::index::IndexEncodingVersion::V0)
            .expect("room");
        packed.extend(&rest[..second]);
        let mut json = description(&json!([{"mesh": 0, "scale": [3.0, 3.0, 3.0]}]));
        json["accessors"][0] =
            json!({"bufferView": 0, "componentType": 5122, "normalized": true, "count": 4});
        json["bufferViews"] = json!([
            {"buffer": 1, "byteLength": 32, "byteStride": 8, "extensions": {"EXT_meshopt_compression":
                {"buffer": 0, "byteOffset": 0, "byteLength": first, "byteStride": 8, "count": 4, "mode": "ATTRIBUTES"}}},
            {"buffer": 1, "byteLength": 12, "extensions": {"EXT_meshopt_compression":
                {"buffer": 0, "byteOffset": first, "byteLength": second, "byteStride": 2, "count": 6, "mode": "TRIANGLES"}}},
        ]);
        let mesh = read(&glb(&json, &packed)).expect("a model");
        assert_eq!(mesh.faces.len(), 2);
        assert!((mesh.points[0][2] - 3.0).abs() < 0.001);
        // Cut anywhere, it is unreadable but no more than that.
        json["bufferViews"][0]["extensions"]["EXT_meshopt_compression"]["byteLength"] = json!(first - 5);
        assert!(read(&glb(&json, &packed)).is_err());
    }

    #[test]
    fn a_broken_file_says_why() {
        let why = |file: &[u8]| read(file).expect_err("unreadable");
        assert!(why(b"PK\x03\x04 and more").contains("no .glb"));
        assert!(why(b"").contains("no .glb"));
        let whole = dart();
        for length in 0..whole.len() {
            assert!(read(&whole[..length]).is_err(), "cut at {length}");
        }
        let changed = |change: &dyn Fn(&mut Value)| {
            let mut json = description(&json!([{"mesh": 0}]));
            change(&mut json);
            why(&glb(&json, &data()))
        };
        assert!(changed(&|j| j["accessors"][0]["count"] = json!(u64::MAX)).contains("cut short"));
        assert!(changed(&|j| j["accessors"][0]["byteOffset"] = json!(u64::MAX)).contains("cut short"));
        assert!(changed(&|j| j["bufferViews"][0]["byteLength"] = json!(u64::MAX)).contains("cut short"));
        assert!(changed(&|j| j["accessors"][0]["count"] = json!(2)).contains("corners"));
        assert!(changed(&|j| j["accessors"][0]["bufferView"] = json!(9)).contains("bufferViews"));
        assert!(changed(&|j| j["bufferViews"][0]["buffer"] = json!(1)).contains("other files"));
        assert!(changed(&|j| j["nodes"] = json!([{"children": [0]}])).contains("no triangles"));
        assert!(changed(&|j| j["nodes"] = json!(null)).contains("no triangles"));
        let draco = |j: &mut Value| {
            j["meshes"][0]["primitives"][0]["extensions"] =
                json!({"KHR_draco_mesh_compression": {"bufferView": 0}});
        };
        assert!(changed(&draco).contains("Draco"));
    }
}
