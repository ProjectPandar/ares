//! Simplify Model tool: the plater session apply step (`GLGizmoSimplify::apply_simplify`,
//! `Plater::clear_before_change_mesh`) and its undo snapshot.

use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, IndexedTriangleSet, PaintChannel, PlaterSession, its_quadric_edge_collapse,
};

const PAINTED: &[u8] =
    include_bytes!("../../../tests/parity/painted-beam/painted-split-beam-on.3mf");
const TIME_COST: &[u8] = include_bytes!("../../../tests/parity/summary/time-cost.3mf");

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

fn read_member(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut member = archive.by_name(name).unwrap();
    let mut text = String::new();
    member.read_to_string(&mut text).unwrap();
    text
}

/// Adds support, seam and fuzzy-skin leaves to the first triangle of every object mesh, which
/// already carries colour painting in the painted beam fixture.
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
            let mut patched = String::new();
            patched.push_str(&xml[..end]);
            patched.push_str(" paint_supports=\"4\" paint_seam=\"4\" paint_fuzzy_skin=\"4\"");
            patched.push_str(&xml[end..]);
            patched
        });
    }
    bytes
}

fn with_nonzero_mesh_stat() -> Vec<u8> {
    rewrite_member(TIME_COST, "Metadata/model_settings.config", |xml| {
        let start = xml.find("<mesh_stat ").unwrap();
        let end = start + xml[start..].find("/>").unwrap() + 2;
        let replacement = "<mesh_stat edges_fixed=\"7\" degenerate_facets=\"3\" facets_removed=\"2\" facets_reversed=\"1\" backwards_edges=\"4\"/>";
        format!("{}{}{}", &xml[..start], replacement, &xml[end..])
    })
}

fn object_volumes(session: &PlaterSession) -> Vec<(u32, Vec<u32>)> {
    session
        .project()
        .objects()
        .iter()
        .map(|object| {
            (
                object.id(),
                object.volumes().iter().map(|volume| volume.id()).collect(),
            )
        })
        .collect()
}

fn simplified(vertices: &[[f32; 3]], indices: &[[u32; 3]]) -> IndexedTriangleSet {
    let mut mesh = IndexedTriangleSet {
        vertices: vertices.to_vec(),
        indices: indices.to_vec(),
    };
    its_quadric_edge_collapse(&mut mesh, 4, None, || Ok::<(), ()>(()), |_| {}).unwrap();
    mesh
}

fn mesh_bits(
    session: &PlaterSession,
    object: usize,
    volume_id: u32,
) -> (Vec<[u32; 3]>, Vec<[u32; 3]>) {
    let volume = session.project().objects()[object]
        .volumes()
        .iter()
        .find(|volume| volume.id() == volume_id)
        .unwrap();
    let vertices = volume
        .mesh()
        .vertices()
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .map(|point| point.map(f32::to_bits))
        .collect();
    let indices = volume.mesh().triangles().to_vec();
    (vertices, indices)
}

fn paint_counts(session: &PlaterSession, object: u32, volumes: &[u32]) -> Vec<Vec<u32>> {
    volumes
        .iter()
        .map(|&volume| {
            session
                .painted_facets(object, volume, PaintChannel::Color)
                .unwrap()
                .counts
                .to_vec()
        })
        .collect()
}

fn assert_cleared(session: &PlaterSession, object: u32, volumes: &[u32]) {
    for counts in paint_counts(session, object, volumes) {
        assert!(counts.iter().all(|&count| count == 0), "{counts:?}");
    }
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
    for name in archive.file_names() {
        if name.starts_with("3D/Objects/") && name.ends_with(".model") {
            let xml = read_member(&saved, name);
            for attribute in [
                "paint_color=",
                "paint_supports=",
                "paint_seam=",
                "paint_fuzzy_skin=",
            ] {
                assert!(!xml.contains(attribute), "{name} kept {attribute}");
            }
        }
    }
}

