//! `its_smooth_corner_normals` (`TriangleMesh.cpp:1634-1760`) against the
//! libslic3r source probe.

use std::{fs, process::Command};

use ares_core::its_smooth_corner_normals;
use serde_json::{Value, json};

fn probe(request: &Value) -> Option<Vec<[f32; 3]>> {
    let Some(binary) = std::env::var_os("ARES_ORCA_SMOOTH_NORMALS_BIN") else {
        eprintln!(
            "SKIPPED: smooth-normals source probe unavailable (ARES_ORCA_SMOOTH_NORMALS_BIN)"
        );
        return None;
    };
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("request.json");
    fs::write(&path, serde_json::to_vec(request).unwrap()).unwrap();
    let output = Command::new(binary).arg(&path).output().unwrap();
    assert!(
        output.status.success(),
        "smooth-normals probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    Some(
        value["normals"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| {
                let values = entry.as_array().unwrap();
                std::array::from_fn(|axis| values[axis].as_f64().unwrap() as f32)
            })
            .collect(),
    )
}

fn cuboid() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let vertices = vec![
        [0., 0., 0.],
        [2., 0., 0.],
        [2., 3., 0.],
        [0., 3., 0.],
        [0., 0., 4.],
        [2., 0., 4.],
        [2., 3., 4.],
        [0., 3., 4.],
    ];
    let triangles = vec![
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
    (vertices, triangles)
}

/// A ring of triangles sharing the origin and (1,0,0): the face normals lie in
/// the YZ plane at 0, 2, 4, 6 and 9 degrees. It exercises the 5-degree crease
/// threshold, the 0.25-degree merge groups and the near-threshold groups.
fn fan() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut vertices = vec![[0., 0., 0.], [1., 0., 0.]];
    let mut triangles = Vec::new();
    let mut angles = vec![0.0_f64, 2.0, 4.0, 6.0, 9.0];
    // A second fan on the opposite side of the edge tests the first face's
    // local group ordering.
    angles.extend([-2.0, -4.0]);
    for degrees in angles {
        let angle = degrees.to_radians();
        vertices.push([0., angle.sin() as f32, angle.cos() as f32]);
        triangles.push([0, 1, vertices.len() as u32 - 1]);
    }
    (vertices, triangles)
}

/// Curved high-resolution strip: adjacent face normals are under 5 degrees, so
/// the corners smooth while the 90-degree end cap stays sharp.
fn curved_strip() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let segments = 180;
    let radius = 1.0_f64;
    let mut vertices = Vec::new();
    for index in 0..=segments {
        let angle = std::f64::consts::PI * index as f64 / segments as f64;
        vertices.push([
            (radius * angle.cos()) as f32,
            (radius * angle.sin()) as f32,
            0.,
        ]);
        vertices.push([
            (radius * angle.cos()) as f32,
            (radius * angle.sin()) as f32,
            1.,
        ]);
    }
    let mut triangles = Vec::new();
    for index in 0..segments {
        let a = 2 * index as u32;
        let b = a + 1;
        let c = a + 2;
        let d = a + 3;
        triangles.push([a, c, b]);
        triangles.push([b, c, d]);
    }
    (vertices, triangles)
}

#[test]
fn smooth_corner_normals_match_the_source_probe() {
    for (name, (vertices, triangles)) in [
        ("cuboid", cuboid()),
        ("folded fan", fan()),
        ("curved strip", curved_strip()),
    ] {
        let triangles_json: Vec<Value> = triangles
            .iter()
            .map(|face| json!([face[0], face[1], face[2]]))
            .collect();
        let request = json!({
            "vertices": vertices,
            "triangles": triangles_json,
            "threshold_degrees": 5.0,
        });
        let Some(expected) = probe(&request) else {
            return;
        };
        let actual = its_smooth_corner_normals(&vertices, &triangles, 5.0);
        assert_eq!(actual.len(), expected.len(), "{name}: corner count");
        for (index, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
            let error = actual
                .iter()
                .zip(expected)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(
                error <= 1e-5,
                "{name}: corner {index}: expected {expected:?}, got {actual:?} (error {error})"
            );
        }
    }
}

#[test]
fn smooth_corner_normals_leave_degenerate_faces_and_bad_indices_at_zero() {
    let vertices = vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]];
    let triangles = vec![[0, 1, 2], [0, 1, 1]];
    let request = json!({
        "vertices": vertices,
        "triangles": triangles,
        "threshold_degrees": 5.0,
    });
    if let Some(expected) = probe(&request) {
        let actual = its_smooth_corner_normals(&vertices, &triangles, 5.0);
        for (index, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
            let error = actual
                .iter()
                .zip(expected)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0_f32, f32::max);
            assert!(
                error <= 1e-5,
                "degenerate corner {index}: {actual:?} vs {expected:?}"
            );
        }
    }

    let invalid = vec![[0, 1, 3]];
    let request = json!({
        "vertices": vertices,
        "triangles": invalid,
        "threshold_degrees": 5.0,
    });
    if let Some(expected) = probe(&request) {
        let actual = its_smooth_corner_normals(&vertices, &invalid, 5.0);
        assert_eq!(actual, expected);
        assert!(actual.iter().all(|normal| *normal == [0.0, 0.0, 0.0]));
    }
}
