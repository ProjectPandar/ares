use std::{
    collections::HashMap,
    ffi::OsString,
    fs,
    io::{self, Cursor, Read, Write},
    path::Path,
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{MODEL_MEMBER, tracked_fixture};
use crate::case_support::cli_no_check::run;

#[path = "tunnels.rs"]
pub(super) mod tunnels;

pub(super) use tunnels::{box_and_holed_box, double_holed_box, holed_box};
pub(super) fn splice_model(base: &Path, vertices: &[[f32; 3]], triangles: &str) -> Vec<u8> {
    let mut archive_in = ZipArchive::new(Cursor::new(fs::read(base).unwrap())).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    let vertices = vertices
        .iter()
        .map(|[x, y, z]| format!("     <vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>\n"))
        .collect::<String>();
    for index in 0..archive_in.len() {
        let mut entry = archive_in.by_index(index).unwrap();
        out.start_file(entry.name(), options).unwrap();
        if entry.name() == MODEL_MEMBER {
            let xml = String::from_utf8({
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).unwrap();
                bytes
            })
            .unwrap();
            fn splice(xml: &str, tag: &str, body: &str) -> String {
                let open = xml.find(&format!("<{tag}>")).unwrap() + tag.len() + 2;
                let close = xml.find(&format!("</{tag}>")).unwrap();
                format!(
                    "{before}{body}{after}",
                    before = &xml[..open],
                    after = &xml[close..]
                )
            }
            let body = splice(&splice(&xml, "vertices", &vertices), "triangles", triangles);
            out.write_all(body.as_bytes()).unwrap();
        } else {
            io::copy(&mut entry, &mut out).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

pub(super) fn mesh_fixture((vertices, triangles): (Vec<[f32; 3]>, Vec<[usize; 3]>)) -> Vec<u8> {
    let triangles = triangles
        .iter()
        .map(|[a, b, c]| format!("     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"))
        .collect::<String>();
    splice_model(&tracked_fixture(), &vertices, &triangles)
}

/// Closed prism over a CCW polygon extruded from z=-5 to z=5, wound outward,
/// caps triangulated by ear clipping.
pub(super) fn prism(polygon: &[(f32, f32)]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let n = polygon.len();
    let mut vertices = Vec::new();
    for z in [-5.0, 5.0] {
        vertices.extend(polygon.iter().map(|&(x, y)| [x, y, z]));
    }
    let mut triangles = Vec::new();
    for [a, b, c] in ear_clip(polygon) {
        triangles.push([a, c, b]);
        triangles.push([n + a, n + b, n + c]);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        triangles.push([i, j, j + n]);
        triangles.push([i, j + n, i + n]);
    }
    (vertices, triangles)
}

pub(super) fn ear_clip(polygon: &[(f32, f32)]) -> Vec<[usize; 3]> {
    fn cross(o: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    }
    let mut ring: Vec<usize> = (0..polygon.len()).collect();
    if ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(&a, &b)| polygon[a].0 * polygon[b].1 - polygon[b].0 * polygon[a].1)
        .sum::<f32>()
        < 0.0
    {
        ring.reverse();
    }
    let mut triangles = Vec::new();
    while ring.len() > 3 {
        let mut clipped = false;
        for i in 0..ring.len() {
            let (a, b, c) = (
                polygon[ring[i % ring.len()]],
                polygon[ring[(i + 1) % ring.len()]],
                polygon[ring[(i + 2) % ring.len()]],
            );
            if cross(a, b, c) <= 0.0 {
                continue;
            }
            let inside = ring.iter().enumerate().any(|(j, &p)| {
                let j = j % ring.len();
                j != i % ring.len()
                    && (j + 1) % ring.len() != i % ring.len()
                    && (j + 2) % ring.len() != i % ring.len()
                    && cross(a, b, polygon[p]) > 0.0
                    && cross(b, c, polygon[p]) > 0.0
                    && cross(c, a, polygon[p]) > 0.0
            });
            if !inside {
                triangles.push([
                    ring[i % ring.len()],
                    ring[(i + 1) % ring.len()],
                    ring[(i + 2) % ring.len()],
                ]);
                ring.remove((i + 1) % ring.len());
                clipped = true;
                break;
            }
        }
        assert!(clipped, "ear clipping made no progress");
    }
    triangles.push([ring[0], ring[1], ring[2]]);
    triangles
}

const L_POLYGON: [(f32, f32); 6] = [
    (-5.0, -5.0),
    (5.0, -5.0),
    (5.0, 0.0),
    (0.0, 0.0),
    (0.0, 5.0),
    (-5.0, 5.0),
];

pub(super) const U_POLYGON: [(f32, f32); 8] = [
    (-5.0, -5.0),
    (5.0, -5.0),
    (5.0, 5.0),
    (2.0, 5.0),
    (2.0, -1.0),
    (-2.0, -1.0),
    (-2.0, 5.0),
    (-5.0, 5.0),
];

/// Closed L-prism: the hexagon (-5,-5) (5,-5) (5,0) (0,0) (0,5) (-5,5)
/// extruded from z=-5 to z=5, wound outward.
pub(super) fn l_prism() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    prism(&L_POLYGON)
}

/// Cube at +/-5 with every triangle reversed (inward winding).
pub(super) fn flipped_cube() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let vertices = [
        [-5.0, -5.0, -5.0],
        [5.0, -5.0, -5.0],
        [5.0, 5.0, -5.0],
        [-5.0, 5.0, -5.0],
        [-5.0, -5.0, 5.0],
        [5.0, -5.0, 5.0],
        [5.0, 5.0, 5.0],
        [-5.0, 5.0, 5.0],
    ]
    .to_vec();
    let outward = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    let triangles = outward.iter().map(|&[a, b, c]| [a, c, b]).collect();
    (vertices, triangles)
}

