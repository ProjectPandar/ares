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
