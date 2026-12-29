//! `its_quadric_edge_collapse` (`QuadricEdgeCollapse.cpp`, v2.5.5 `3c88cf76`)
//! against the original libslic3r function built by `tools/chain-probe/simplify-mesh.nix`.
//! Byte-for-byte vertex, triangle, max-error, progress and cancel state must match.

use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::Command,
    time::Instant,
};

use ares_core::{ImportedStl, IndexedTriangleSet, load_project};
use serde_json::Value;

const PROBE: &str = "ARES_SIMPLIFY_MESH_BIN";
const BIG_STL: &str = "ARES_SIMPLIFY_MESH_BIG_STL";

fn probe() -> Option<PathBuf> {
    crate::native_environment::binary(PROBE)
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn raw_bytes(mesh: &IndexedTriangleSet) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + mesh.vertices.len() * 12 + mesh.indices.len() * 12);
    out.extend_from_slice(&(mesh.vertices.len() as u32).to_le_bytes());
    for vertex in &mesh.vertices {
        for value in vertex {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out.extend_from_slice(&(mesh.indices.len() as u32).to_le_bytes());
    for triangle in &mesh.indices {
        for value in triangle {
            out.extend_from_slice(&value.to_le_bytes());
        }
    }
    out
}

fn from_raw(bytes: &[u8]) -> IndexedTriangleSet {
    let mut cursor = Cursor::new(bytes);
    let read_u32 = |cursor: &mut Cursor<&[u8]>| {
        let mut buf = [0; 4];
        std::io::Read::read_exact(cursor, &mut buf).unwrap();
        u32::from_le_bytes(buf)
    };
    let count = read_u32(&mut cursor) as usize;
    let mut vertices = Vec::with_capacity(count);
    for _ in 0..count {
        let mut vertex = [0.0f32; 3];
        for value in &mut vertex {
            let mut buf = [0; 4];
            std::io::Read::read_exact(&mut cursor, &mut buf).unwrap();
            *value = f32::from_le_bytes(buf);
        }
        vertices.push(vertex);
    }
    let count = read_u32(&mut cursor) as usize;
    let mut indices = Vec::with_capacity(count);
    for _ in 0..count {
        let mut triangle = [0u32; 3];
        for value in &mut triangle {
            let mut buf = [0; 4];
            std::io::Read::read_exact(&mut cursor, &mut buf).unwrap();
            *value = u32::from_le_bytes(buf);
        }
        indices.push(triangle);
    }
    IndexedTriangleSet { vertices, indices }
}

struct Outcome {
    bytes: Vec<u8>,
    max_error_bits: Option<u32>,
    canceled: bool,
    callbacks: u64,
    progress: Vec<i32>,
    wall: f64,
}

fn run_probe(
    probe: &Path,
    input: &IndexedTriangleSet,
    count: u32,
    max_error: Option<f32>,
    cancel_after: u64,
) -> Outcome {
    let root = tempfile::Builder::new()
        .prefix("quadric-edge-collapse-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let in_path = root.join("in.raw");
    let out_path = root.join("out.raw");
    fs::write(&in_path, raw_bytes(input)).unwrap();
    let error = max_error.map_or_else(|| "-".to_owned(), |value| format!("{value:?}"));
    let output = Command::new(probe)
        .args([
            in_path.to_str().unwrap(),
            out_path.to_str().unwrap(),
            &count.to_string(),
            &error,
            &cancel_after.to_string(),
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "probe failed at {root:?}: {output:?}"
    );
    let meta: Value = serde_json::from_slice(&output.stdout).unwrap();
    let bytes = fs::read(&out_path).unwrap();
    assert_eq!(raw_bytes(&from_raw(&bytes)), bytes, "{root:?}");
    Outcome {
        bytes,
        max_error_bits: meta["max_error_bits"].as_u64().map(|bits| bits as u32),
        canceled: meta["canceled"].as_bool().unwrap(),
        callbacks: meta["callbacks"].as_u64().unwrap(),
        progress: meta["progress"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap() as i32)
            .collect(),
        wall: meta["wall"].as_f64().unwrap(),
    }
}

fn run_ares(
    input: &IndexedTriangleSet,
    count: u32,
    max_error: Option<f32>,
    cancel_after: u64,
) -> Outcome {
    let mut mesh = input.clone();
    let mut error = max_error;
    let mut callbacks = 0u64;
    let mut progress = Vec::new();
    let start = Instant::now();
    let result = ares_core::its_quadric_edge_collapse(
        &mut mesh,
        count,
        error.as_mut(),
        || {
            callbacks += 1;
            if cancel_after != 0 && callbacks >= cancel_after {
                Err(())
            } else {
                Ok(())
            }
        },
        |value| progress.push(value),
    );
    let wall = start.elapsed().as_secs_f64();
    Outcome {
        bytes: raw_bytes(&mesh),
        max_error_bits: error.map(f32::to_bits),
        canceled: result.is_err(),
        callbacks,
        progress,
        wall,
    }
}

fn compare(
    probe: &Path,
    label: &str,
    input: &IndexedTriangleSet,
    count: u32,
    max_error: Option<f32>,
    cancel_after: u64,
) {
    let reference = run_probe(probe, input, count, max_error, cancel_after);
    let actual = run_ares(input, count, max_error, cancel_after);
    assert_eq!(actual.canceled, reference.canceled, "{label}: canceled");
    assert_eq!(actual.callbacks, reference.callbacks, "{label}: callbacks");
    assert_eq!(actual.progress, reference.progress, "{label}: progress");
    assert_eq!(
        actual.max_error_bits, reference.max_error_bits,
        "{label}: max_error"
    );
    assert_eq!(actual.bytes, reference.bytes, "{label}: mesh bytes");
    eprintln!(
        "{label}: reference {:.6}s actual {:.6}s",
        reference.wall, actual.wall
    );
}

fn mesh(vertices: &[[f32; 3]], indices: &[[u32; 3]]) -> IndexedTriangleSet {
    IndexedTriangleSet {
        vertices: vertices.to_vec(),
        indices: indices.to_vec(),
    }
}

fn cube() -> IndexedTriangleSet {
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

fn open_strip() -> IndexedTriangleSet {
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

fn non_manifold() -> IndexedTriangleSet {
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

fn duplicate_vertices() -> IndexedTriangleSet {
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

fn grid(n: u32) -> IndexedTriangleSet {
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

fn stl_mesh(path: &str) -> IndexedTriangleSet {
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

fn three_mf_mesh(path: &str) -> IndexedTriangleSet {
    let project = load_project(fs::read(repo().join(path)).unwrap()).unwrap();
    let volume = project
        .objects()
        .iter()
        .flat_map(|object| object.volumes())
        .find(|volume| volume.volume_type() == ares_core::ProjectVolumeType::ModelPart)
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

#[test]
fn synthetic_open_nonmanifold_duplicate_and_error_limits_match_reference() {
    let Some(probe) = probe() else {
        return;
    };
    for (name, input) in [
        ("cube", cube()),
        ("open", open_strip()),
        ("non-manifold", non_manifold()),
        ("duplicate", duplicate_vertices()),
    ] {
        let total = input.indices.len() as u32;
        for percent in [1u32, 10, 50, 99] {
            let count = (total * percent / 100).max(1);
            compare(
                &probe,
                &format!("{name}-count-{percent}"),
                &input,
                count,
                None,
                0,
            );
        }
        for error in [1e-3f32, 1e-2, 0.1, 0.5, 1.0] {
            compare(
                &probe,
                &format!("{name}-error-{error}"),
                &input,
                0,
                Some(error),
                0,
            );
        }
        compare(
            &probe,
            &format!("{name}-none-max-error"),
            &input,
            total / 2,
            None,
            0,
        );
    }
}

#[test]
fn parity_stl_and_3mf_meshes_match_reference() {
    let Some(probe) = probe() else {
        return;
    };
    for (name, input) in [
        ("cube10.stl", stl_mesh("tests/parity/cube10.stl")),
        ("overhang.stl", stl_mesh("tests/parity/overhang.stl")),
        (
            "irregular-tetrahedron.stl",
            stl_mesh("tests/parity/irregular-tetrahedron.stl"),
        ),
        (
            "class-default.3mf",
            three_mf_mesh("tests/parity/print-order-as-obj-list/class-default.3mf"),
        ),
        (
            "two-overhangs.3mf",
            three_mf_mesh("tests/parity/prepare-object-support/two-overhangs.3mf"),
        ),
    ] {
        let total = input.indices.len() as u32;
        compare(
            &probe,
            &format!("{name}-half"),
            &input,
            (total / 2).max(1),
            None,
            0,
        );
        compare(&probe, &format!("{name}-error"), &input, 0, Some(0.1), 0);
        compare(&probe, &format!("{name}-all"), &input, total, Some(1.0), 0);
    }
}

#[test]
fn cancellation_in_the_middle_matches_reference() {
    let Some(probe) = probe() else {
        return;
    };
    let input = grid(40);
    for cancel_after in [1u64, 2, 3, 8, 9, 10, 16, 20] {
        compare(
            &probe,
            &format!("cancel-{cancel_after}"),
            &input,
            1000,
            Some(0.5),
            cancel_after,
        );
    }
}

#[test]
fn big_ball_matches_reference_and_measures_time() {
    let Some(probe) = probe() else {
        return;
    };
    let Some(path) = std::env::var_os(BIG_STL).map(PathBuf::from).or_else(|| {
        let path = repo().join("tests/parity/bigfile/ball.stl");
        path.is_file().then_some(path)
    }) else {
        eprintln!("SKIPPED: {BIG_STL} and tests/parity/bigfile/ball.stl are absent");
        return;
    };
    let bytes = fs::read(&path).unwrap();
    let name = path.to_string_lossy().into_owned();
    let stl = ImportedStl::read(&bytes, &name).unwrap();
    let mesh = stl.volume().mesh();
    let input = IndexedTriangleSet {
        vertices: mesh
            .vertices()
            .iter()
            .map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect(),
        indices: mesh.triangles().to_vec(),
    };
    let total = input.indices.len() as u32;
    assert!(total > 1_000_000, "big ball has {total} triangles");
    compare(&probe, "ball-50%", &input, total / 2, None, 0);
    compare(&probe, "ball-10%", &input, total / 10, None, 0);
    compare(&probe, "ball-error-0.1", &input, 0, Some(0.1), 0);
    compare(&probe, "ball-cancel", &input, 1000, Some(0.5), 30);
}
