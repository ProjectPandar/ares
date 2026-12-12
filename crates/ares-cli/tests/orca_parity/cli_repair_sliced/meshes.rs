use std::{
    fs,
    io::{self, Cursor, Read, Write},
    path::{Path, PathBuf},
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{MODEL_MEMBER, tracked_fixture};

fn splice_model(base: &Path, vertices: &[[f32; 3]], triangles: &str) -> Vec<u8> {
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

const CUBE_VERTICES: [[f32; 3]; 8] = [
    [5.0, -5.0, -5.0],
    [-5.0, -5.0, -5.0],
    [5.0, 5.0, -5.0],
    [-5.0, 5.0, -5.0],
    [5.0, 5.0, 5.0],
    [-5.0, -5.0, 5.0],
    [5.0, -5.0, 5.0],
    [-5.0, 5.0, 5.0],
];

const CUBE_TRIANGLES: [[usize; 3]; 12] = [
    [0, 1, 2],
    [2, 1, 3],
    [4, 5, 6],
    [7, 5, 4],
    [5, 1, 6],
    [6, 1, 0],
    [2, 3, 4],
    [4, 3, 7],
    [3, 1, 7],
    [7, 1, 5],
    [6, 0, 4],
    [4, 0, 2],
];

pub(super) type PaintedTriangle<'a> = ([usize; 3], &'a [(&'a str, &'a str)]);

pub(super) fn stock_fuzzy_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/painted-fuzzy/stock-fuzzy-painted-face.3mf")
}

pub(super) fn cube_painted_triangles<'a>(
    painted: &[(usize, &'a [(&'a str, &'a str)])],
) -> Vec<PaintedTriangle<'a>> {
    CUBE_TRIANGLES
        .iter()
        .enumerate()
        .map(|(index, triangle)| {
            let attrs = painted
                .iter()
                .find(|(painted_index, _)| *painted_index == index)
                .map_or(&[][..], |(_, attrs)| attrs);
            (*triangle, attrs)
        })
        .collect()
}

pub(super) fn painted_fixture(base: &Path, triangles: &[PaintedTriangle<'_>]) -> Vec<u8> {
    let triangles = triangles
        .iter()
        .map(|([a, b, c], attrs)| {
            let attrs = attrs
                .iter()
                .map(|(name, value)| format!(" {name}=\"{value}\""))
                .collect::<String>();
            format!("     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"{attrs}/>\n")
        })
        .collect::<String>();
    splice_model(base, &CUBE_VERTICES, &triangles)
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
