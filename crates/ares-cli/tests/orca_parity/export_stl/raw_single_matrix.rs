use std::f64::consts::PI;
use std::io::{Cursor, Write};

use super::plain_raw::compare_plain_raw;

pub(super) type Shape = (Vec<[f64; 3]>, Vec<[usize; 3]>);

// ModelInstance::transform_mesh (Model.cpp:3184) casts `item * translate(center)`
// once per vertex after ensure_on_bed grounds it (OrcaSlicer.cpp:1978).
#[test]
fn cli_top_level_export_stl_raw_plain_multi_inexact_restoration_matches_native() {
    let tetra = tetra([0.1, 0.2, 0.3], 1.0);
    let cube = cuboid([0.0; 3], [20.0; 3]);
    compare_plain_raw(
        "raw-plain-multi-inexact",
        &[(
            "multi.3mf",
            plain_3mf(&[("alpha", &tetra, None), ("beta", &cube, None)]),
        )],
        false,
        &["obj_1_alpha.stl", "obj_2_beta.stl"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_inexact_box_z_translation_matches_native() {
    compare_plain(
        "raw-plain-inexact-tz",
        &inexact_box(),
        "1 0 0 0 1 0 0 0 1 0 0 5.25",
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_cylinder_fractional_translation_matches_native() {
    compare_plain(
        "raw-plain-cylinder-fractional",
        &cylinder(),
        "1 0 0 0 1 0 0 0 1 33.333 66.667 1.111",
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_rotated_about_x_matches_native() {
    let (sin, cos) = (PI / 6.0).sin_cos();
    compare_plain(
        "raw-plain-rotated-x",
        &inexact_box(),
        &format!("1 0 0 0 {cos} {sin} 0 {} {cos} 40 30 10", -sin),
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_mirrored_in_x_matches_native() {
    compare_plain(
        "raw-plain-mirrored-x",
        &inexact_box(),
        "-1 0 0 0 1 0 0 0 1 120 10 0",
    );
}

#[test]
fn cli_top_level_export_stl_raw_plain_rotated_about_z_matches_native() {
    compare_plain(
        "raw-plain-rotated-z",
        &tetra([2.0, 3.0, 5.0], 7.0),
        "0 1 0 -1 0 0 0 0 1 60 70 7",
    );
}

// The STL volume keeps its centering offset (Model.cpp:2793-2810), so the
// volume and instance matrices each cast once.
#[test]
fn cli_top_level_export_stl_raw_stl_inexact_restoration_matches_native() {
    let (vertices, faces) = inexact_box();
    compare_plain_raw(
        "raw-stl-inexact",
        &[("inexact.stl", binary_stl(&vertices, &faces))],
        false,
        &["obj_1_inexact.stl"],
    );
}

fn compare_plain(label: &str, shape: &Shape, transform: &str) {
    compare_plain_raw(
        label,
        &[("model.3mf", plain_3mf(&[("model", shape, Some(transform))]))],
        false,
        &["obj_1_model.stl"],
    );
}

pub(super) fn inexact_box() -> Shape {
    cuboid([0.1, 0.2, 0.3], [100.3, 50.7, 20.9])
}

pub(super) fn cuboid(min: [f64; 3], max: [f64; 3]) -> Shape {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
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
    let faces = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    (vertices, faces)
}

fn tetra([x, y, z]: [f64; 3], size: f64) -> Shape {
    let vertices = vec![
        [x, y, z],
        [x + size, y, z],
        [x, y + size, z],
        [x, y, z + size],
    ];
    (vertices, vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]])
}

pub(super) fn cylinder() -> Shape {
    const SEGMENTS: usize = 64;
    let ([cx, cy], [z0, z1], radius) = ([17.3, -4.1], [0.37, 13.91], 9.87);
    let mut vertices = Vec::with_capacity(2 * SEGMENTS + 2);
    for z in [z0, z1] {
        for k in 0..SEGMENTS {
            let angle = 2.0 * PI * k as f64 / SEGMENTS as f64 + 0.1234567;
            vertices.push([cx + radius * angle.cos(), cy + radius * angle.sin(), z]);
        }
    }
    vertices.extend([[cx, cy, z0], [cx, cy, z1]]);
    let (bottom, top) = (2 * SEGMENTS, 2 * SEGMENTS + 1);
    let mut faces = Vec::with_capacity(4 * SEGMENTS);
    for k in 0..SEGMENTS {
        let next = (k + 1) % SEGMENTS;
        faces.extend([
            [bottom, next, k],
            [top, SEGMENTS + k, SEGMENTS + next],
            [k, next, SEGMENTS + next],
            [k, SEGMENTS + next, SEGMENTS + k],
        ]);
    }
    (vertices, faces)
}

pub(super) fn plain_3mf(objects: &[(&str, &Shape, Option<&str>)]) -> Vec<u8> {
    let mut resources = String::new();
    let mut build = String::new();
    for (index, (name, (vertices, faces), transform)) in objects.iter().enumerate() {
        let id = index + 1;
        resources.push_str(&format!(
            "<object id=\"{id}\" name=\"{name}\"><mesh><vertices>"
        ));
        for [x, y, z] in vertices {
            resources.push_str(&format!("<vertex x=\"{x:.6}\" y=\"{y:.6}\" z=\"{z:.6}\"/>"));
        }
        resources.push_str("</vertices><triangles>");
        for [a, b, c] in faces {
            resources.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"));
        }
        resources.push_str("</triangles></mesh></object>");
        match transform {
            Some(transform) => build.push_str(&format!(
                "<item objectid=\"{id}\" transform=\"{transform}\"/>"
            )),
            None => build.push_str(&format!("<item objectid=\"{id}\"/>")),
        }
    }
    let model = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" xml:lang=\"en-US\" \
         xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\
         <resources>{resources}</resources><build>{build}</build></model>"
    );
    let members = [
        (
            "[Content_Types].xml",
            "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
             <Default ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\" Extension=\"model\"/>\
             <Default ContentType=\"application/vnd.openxmlformats-package.relationships+xml\" Extension=\"rels\"/></Types>",
        ),
        (
            "_rels/.rels",
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\
             <Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
             <Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" \
             Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>",
        ),
        ("3D/3dmodel.model", model.as_str()),
    ];
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in members {
        archive
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        archive.write_all(content.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

fn binary_stl(vertices: &[[f64; 3]], faces: &[[usize; 3]]) -> Vec<u8> {
    let mut bytes = vec![0u8; 80];
    bytes.extend_from_slice(&(faces.len() as u32).to_le_bytes());
    for face in faces {
        bytes.extend_from_slice(&[0u8; 12]);
        for &index in face {
            for coordinate in vertices[index] {
                bytes.extend_from_slice(&(coordinate as f32).to_le_bytes());
            }
        }
        bytes.extend_from_slice(&[0u8; 2]);
    }
    bytes
}
