use std::io::{Cursor, Read, Write};

use ares_core::load_project;

const SHARED: &[u8] = include_bytes!("../../../tests/parity/shared-mesh-components.3mf");
const SAVED: &[u8] = include_bytes!("../../../tests/parity/export-stl-saved-project/saved.3mf");

fn replace_member(input: &[u8], target: &str, edit: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == target {
            bytes = edit(&bytes);
        }
        out.start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        out.write_all(&bytes).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn root_model_mesh_loads_with_its_components() {
    let project = load_project(SHARED).unwrap();
    let triangles: usize = project
        .objects()
        .iter()
        .flat_map(|object| object.volumes())
        .map(|volume| volume.mesh().triangles().len())
        .sum();
    assert_eq!(project.objects().len(), 1);
    assert_eq!(project.objects()[0].volumes().len(), 4);
    assert_eq!(triangles, 48);
}

#[test]
fn text_inside_root_mesh_is_ignored_like_xml_deserialization() {
    let damaged = replace_member(SHARED, "3D/3dmodel.model", |model| {
        let text = std::str::from_utf8(model).unwrap();
        text.replacen("<triangle ", "!<triangle ", 1).into_bytes()
    });
    assert!(load_project(&damaged).is_ok());
}

#[test]
fn text_between_mesh_triangles_is_refused() {
    let damaged = replace_member(SHARED, "3D/3dmodel.model", |model| {
        let text = std::str::from_utf8(model).unwrap();
        let bytes = text.as_bytes();
        let first = text.find("<triangle ").unwrap();
        let second = text[first + 1..].find("<triangle ").unwrap() + first + 1;
        let mut out = bytes[..second].to_vec();
        out.push(b'!');
        out.extend_from_slice(&bytes[second..]);
        out
    });
    assert!(load_project(&damaged).is_err());
}

#[test]
fn malformed_root_mesh_after_last_triangle_is_refused() {
    let damaged = replace_member(SHARED, "3D/3dmodel.model", |model| {
        let text = std::str::from_utf8(model).unwrap();
        text.replacen("</mesh>", "</mes>", 1).into_bytes()
    });
    assert!(load_project(&damaged).is_err());
    let text = replace_member(SAVED, "3D/3dmodel.model", |model| {
        let text = std::str::from_utf8(model).unwrap();
        text.replacen("</resources>", "</resource>", 1).into_bytes()
    });
    assert!(load_project(&text).is_err());
}
