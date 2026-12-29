use std::{fs, path::PathBuf};

use ares_core::{ImportedStl, IndexedTriangleSet, ProjectVolumeType, load_project};

pub(super) fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn mesh(vertices: &[[f32; 3]], indices: &[[u32; 3]]) -> IndexedTriangleSet {
    IndexedTriangleSet {
        vertices: vertices.to_vec(),
        indices: indices.to_vec(),
    }
}

pub(super) fn cube() -> IndexedTriangleSet {
    mesh(
        &[
            [0.0, 0.0, 0.0],
            [10.0, 0.0, 0.0],
            [10.0, 10.0, 0.0],
            [0.0, 10.0, 0.0],
            [0.0, 0.0, 10.0],
            [10.0, 0.0, 10.0],
            [10.0, 10.0, 10.0],
            [0.0, 10.0, 10.0],
        ],
        &[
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
        ],
    )
}

pub(super) fn open_strip() -> IndexedTriangleSet {
    let vertices: Vec<_> = (0..5)
        .flat_map(|y| (0..5).map(move |x| [x as f32 * 2.0, y as f32 * 2.0, (x * y) as f32 * 0.1]))
        .collect();
    let mut indices = Vec::new();
    for y in 0..4u32 {
        for x in 0..4u32 {
            let a = y * 5 + x;
            indices.push([a, a + 1, a + 5]);
            indices.push([a + 1, a + 6, a + 5]);
        }
    }
    mesh(&vertices, &indices)
}

pub(super) fn non_manifold() -> IndexedTriangleSet {
    // Three pages sharing one edge and a bow-tie fan.
    mesh(
        &[
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [1.0, 2.0, 0.0],
            [1.0, 0.0, 2.0],
            [1.0, 0.0, -2.0],
            [3.0, 1.0, 1.0],
            [4.0, 1.0, -1.0],
        ],
        &[[0, 1, 2], [0, 1, 3], [0, 1, 4], [0, 2, 5], [1, 2, 6]],
    )
}

pub(super) fn repeated_vertex() -> IndexedTriangleSet {
    // `[0, 1, 0]` reaches `t0[3]` in `create_no_volume`; the next triangle provides the
    // in-memory first index the original reads.
    mesh(
        &[
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ],
        &[[0, 1, 0], [0, 1, 2], [0, 2, 3], [0, 3, 1]],
    )
}

pub(super) fn duplicate_vertices() -> IndexedTriangleSet {
    let base = cube();
    let mut vertices = Vec::with_capacity(base.indices.len() * 3);
    let mut indices = Vec::with_capacity(base.indices.len());
    for triangle in &base.indices {
        let start = vertices.len() as u32;
        for &index in triangle {
            vertices.push(base.vertices[index as usize]);
        }
        indices.push([start, start + 1, start + 2]);
    }
    // Also duplicate one vertex of a shared pair so both split and welded paths are exercised.
    vertices.push(base.vertices[0]);
    indices.push([vertices.len() as u32 - 1, 1, 2]);
    mesh(&vertices, &indices)
}

pub(super) fn grid(n: u32) -> IndexedTriangleSet {
    let mut vertices = Vec::new();
    for y in 0..=n {
        for x in 0..=n {
            let fx = x as f32;
            let fy = y as f32;
            vertices.push([fx, fy, (fx * 0.07).sin() * (fy * 0.05).cos()]);
        }
    }
    let mut indices = Vec::new();
    for y in 0..n {
        for x in 0..n {
            let a = y * (n + 1) + x;
            let b = a + 1;
            let c = a + n + 1;
            let d = c + 1;
            indices.push([a, b, c]);
            indices.push([b, d, c]);
        }
    }
    mesh(&vertices, &indices)
}

pub(super) fn stl_mesh(path: &str) -> IndexedTriangleSet {
    let bytes = fs::read(repo().join(path)).unwrap();
    let stl = ImportedStl::read(&bytes, path).unwrap();
    let mesh = stl.volume().mesh();
    IndexedTriangleSet {
        vertices: mesh
            .vertices()
            .iter()
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
        indices: mesh.triangles().to_vec(),
    }
}

pub(super) fn three_mf_mesh(path: &str) -> IndexedTriangleSet {
    let project = load_project(fs::read(repo().join(path)).unwrap()).unwrap();
    let volume = project
        .objects()
        .iter()
        .flat_map(|object| object.volumes())
        .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .unwrap();
    let mesh = volume.mesh();
    IndexedTriangleSet {
        vertices: mesh
            .vertices()
            .iter()
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
        indices: mesh.triangles().to_vec(),
    }
}