#[test]
fn apply_writes_the_collapsed_mesh_clears_all_painting_and_undo_restores_it() {
    let mut session = PlaterSession::load(with_all_painting()).unwrap();
    let (object_id, volumes) = object_volumes(&session)[0].clone();
    let object = session
        .project()
        .objects()
        .iter()
        .position(|object| object.id() == object_id)
        .unwrap();
    let worked = volumes[0];
    let source = session.project().objects()[object]
        .volumes()
        .iter()
        .find(|volume| volume.id() == worked)
        .unwrap();
    let original_vertices: Vec<[f32; 3]> = source
        .mesh()
        .vertices()
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let original_indices = source.mesh().triangles().to_vec();
    let expected = simplified(&original_vertices, &original_indices);
    let other = volumes[1];
    let other_mesh = mesh_bits(&session, object, other);
    let before_paint = paint_counts(&session, object_id, &volumes);
    assert!(
        before_paint
            .iter()
            .any(|counts| counts.iter().any(|&count| count > 0))
    );
    let snapshot = session.snapshot();
    let original_worked_mesh = mesh_bits(&session, object, worked);

    let removed = session
        .apply_simplified_mesh(
            object_id,
            worked,
            IndexedTriangleSet {
                vertices: expected.vertices.clone(),
                indices: expected.indices.clone(),
            },
            false,
        )
        .unwrap();
    assert!(removed);
    let (actual_vertices, actual_indices) = mesh_bits(&session, object, worked);
    assert_eq!(
        actual_vertices,
        expected
            .vertices
            .iter()
            .map(|vertex| vertex.map(f32::to_bits))
            .collect::<Vec<_>>()
    );
    assert_eq!(actual_indices, expected.indices);
    assert_eq!(mesh_bits(&session, object, other), other_mesh);
    assert_cleared(&session, object_id, &volumes);

    session.load_snapshot(&snapshot);
    assert_eq!(mesh_bits(&session, object, worked), original_worked_mesh);
    assert_eq!(mesh_bits(&session, object, other), other_mesh);
    assert_eq!(paint_counts(&session, object_id, &volumes), before_paint);
    let restored = session.save_project(&ConfigOverrides::default()).unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(&restored)).unwrap();
    let mut all = String::new();
    for name in archive.file_names() {
        if name.starts_with("3D/Objects/") && name.ends_with(".model") {
            all.push_str(&read_member(&restored, name));
        }
    }
    for attribute in [
        "paint_color=",
        "paint_supports=",
        "paint_seam=",
        "paint_fuzzy_skin=",
    ] {
        assert!(all.contains(attribute), "undo lost {attribute}");
    }
}

#[test]
fn apply_keeps_source_transform_name_settings_and_zeroes_mesh_stat() {
    let mut session = PlaterSession::load(with_nonzero_mesh_stat()).unwrap();
    let (object_id, volumes) = object_volumes(&session)[0].clone();
    let object = session
        .project()
        .objects()
        .iter()
        .position(|object| object.id() == object_id)
        .unwrap();
    let worked = volumes[0];
    let source = session.project().objects()[object]
        .volumes()
        .iter()
        .find(|volume| volume.id() == worked)
        .unwrap();
    let transform = source.transform();
    let name = source.name().to_owned();
    let source_path = source.source_model_path().to_owned();
    let source_type = source.volume_type();
    let original_vertices: Vec<[f32; 3]> = source
        .mesh()
        .vertices()
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    let original_indices = source.mesh().triangles().to_vec();
    let expected = simplified(&original_vertices, &original_indices);
    let saved_before = session.save_project(&ConfigOverrides::default()).unwrap();
    let settings_before = read_member(&saved_before, "Metadata/model_settings.config");
    let lines_before: Vec<&str> = settings_before
        .lines()
        .filter(|line| {
            line.contains("source_")
                || line.contains("key=\"name\"")
                || line.contains("key=\"matrix\"")
        })
        .collect();

    session
        .apply_simplified_mesh(
            object_id,
            worked,
            IndexedTriangleSet {
                vertices: expected.vertices.clone(),
                indices: expected.indices.clone(),
            },
            false,
        )
        .unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let settings = read_member(&saved, "Metadata/model_settings.config");
    let lines_after: Vec<&str> = settings
        .lines()
        .filter(|line| {
            line.contains("source_")
                || line.contains("key=\"name\"")
                || line.contains("key=\"matrix\"")
        })
        .collect();
    assert_eq!(lines_after, lines_before);
    assert!(settings.contains(
        "<mesh_stat edges_fixed=\"0\" degenerate_facets=\"0\" facets_removed=\"0\" facets_reversed=\"0\" backwards_edges=\"0\"/>"
    ));
    let volume = session.project().objects()[object]
        .volumes()
        .iter()
        .find(|volume| volume.id() == worked)
        .unwrap();
    assert_eq!(volume.transform(), transform);
    assert_eq!(volume.name(), name);
    assert_eq!(volume.source_model_path(), source_path);
    assert_eq!(volume.volume_type(), source_type);
    assert_eq!(mesh_bits(&session, object, worked).1, expected.indices);
    let archive = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
    let triangles: usize = archive
        .file_names()
        .filter(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
        .map(|name| read_member(&saved, name).matches("<triangle ").count())
        .sum();
    assert_eq!(triangles, expected.indices.len());
}

#[test]
fn malformed_simplified_meshes_are_rejected_without_changing_the_model() {
    let mut session = PlaterSession::load(with_all_painting()).unwrap();
    let (object_id, volumes) = object_volumes(&session)[0].clone();
    let object = session
        .project()
        .objects()
        .iter()
        .position(|object| object.id() == object_id)
        .unwrap();
    let worked = volumes[0];
    let before = mesh_bits(&session, object, worked);
    let paint = paint_counts(&session, object_id, &volumes);
    for (vertices, indices) in [
        (vec![[0.0, 0.0, 0.0]], vec![[0, 1, 2]]),
        (vec![[0.0; 3], [1.0; 3], [2.0; 3]], vec![[0, 1, 9]]),
    ] {
        assert!(
            session
                .apply_simplified_mesh(
                    object_id,
                    worked,
                    IndexedTriangleSet { vertices, indices },
                    false,
                )
                .is_err()
        );
        assert_eq!(mesh_bits(&session, object, worked), before);
        assert_eq!(paint_counts(&session, object_id, &volumes), paint);
    }
}
