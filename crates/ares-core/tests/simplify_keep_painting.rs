//! Simplify apply follows the `keep_painting` preference (`GLGizmoSimplify.cpp:562-571`):
//! off clears every object volume's painting; on keeps other volumes and remaps the worked
//! volume's painted facets onto the simplified mesh with the shared `restore_painting` remap.

use std::io::{Cursor, Read, Write};

use ares_core::{ConfigOverrides, IndexedTriangleSet, PlaterSession, its_quadric_edge_collapse};

const PAINTED: &[u8] =
    include_bytes!("../../../tests/parity/painted-beam/painted-split-beam-on.3mf");

fn read_member(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut member = archive.by_name(name).unwrap();
    let mut text = String::new();
    member.read_to_string(&mut text).unwrap();
    text
}

fn rewrite_member(bytes: &[u8], name: &str, edit: impl Fn(&str) -> String) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let member_name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if member_name == name {
            data = edit(&String::from_utf8(data).unwrap()).into_bytes();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(member_name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn with_all_painting() -> Vec<u8> {
    let mut bytes = PAINTED.to_vec();
    let names: Vec<String> = {
        let archive = zip::ZipArchive::new(Cursor::new(&bytes)).unwrap();
        archive
            .file_names()
            .filter(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
            .map(str::to_owned)
            .collect()
    };
    for name in names {
        bytes = rewrite_member(&bytes, &name, |xml| {
            let start = xml.find("<triangle ").unwrap();
            let end = start + xml[start..].find("/>").unwrap();
            format!(
                "{} paint_supports=\"4\" paint_seam=\"4\" paint_fuzzy_skin=\"4\"{}",
                &xml[..end],
                &xml[end..]
            )
        });
    }
    bytes
}

fn simplify_volume(session: &PlaterSession, object: usize, volume_id: u32) -> IndexedTriangleSet {
    let volume = session.project().objects()[object]
        .volumes()
        .iter()
        .find(|volume| volume.id() == volume_id)
        .unwrap();
    let mut mesh = IndexedTriangleSet {
        vertices: volume
            .mesh()
            .vertices()
            .iter()
            .map(|point| [point.x as f32, point.y as f32, point.z as f32])
            .collect(),
        indices: volume.mesh().triangles().to_vec(),
    };
    its_quadric_edge_collapse(&mut mesh, 10, None, || Ok::<(), ()>(()), |_| {}).unwrap();
    mesh
}

fn object_volumes(session: &PlaterSession) -> (u32, Vec<u32>) {
    let object = &session.project().objects()[0];
    (
        object.id(),
        object.volumes().iter().map(|v| v.id()).collect(),
    )
}

fn paint_counts(session: &PlaterSession, object: u32, volumes: &[u32]) -> Vec<Vec<u32>> {
    volumes
        .iter()
        .map(|&volume| {
            session
                .painted_facets(object, volume)
                .unwrap()
                .counts
                .to_vec()
        })
        .collect()
}

fn saved_paint_attributes(session: &PlaterSession) -> Vec<String> {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
    archive
        .file_names()
        .filter(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
        .map(|name| read_member(&saved, name))
        .collect()
}

#[test]
fn simplify_clears_painting_when_keep_painting_is_off() {
    let mut session = PlaterSession::load(with_all_painting()).unwrap();
    let (object, volumes) = object_volumes(&session);
    assert!(
        paint_counts(&session, object, &volumes)
            .iter()
            .flatten()
            .any(|&c| c > 0)
    );
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let removed = session
        .apply_simplified_mesh(
            object,
            volumes[0],
            IndexedTriangleSet {
                vertices: simplified.vertices,
                indices: simplified.indices,
            },
            false,
        )
        .unwrap();
    assert!(removed);
    for counts in paint_counts(&session, object, &volumes) {
        assert!(counts.iter().all(|&count| count == 0), "{counts:?}");
    }
    for model in saved_paint_attributes(&session) {
        for attribute in [
            "paint_color=",
            "paint_supports=",
            "paint_seam=",
            "paint_fuzzy_skin=",
        ] {
            assert!(!model.contains(attribute), "{attribute}");
        }
    }
}

#[test]
fn simplify_remaps_worked_painting_and_keeps_other_volumes_when_keep_painting_is_on() {
    let mut session = PlaterSession::load(with_all_painting()).unwrap();
    let (object, volumes) = object_volumes(&session);
    let before = paint_counts(&session, object, &volumes);
    assert!(before.iter().flatten().any(|&c| c > 0));
    let simplified = simplify_volume(&session, 0, volumes[0]);
    let removed = session
        .apply_simplified_mesh(
            object,
            volumes[0],
            IndexedTriangleSet {
                vertices: simplified.vertices.clone(),
                indices: simplified.indices.clone(),
            },
            true,
        )
        .unwrap();
    assert!(!removed);
    let after = paint_counts(&session, object, &volumes);
    assert_eq!(after[1], before[1], "other volume painting must stay");
    assert!(
        after[0].iter().any(|&count| count > 0),
        "worked volume painting must be remapped: {:?}",
        after[0]
    );
    assert_eq!(
        session.project().objects()[0].volumes()[0]
            .mesh()
            .triangles(),
        simplified.indices
    );
    let saved = saved_paint_attributes(&session).join("\n");
    for attribute in [
        "paint_color=",
        "paint_supports=",
        "paint_seam=",
        "paint_fuzzy_skin=",
    ] {
        assert!(saved.contains(attribute), "kept {attribute}");
    }
}
