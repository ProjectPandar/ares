use std::{
    fs,
    io::{Cursor, Write},
};

use zip::{ZipWriter, write::SimpleFileOptions};

use super::{ares, native, write_native_presets};
use crate::OrcaRunner;

pub(super) type Mesh = (Vec<[f32; 3]>, Vec<[usize; 3]>);

#[test]
fn cli_repair_export_stl_inverted_inner_matches_native() {
    compare_mesh("RepairShell.3mf", shells());
}

#[test]
fn cli_repair_export_stl_nested_outward_shell_removed_matches_native() {
    compare_mesh("RepairNestedOutward.3mf", nested_outward());
}

#[test]
fn cli_repair_export_stl_disjoint_inverted_shell_reversed_matches_native() {
    compare_mesh("RepairDisjointInverted.3mf", disjoint_inverted());
}

#[test]
fn cli_repair_export_stl_nested_mixed_shell_rewritten_matches_native() {
    compare_mesh("RepairNestedMixed.3mf", nested_mixed());
}

#[test]
fn cli_repair_export_stl_crossing_outward_shells_matches_native() {
    compare_mesh("RepairCrossingOutward.3mf", crossing_outward());
}

#[test]
fn cli_repair_export_stl_crossing_inverted_shell_reversed_matches_native() {
    compare_mesh("RepairCrossingInverted.3mf", crossing_inverted());
}

fn compare_mesh(name: &str, mesh: Mesh) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    fs::write(runner.work_dir().join(name), mesh_3mf(mesh)).unwrap();
    write_native_presets(runner.work_dir());
    let expected = native(&runner, name, false, true);
    let actual = ares(&runner, name, false, true);
    assert_eq!(expected.len(), 1, "{}", runner.work_dir().display());
    assert_eq!(actual.len(), 1, "{}", runner.work_dir().display());
    assert_eq!(
        facets(&actual[0].1),
        facets(&expected[0].1),
        "{}",
        runner.work_dir().display()
    );
}

fn facets(bytes: &[u8]) -> Vec<[[f32; 3]; 3]> {
    assert!(bytes.len() >= 84 && (bytes.len() - 84).is_multiple_of(50));
    bytes[84..]
        .as_chunks::<50>()
        .0
        .iter()
        .map(|facet| {
            let point = |index: usize| {
                let at = |offset: usize| {
                    f32::from_le_bytes(facet[offset..offset + 4].try_into().unwrap())
                };
                let base = 12 + 12 * index;
                [at(base), at(base + 4), at(base + 8)]
            };
            [point(0), point(1), point(2)]
        })
        .collect()
}

fn mesh_3mf((vertices, triangles): Mesh) -> Vec<u8> {
    let mut xml = String::from(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" name="Shell" type="model"><mesh><vertices>"#,
    );
    for [x, y, z] in vertices {
        xml += &format!(r#"<vertex x="{x}" y="{y}" z="{z}"/>"#);
    }
    xml += "</vertices><triangles>";
    for [v1, v2, v3] in triangles {
        xml += &format!(r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#);
    }
    xml += r#"</triangles></mesh></object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 32 44 0"/></build></model>"#;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        ("3D/3dmodel.model", xml.as_str()),
    ] {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

pub(super) fn box_mesh(lo: [f32; 3], hi: [f32; 3]) -> Mesh {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let vertices = vec![
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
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

pub(super) fn joined(parts: Vec<Mesh>) -> Mesh {
    let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
    for (part_vertices, part_triangles) in parts {
        let offset = vertices.len();
        vertices.extend(part_vertices);
        triangles.extend(
            part_triangles
                .into_iter()
                .map(|[a, b, c]| [a + offset, b + offset, c + offset]),
        );
    }
    (vertices, triangles)
}

fn interleaved(parts: Vec<Mesh>) -> Mesh {
    let width = parts
        .iter()
        .map(|(vertices, _)| vertices.len())
        .max()
        .unwrap_or(0);
    let mut vertices = Vec::new();
    let mut remap: Vec<Vec<usize>> = parts
        .iter()
        .map(|(part_vertices, _)| vec![0; part_vertices.len()])
        .collect();
    for index in 0..width {
        for (part, map) in parts.iter().zip(remap.iter_mut()) {
            if index < part.0.len() {
                map[index] = vertices.len();
                vertices.push(part.0[index]);
            }
        }
    }
    let rows = parts
        .iter()
        .map(|(_, faces)| faces.len())
        .max()
        .unwrap_or(0);
    let mut triangles = Vec::new();
    for row in 0..rows {
        for (part, map) in parts.iter().zip(&remap) {
            if let Some(&[a, b, c]) = part.1.get(row) {
                triangles.push([map[a], map[b], map[c]]);
            }
        }
    }
    (vertices, triangles)
}

fn inverted((vertices, triangles): Mesh) -> Mesh {
    (
        vertices,
        triangles.into_iter().map(|[a, b, c]| [a, c, b]).collect(),
    )
}

fn nested_outward() -> Mesh {
    interleaved(vec![
        box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]),
        box_mesh([-2.5, -2.5, -2.5], [2.5, 2.5, 2.5]),
    ])
}

fn disjoint_inverted() -> Mesh {
    interleaved(vec![
        box_mesh([-6.0, -3.0, -3.0], [-2.0, 3.0, 3.0]),
        inverted(box_mesh([2.0, -3.0, -3.0], [6.0, 3.0, 3.0])),
    ])
}

fn nested_mixed() -> Mesh {
    interleaved(vec![
        box_mesh([-6.0, -6.0, -5.0], [6.0, 6.0, 5.0]),
        inverted(box_mesh([-4.0, -4.0, -5.0], [4.0, 4.0, 5.0])),
        inverted(box_mesh([-2.0, -2.0, -5.0], [2.0, 2.0, 5.0])),
    ])
}

fn crossing_outward() -> Mesh {
    joined(vec![
        box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
        box_mesh([5.0, 5.0, 5.0], [15.0, 15.0, 15.0]),
    ])
}

fn crossing_inverted() -> Mesh {
    joined(vec![
        box_mesh([0.0, 0.0, 0.0], [10.0, 10.0, 10.0]),
        inverted(box_mesh([5.0, 5.0, 5.0], [15.0, 15.0, 15.0])),
    ])
}

fn shells() -> Mesh {
    joined(vec![
        box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]),
        inverted(box_mesh([-2.5, -2.5, -2.5], [2.5, 2.5, 2.5])),
    ])
}