/// Cube at +/-5 with corner vertex 6 (5,5,5) pushed to (5,5,-8), through
/// the bottom face. Any intersecting pair exceeds 5% of the 12 faces.
pub(super) fn corner_pushed_cube() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let vertices = [
        [-5.0, -5.0, -5.0],
        [5.0, -5.0, -5.0],
        [5.0, 5.0, -5.0],
        [-5.0, 5.0, -5.0],
        [-5.0, -5.0, 5.0],
        [5.0, -5.0, 5.0],
        [5.0, 5.0, -8.0],
        [-5.0, 5.0, 5.0],
    ]
    .to_vec();
    let triangles = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ]
    .to_vec();
    (vertices, triangles)
}

/// Subdivided cube (4x4 per face) with four top interior vertices folded
/// through the bottom face. 32 of 192 faces properly intersect (>5%).
pub(super) fn folded_cube() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let mut builder = FoldBuilder::default();
    let s = 10.0 / FOLD_N as f32;
    builder.add_face(
        [-5.0, -5.0, 5.0],
        [s, 0.0, 0.0],
        [0.0, s, 0.0],
        [0.0, 0.0, 1.0],
    );
    builder.add_face(
        [-5.0, -5.0, -5.0],
        [s, 0.0, 0.0],
        [0.0, s, 0.0],
        [0.0, 0.0, -1.0],
    );
    builder.add_face(
        [-5.0, -5.0, -5.0],
        [s, 0.0, 0.0],
        [0.0, 0.0, s],
        [0.0, -1.0, 0.0],
    );
    builder.add_face(
        [-5.0, 5.0, -5.0],
        [s, 0.0, 0.0],
        [0.0, 0.0, s],
        [0.0, 1.0, 0.0],
    );
    builder.add_face(
        [-5.0, -5.0, -5.0],
        [0.0, s, 0.0],
        [0.0, 0.0, s],
        [-1.0, 0.0, 0.0],
    );
    builder.add_face(
        [5.0, -5.0, -5.0],
        [0.0, s, 0.0],
        [0.0, 0.0, s],
        [1.0, 0.0, 0.0],
    );
    for (from, to) in [
        ([2.5, 2.5, 5.0], [2.3, 2.6, -5.5]),
        ([2.5, -2.5, 5.0], [2.2, -2.4, -5.5]),
        ([-2.5, 2.5, 5.0], [-2.4, 2.2, -5.5]),
        ([-2.5, -2.5, 5.0], [-2.6, -2.3, -5.5]),
    ] {
        let from: [f32; 3] = from;
        let key = [from[0].to_bits(), from[1].to_bits(), from[2].to_bits()];
        builder.vertices[builder.ids[&key]] = to;
    }
    (builder.vertices, builder.triangles)
}

