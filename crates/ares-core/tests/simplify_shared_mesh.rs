//! Simplify one of two objects that share one loaded mesh; the other object and its saved
//! 3MF resource stay separate and unchanged.

use std::io::{Cursor, Read};

use ares_core::{ConfigOverrides, IndexedTriangleSet, PlaterSession, its_quadric_edge_collapse};

type WorldMesh = (Vec<[u32; 3]>, Vec<[i64; 3]>);

const SHARED: &[u8] =
    include_bytes!("../../../tests/parity/shared-mesh-centering/explicit-shared.3mf");

fn read_member(bytes: &[u8], name: &str) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut member = archive.by_name(name).unwrap();
    let mut text = String::new();
    member.read_to_string(&mut text).unwrap();
    text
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

fn object_index(session: &PlaterSession, id: u32) -> usize {
    session
        .project()
        .objects()
        .iter()
        .position(|object| object.id() == id)
        .unwrap_or_else(|| {
            panic!(
                "missing object {id}; has {:?}",
                session
                    .project()
                    .objects()
                    .iter()
                    .map(|object| object.id())
                    .collect::<Vec<_>>()
            )
        })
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

fn simplified(vertices: &[[f32; 3]], indices: &[[u32; 3]]) -> IndexedTriangleSet {
    let mut mesh = IndexedTriangleSet {
        vertices: vertices.to_vec(),
        indices: indices.to_vec(),
    };
    its_quadric_edge_collapse(&mut mesh, 4, None, || Ok::<(), ()>(()), |_| {}).unwrap();
    mesh
}

#[test]
fn simplifying_one_of_two_shared_mesh_objects_saves_two_meshes_and_reloads_equal() {
    let mut session = PlaterSession::load(SHARED.to_vec()).unwrap();
    let objects = object_volumes(&session);
    assert_eq!(objects.len(), 2);
    let (first_id, first_volumes) = objects[0].clone();
    let (second_id, second_volumes) = objects[1].clone();
    let first_object = object_index(&session, first_id);
    let second_object = object_index(&session, second_id);
    let (worked, other) = (first_volumes[0], second_volumes[0]);
    let source = session.project().objects()[first_object]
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
    let second_before = mesh_bits(&session, second_object, other);
    assert_eq!(mesh_bits(&session, first_object, worked), second_before);
    session
        .apply_simplified_mesh(
            first_id,
            worked,
            IndexedTriangleSet {
                vertices: expected.vertices.clone(),
                indices: expected.indices.clone(),
            },
            false,
        )
        .unwrap();
    assert_eq!(
        mesh_bits(&session, first_object, worked).1,
        expected.indices
    );
    assert_eq!(mesh_bits(&session, second_object, other), second_before);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let archive = zip::ZipArchive::new(Cursor::new(&saved)).unwrap();
    let models: Vec<String> = archive
        .file_names()
        .filter(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
        .map(str::to_owned)
        .collect();
    assert!(models.len() >= 2);
    let mut counts: Vec<usize> = models
        .iter()
        .map(|name| read_member(&saved, name).matches("<triangle ").count())
        .collect();
    counts.sort_unstable();
    assert_eq!(counts[0], expected.indices.len());
    assert_eq!(counts[counts.len() - 1], second_before.1.len());
    let reopened = PlaterSession::load(saved).unwrap();
    assert_eq!(reopened.project().objects().len(), 2);
    let world_mesh = |session: &PlaterSession, object: usize, volume_id: u32| {
        let item = &session.project().objects()[object];
        let instance = item.instances()[0].transform();
        let volume = item
            .volumes()
            .iter()
            .find(|volume| volume.id() == volume_id)
            .unwrap();
        let mut points: Vec<[i64; 3]> = volume
            .mesh()
            .vertices()
            .iter()
            .map(|point| instance.transform_point(volume.transform().transform_point(*point)))
            .map(|point| {
                [
                    (point.x * 1e4).round() as i64,
                    (point.y * 1e4).round() as i64,
                    (point.z * 1e4).round() as i64,
                ]
            })
            .collect();
        points.sort_unstable();
        (volume.mesh().triangles().to_vec(), points)
    };
    let mut expected_meshes = vec![
        world_mesh(&session, first_object, worked),
        world_mesh(&session, second_object, other),
    ];
    expected_meshes.sort();
    let mut reopened_meshes: Vec<WorldMesh> = object_volumes(&reopened)
        .iter()
        .map(|(id, volumes)| world_mesh(&reopened, object_index(&reopened, *id), volumes[0]))
        .collect();
    reopened_meshes.sort();
    assert_eq!(reopened_meshes, expected_meshes);
}
