#![cfg(target_os = "linux")]

use std::io::{Cursor, Write};

use zip::ZipWriter;

pub(super) fn box_stl(s: f32) -> Vec<u8> {
    box_dims(s, s, s)
}

pub(super) fn box_dims(sx: f32, sy: f32, sz: f32) -> Vec<u8> {
    let o = [0.0, 0.0, 0.0];
    let x = [sx, 0.0, 0.0];
    let y = [0.0, sy, 0.0];
    let z = [0.0, 0.0, sz];
    let xy = [sx, sy, 0.0];
    let xz = [sx, 0.0, sz];
    let yz = [0.0, sy, sz];
    let xyz = [sx, sy, sz];
    let facets = [
        [o, y, xy],
        [o, xy, x],
        [z, xyz, yz],
        [z, xz, xyz],
        [y, yz, xyz],
        [o, z, yz],
        [o, yz, y],
        [x, xy, xyz],
        [x, xyz, xz],
        [o, x, xz],
        [o, xz, z],
        [y, xyz, xy],
    ];
    let mut bytes = vec![0_u8; 80];
    bytes.extend((facets.len() as u32).to_le_bytes());
    for facet in facets {
        bytes.extend([0_u8; 12]);
        for vertex in facet {
            for coordinate in vertex {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0_u8; 2]);
    }
    bytes
}

fn binary_stl(vertices: &[[f32; 3]], faces: &[[usize; 3]]) -> Vec<u8> {
    let mut bytes = vec![0_u8; 80];
    bytes.extend((faces.len() as u32).to_le_bytes());
    for face in faces {
        bytes.extend([0_u8; 12]);
        for &index in face {
            for coordinate in vertices[index] {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0_u8; 2]);
    }
    bytes
}

pub(super) fn prism_stl(sides: usize, radius: f32, height: f32) -> Vec<u8> {
    let mut vertices = vec![[0.0, 0.0, 0.0], [0.0, 0.0, height]];
    for index in 0..sides {
        let angle = std::f32::consts::TAU * index as f32 / sides as f32;
        vertices.push([radius * angle.cos(), radius * angle.sin(), 0.0]);
        vertices.push([radius * angle.cos(), radius * angle.sin(), height]);
    }
    let mut faces = Vec::new();
    for index in 0..sides {
        let next = (index + 1) % sides;
        let bottom = 2 + index * 2;
        let top = bottom + 1;
        let next_bottom = 2 + next * 2;
        let next_top = next_bottom + 1;
        faces.push([0, next_bottom, bottom]);
        faces.push([1, top, next_top]);
        faces.push([bottom, next_bottom, next_top]);
        faces.push([bottom, next_top, top]);
    }
    binary_stl(&vertices, &faces)
}

pub(super) fn icosphere_stl(radius: f32) -> Vec<u8> {
    let phi = (1.0 + 5.0_f32.sqrt()) / 2.0;
    let mut vertices = Vec::new();
    for &(x, y, z) in &[
        (-1.0, phi, 0.0),
        (1.0, phi, 0.0),
        (-1.0, -phi, 0.0),
        (1.0, -phi, 0.0),
        (0.0, -1.0, phi),
        (0.0, 1.0, phi),
        (0.0, -1.0, -phi),
        (0.0, 1.0, -phi),
        (phi, 0.0, -1.0),
        (phi, 0.0, 1.0),
        (-phi, 0.0, -1.0),
        (-phi, 0.0, 1.0),
    ] {
        let length = (x * x + y * y + z * z).sqrt();
        vertices.push([
            radius * x / length,
            radius * y / length,
            radius * z / length,
        ]);
    }
    let mut faces = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    let mut midpoints = std::collections::HashMap::new();
    let mut refined = Vec::with_capacity(faces.len() * 4);
    for face in faces.drain(..) {
        let mut midpoint = |a: usize, b: usize| -> usize {
            let key = if a < b { (a, b) } else { (b, a) };
            *midpoints.entry(key).or_insert_with(|| {
                let va = vertices[a];
                let vb = vertices[b];
                let mid = [va[0] + vb[0], va[1] + vb[1], va[2] + vb[2]];
                let length = (mid[0] * mid[0] + mid[1] * mid[1] + mid[2] * mid[2]).sqrt();
                let scale = radius / length;
                let index = vertices.len();
                vertices.push([mid[0] * scale, mid[1] * scale, mid[2] * scale]);
                index
            })
        };
        let [a, b, c] = face;
        let ab = midpoint(a, b);
        let bc = midpoint(b, c);
        let ca = midpoint(c, a);
        refined.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
    }
    binary_stl(&vertices, &refined)
}