const FOLD_N: i32 = 4;

#[derive(Default)]
struct FoldBuilder {
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[usize; 3]>,
    ids: HashMap<[u32; 3], usize>,
}

fn grid_point(origin: [f32; 3], u: [f32; 3], v: [f32; 3], a: i32, b: i32) -> [f32; 3] {
    [
        origin[0] + a as f32 * u[0] + b as f32 * v[0],
        origin[1] + a as f32 * u[1] + b as f32 * v[1],
        origin[2] + a as f32 * u[2] + b as f32 * v[2],
    ]
}

impl FoldBuilder {
    fn vid(&mut self, point: [f32; 3]) -> usize {
        let key = [point[0].to_bits(), point[1].to_bits(), point[2].to_bits()];
        match self.ids.get(&key) {
            Some(&index) => index,
            None => {
                self.vertices.push(point);
                let index = self.vertices.len() - 1;
                self.ids.insert(key, index);
                index
            }
        }
    }

    fn quad(&mut self, corners: ([f32; 3], [f32; 3], [f32; 3], [f32; 3]), outward: [f32; 3]) {
        let (a, b, c, d) = corners;
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let normal = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let swapped =
            normal[0] * outward[0] + normal[1] * outward[1] + normal[2] * outward[2] < 0.0;
        let (b, d) = if swapped { (d, b) } else { (b, d) };
        let (ia, ib, ic, id) = (self.vid(a), self.vid(b), self.vid(c), self.vid(d));
        self.triangles.push([ia, ib, ic]);
        self.triangles.push([ia, ic, id]);
    }

    fn add_face(&mut self, origin: [f32; 3], u: [f32; 3], v: [f32; 3], outward: [f32; 3]) {
        for i in 0..FOLD_N {
            for j in 0..FOLD_N {
                let a = grid_point(origin, u, v, i, j);
                let b = grid_point(origin, u, v, i + 1, j);
                let c = grid_point(origin, u, v, i + 1, j + 1);
                let d = grid_point(origin, u, v, i, j + 1);
                self.quad((a, b, c, d), outward);
            }
        }
    }
}

pub(super) fn exported_mesh(
    bin: &Path,
    root: &Path,
    label: &str,
    input: &Path,
) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let out = root.join(format!("{label}-export.3mf"));
    let argv: Vec<OsString> = vec![
        "--export-3mf".into(),
        out.as_os_str().to_owned(),
        input.as_os_str().to_owned(),
    ];
    let result = run(bin, root, label, &argv);
    assert_eq!(result.status.code(), Some(0), "{root:?}");
    read_mesh(&out)
}

pub(super) fn read_mesh(out: &Path) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let mut archive = zip::ZipArchive::new(Cursor::new(fs::read(out).unwrap())).unwrap();
    let mut xml = String::new();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if !entry.name().ends_with(".model") {
            continue;
        }
        let mut body = String::new();
        entry.read_to_string(&mut body).unwrap();
        if body.len() > xml.len() && body.contains("<vertex") {
            xml = body;
        }
    }
    assert!(!xml.is_empty(), "{out:?}");
    let vertices = xml
        .split("<vertex ")
        .skip(1)
        .map(|part| {
            let part = &part[..part.find('>').unwrap()];
            [attr(part, "x"), attr(part, "y"), attr(part, "z")]
        })
        .collect();
    let triangles = xml
        .split("<triangle ")
        .skip(1)
        .map(|part| {
            let part = &part[..part.find('>').unwrap()];
            [
                attr(part, "v1") as usize,
                attr(part, "v2") as usize,
                attr(part, "v3") as usize,
            ]
        })
        .collect();
    (vertices, triangles)
}
pub(super) fn attr(part: &str, key: &str) -> f32 {
    let start = part.find(&format!("{key}=\"")).unwrap() + key.len() + 2;
    part[start..].split('"').next().unwrap().parse().unwrap()
}
