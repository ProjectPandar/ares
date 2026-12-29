#![cfg(target_os = "linux")]
//! Damaged cube fixtures for the Fix Model parity matrix.

use std::{
    collections::BTreeMap,
    io::{Cursor, Read, Write},
};

use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub(super) const BASE: &[u8] =
    include_bytes!("../../../../tests/parity/nozzle-flush-dataset/D1.3mf");

pub(super) type Mesh = (Vec<[f32; 3]>, Vec<[usize; 3]>);

pub(super) fn cube() -> Mesh {
    let vertices = vec![
        [-5.0, -5.0, -5.0],
        [5.0, -5.0, -5.0],
        [5.0, 5.0, -5.0],
        [-5.0, 5.0, -5.0],
        [-5.0, -5.0, 5.0],
        [5.0, -5.0, 5.0],
        [5.0, 5.0, 5.0],
        [-5.0, 5.0, 5.0],
    ];
    let triangles = vec![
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
    (vertices, triangles)
}

pub(super) fn open_edges() -> Mesh {
    let (vertices, mut triangles) = cube();
    triangles.pop();
    (vertices, triangles)
}

pub(super) fn flipped_faces() -> Mesh {
    let (vertices, triangles) = cube();
    let triangles = triangles.into_iter().map(|[a, b, c]| [a, c, b]).collect();
    (vertices, triangles)
}

pub(super) fn duplicated_faces() -> Mesh {
    let (vertices, mut triangles) = cube();
    triangles.push(triangles[0]);
    (vertices, triangles)
}

pub(super) fn degenerate_faces() -> Mesh {
    let (vertices, mut triangles) = cube();
    triangles.push([0, 0, 0]);
    (vertices, triangles)
}

pub(super) fn non_manifold_edges() -> Mesh {
    let (vertices, mut triangles) = cube();
    triangles.push([0, 1, 4]);
    (vertices, triangles)
}

pub(super) fn several_shells() -> Mesh {
    let (mut vertices, first) = cube();
    let (mut second_vertices, second) = cube();
    let offset = vertices.len();
    for vertex in &mut second_vertices {
        vertex[0] += 12.0;
    }
    vertices.extend(second_vertices);
    let mut triangles: Vec<[usize; 3]> = first;
    // The second shell is inward, so a repair must orient it while keeping both shells.
    triangles.extend(
        second
            .into_iter()
            .map(|[a, b, c]| [a + offset, c + offset, b + offset]),
    );
    (vertices, triangles)
}

pub(super) fn fixture(mesh: &Mesh) -> Vec<u8> {
    let (vertices, triangles) = mesh;
    let mut reader = ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if bytes
            .windows(b"<triangles>".len())
            .any(|w| w == b"<triangles>")
        {
            bytes = splice_mesh(&bytes, vertices, triangles);
        }
        writer
            .start_file(&name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn splice_mesh(xml: &[u8], vertices: &[[f32; 3]], triangles: &[[usize; 3]]) -> Vec<u8> {
    let mut xml = String::from_utf8(xml.to_vec()).unwrap();
    let vertices = vertices
        .iter()
        .map(|[x, y, z]| format!("     <vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>\n"))
        .collect::<String>();
    xml = replace_section(&xml, "vertices", &vertices);
    let triangles = triangles
        .iter()
        .map(|[a, b, c]| format!("     <triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>\n"))
        .collect::<String>();
    xml = replace_section(&xml, "triangles", &triangles);
    xml.into_bytes()
}

fn replace_section(xml: &str, tag: &str, body: &str) -> String {
    let open = xml.find(&format!("<{tag}>")).unwrap() + tag.len() + 2;
    let close = xml.find(&format!("</{tag}>")).unwrap();
    format!("{}{body}{}", &xml[..open], &xml[close..])
}

/// The model member's vertices and triangles as saved in a 3MF archive.
pub(super) fn read_mesh(archive: &[u8]) -> Mesh {
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut best = String::new();
    for index in 0..zip.len() {
        let mut member = zip.by_index(index).unwrap();
        if !member.name().ends_with(".model") {
            continue;
        }
        let mut body = String::new();
        member.read_to_string(&mut body).unwrap();
        if body.contains("<vertex") && body.len() > best.len() {
            best = body;
        }
    }
    let vertices = best
        .split("<vertex ")
        .skip(1)
        .filter_map(|part| part.split('>').next())
        .map(|part| [attr(part, "x"), attr(part, "y"), attr(part, "z")])
        .collect();
    let triangles = best
        .split("<triangle ")
        .skip(1)
        .filter_map(|part| part.split('>').next())
        .map(|part| {
            [
                attr_i(part, "v1") as usize,
                attr_i(part, "v2") as usize,
                attr_i(part, "v3") as usize,
            ]
        })
        .collect();
    (vertices, triangles)
}

/// All `<mesh_stat>` attribute maps in the archive, by document order.
pub(super) fn mesh_stats(archive: &[u8]) -> Vec<BTreeMap<String, i32>> {
    let mut zip = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut stats = Vec::new();
    for index in 0..zip.len() {
        let mut member = zip.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let Ok(body) = String::from_utf8(bytes) else {
            continue;
        };
        let mut rest = body.as_str();
        while let Some(start) = rest.find("<mesh_stat") {
            let tail = &rest[start..];
            let end = tail.find('>').unwrap();
            let tag = &tail[..end];
            let mut values = BTreeMap::new();
            for key in [
                "edges_fixed",
                "degenerate_facets",
                "facets_removed",
                "facets_reversed",
                "backwards_edges",
            ] {
                values.insert(key.to_owned(), attr_i(tag, key));
            }
            stats.push(values);
            rest = &tail[end + 1..];
        }
    }
    stats
}

fn attr(part: &str, key: &str) -> f32 {
    let start = part.find(&format!("{key}=\"")).unwrap() + key.len() + 2;
    part[start..].split('"').next().unwrap().parse().unwrap()
}

fn attr_i(part: &str, key: &str) -> i32 {
    let start = part.find(&format!("{key}=\"")).unwrap() + key.len() + 2;
    part[start..].split('"').next().unwrap().parse().unwrap()
}
