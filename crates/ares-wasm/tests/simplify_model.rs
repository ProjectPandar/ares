//! WASM-side Simplify Model adapters: the detached `simplifyMesh` computation and the plater
//! session's `applySimplifiedMesh` plus snapshot restore.
use std::io::{Cursor, Read};

use ares_wasm::PlaterSession;

const TIME_COST: &[u8] = include_bytes!("../../../tests/parity/summary/time-cost.3mf");

fn saved_triangle_count(bytes: &[u8]) -> usize {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let name = archive
        .file_names()
        .find(|name| name.starts_with("3D/Objects/") && name.ends_with(".model"))
        .unwrap()
        .to_owned();
    let mut model = String::new();
    archive
        .by_name(&name)
        .unwrap()
        .read_to_string(&mut model)
        .unwrap();
    model.matches("<triangle ").count()
}

#[test]
fn simplify_mesh_returns_collapsed_arrays_and_the_last_error() {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    // A 4x4x4 grid of quads: enough edges to collapse to a smaller closed-ish mesh.
    for z in 0..5 {
        for y in 0..5 {
            for x in 0..5 {
                vertices.extend_from_slice(&[x as f32, y as f32, z as f32]);
            }
        }
    }
    for z in 0..4 {
        for y in 0..4 {
            for x in 0..4 {
                let a = (z * 25 + y * 5 + x) as u32;
                let b = a + 1;
                let c = a + 5;
                let d = c + 1;
                let e = a + 25;
                let f = e + 1;
                let g = e + 5;
                let h = g + 1;
                indices.extend_from_slice(&[a, b, d, a, d, c, e, g, h, e, h, f]);
                indices.extend_from_slice(&[a, e, f, a, f, b, c, d, h, c, h, g]);
                indices.extend_from_slice(&[a, c, g, a, g, e, b, f, h, b, h, d]);
            }
        }
    }
    let mut expected = ares_core::IndexedTriangleSet {
        vertices: vertices.as_chunks::<3>().0.to_vec(),
        indices: indices.as_chunks::<3>().0.to_vec(),
    };
    let mut expected_error = f32::MAX;
    ares_core::its_quadric_edge_collapse(
        &mut expected,
        40,
        Some(&mut expected_error),
        || Ok::<(), ()>(()),
        |_| {},
    )
    .unwrap();
    let mut data = ares_wasm::simplify_mesh(vertices, indices, 40, f32::MAX, None).unwrap();
    assert_eq!(
        data.take_vertices(),
        expected.vertices.into_iter().flatten().collect::<Vec<_>>()
    );
    assert_eq!(
        data.take_indices(),
        expected.indices.into_iter().flatten().collect::<Vec<_>>()
    );
    assert_eq!(data.max_error().to_bits(), expected_error.to_bits());
}

#[test]
fn plater_session_applies_simplified_mesh_and_snapshot_restores_original() {
    let mut session =
        PlaterSession::from_bytes(TIME_COST.to_vec(), "time-cost.3mf".to_owned()).unwrap();
    let mut scene = session.scene().unwrap();
    let metadata: serde_json::Value = serde_json::from_str(&scene.metadata()).unwrap();
    let object = metadata["objects"][0]["id"].as_u64().unwrap() as u32;
    let volume_meta = &metadata["objects"][0]["volumes"][0];
    let volume = volume_meta["id"].as_u64().unwrap() as u32;
    let vertex_offset = volume_meta["vertexOffset"].as_u64().unwrap() as usize;
    let vertex_count = volume_meta["vertexCount"].as_u64().unwrap() as usize;
    let index_offset = volume_meta["indexOffset"].as_u64().unwrap() as usize;
    let index_count = volume_meta["indexCount"].as_u64().unwrap() as usize;
    let positions = scene.take_positions();
    let all_indices = scene.take_indices();
    let vertices: Vec<f32> =
        positions[vertex_offset * 3..(vertex_offset + vertex_count) * 3].to_vec();
    let indices: Vec<u32> = all_indices[index_offset..index_offset + index_count].to_vec();
    assert_eq!(saved_triangle_count(TIME_COST), index_count / 3);

    let mut simplified = ares_wasm::simplify_mesh(vertices, indices, 4000, f32::MAX, None).unwrap();
    let simplified_vertices = simplified.take_vertices();
    let simplified_indices = simplified.take_indices();
    assert_eq!(simplified_indices.len(), 4000 * 3);

    let snapshot = session.take_snapshot();
    let removed = session
        .apply_simplified_mesh(
            vec![object, volume],
            simplified_vertices,
            simplified_indices,
            false,
        )
        .unwrap();
    assert!(!removed);
    let saved = session.save_project(None, None, None).unwrap();
    assert_eq!(saved_triangle_count(&saved), 4000);

    session.load_snapshot(&snapshot);
    let restored = session.save_project(None, None, None).unwrap();
    assert_eq!(
        saved_triangle_count(&restored),
        saved_triangle_count(TIME_COST)
    );
}