pub(super) fn plain_two_object_last_two_volumes_3mf() -> Vec<u8> {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"><resources>",
    );
    for (index, size) in [10.0_f32, 4.0].into_iter().enumerate() {
        let id = index + 1;
        xml.push_str(&format!(
            "<object id=\"{id}\" name=\"part{id}\" type=\"model\"><mesh><vertices>"
        ));
        for (x, y, z) in [
            (0.0, 0.0, 0.0),
            (size, 0.0, 0.0),
            (size, size, 0.0),
            (0.0, size, 0.0),
            (0.0, 0.0, size),
            (size, 0.0, size),
            (size, size, size),
            (0.0, size, size),
        ] {
            xml.push_str(&format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"));
        }
        xml.push_str("</vertices><triangles>");
        for (a, b, c) in [
            (0, 2, 1),
            (0, 3, 2),
            (4, 5, 6),
            (4, 6, 7),
            (1, 2, 6),
            (1, 6, 5),
            (2, 3, 7),
            (2, 7, 6),
            (3, 0, 4),
            (3, 4, 7),
            (0, 1, 5),
            (0, 5, 4),
        ] {
            xml.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"));
        }
        xml.push_str("</triangles></mesh></object>");
    }
    xml.push_str("<object id=\"3\" name=\"twoparts\" type=\"model\"><components><component objectid=\"2\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"/><component objectid=\"2\" transform=\"1 0 0 0 1 0 0 0 1 6 0 0\"/></components></object></resources><build><item objectid=\"1\"/><item objectid=\"3\"/></build></model>");
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", options).unwrap();
    zip.write_all(b"<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>").unwrap();
    zip.start_file("_rels/.rels", options).unwrap();
    zip.write_all(b"<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel-1\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>").unwrap();
    zip.start_file("3D/3dmodel.model", options).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}

pub(super) fn box_obj(s: f32) -> Vec<u8> {
    let vertices = [
        (0.0, 0.0, 0.0),
        (s, 0.0, 0.0),
        (s, s, 0.0),
        (0.0, s, 0.0),
        (0.0, 0.0, s),
        (s, 0.0, s),
        (s, s, s),
        (0.0, s, s),
    ];
    let faces = [
        (1, 3, 2),
        (1, 4, 3),
        (5, 6, 7),
        (5, 7, 8),
        (2, 3, 7),
        (2, 7, 6),
        (3, 4, 8),
        (3, 8, 7),
        (4, 1, 5),
        (4, 5, 8),
        (1, 2, 6),
        (1, 6, 5),
    ];
    let mut out = String::new();
    for (x, y, z) in vertices {
        out.push_str(&format!("v {x} {y} {z}\n"));
    }
    for (a, b, c) in faces {
        out.push_str(&format!("f {a} {b} {c}\n"));
    }
    out.into_bytes()
}

pub(super) fn box_3mf(objects: &[(f32, &str)]) -> Vec<u8> {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><model unit=\"millimeter\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\"><resources>",
    );
    for (index, (s, name)) in objects.iter().enumerate() {
        let id = index + 1;
        xml.push_str(&format!(
            "<object id=\"{id}\" name=\"{name}\" type=\"model\"><mesh><vertices>"
        ));
        for (x, y, z) in [
            (0.0, 0.0, 0.0),
            (*s, 0.0, 0.0),
            (*s, *s, 0.0),
            (0.0, *s, 0.0),
            (0.0, 0.0, *s),
            (*s, 0.0, *s),
            (*s, *s, *s),
            (0.0, *s, *s),
        ] {
            xml.push_str(&format!("<vertex x=\"{x}\" y=\"{y}\" z=\"{z}\"/>"));
        }
        xml.push_str("</vertices><triangles>");
        for (a, b, c) in [
            (0, 2, 1),
            (0, 3, 2),
            (4, 5, 6),
            (4, 6, 7),
            (1, 2, 6),
            (1, 6, 5),
            (2, 3, 7),
            (2, 7, 6),
            (3, 0, 4),
            (3, 4, 7),
            (0, 1, 5),
            (0, 5, 4),
        ] {
            xml.push_str(&format!("<triangle v1=\"{a}\" v2=\"{b}\" v3=\"{c}\"/>"));
        }
        xml.push_str("</triangles></mesh></object>");
    }
    xml.push_str("</resources><build>");
    for index in 1..=objects.len() {
        xml.push_str(&format!("<item objectid=\"{index}\"/>"));
    }
    xml.push_str("</build></model>");
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("[Content_Types].xml", options).unwrap();
    zip.write_all(b"<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/></Types>").unwrap();
    zip.start_file("_rels/.rels", options).unwrap();
    zip.write_all(b"<?xml version=\"1.0\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Target=\"/3D/3dmodel.model\" Id=\"rel-1\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/></Relationships>").unwrap();
    zip.start_file("3D/3dmodel.model", options).unwrap();
    zip.write_all(xml.as_bytes()).unwrap();
    zip.finish().unwrap().into_inner()
}
