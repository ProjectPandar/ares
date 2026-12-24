//! DT3 hole filling: address-dependent spike loops are refused by name;
//! a non-degenerate large hole matches Native's triangles and order.

use ares_core::{SliceError, export_stl};

use super::repair_route::{compare_synthetic_covered, soup_stl};

/// `gen/gen4.py` bucket loop with the alternating radius/z spike top.
fn spikes3d(n: usize) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let mut vertices = Vec::new();
    for j in 0..n {
        let a = std::f64::consts::TAU * j as f64 / n as f64;
        vertices.push([(10.0 * a.cos()) as f32, (10.0 * a.sin()) as f32, 0.0]);
    }
    for j in 0..n {
        let a = std::f64::consts::TAU * j as f64 / n as f64;
        let r = if j % 2 == 1 { 10.0 } else { 0.5 };
        let z = 15.0 + (j % 3) as f64;
        vertices.push([(r * a.cos()) as f32, (r * a.sin()) as f32, z as f32]);
    }
    let center = vertices.len();
    vertices.push([0.0, 0.0, 0.0]);
    let mut faces = Vec::new();
    for j in 0..n {
        let k = (j + 1) % n;
        faces.extend([[center, k, j], [j, k, n + k], [j, n + k, n + j]]);
    }
    (vertices, faces)
}

fn assert_named_error(model: &str, n: usize) {
    let (vertices, faces) = spikes3d(n);
    let error = export_stl(&soup_stl(&vertices, &faces), model, true).unwrap_err();
    assert!(matches!(error, SliceError::StlRepairOrderDependentHole));
    assert_eq!(
        error.to_string(),
        "STL repair requires a hole triangulation independent of memory layout"
    );
}

#[test]
fn export_stl_repair_dt3_spikes3d_102_fails_named_error() {
    assert_named_error("Spikes3d102.stl", 102);
}

#[test]
fn export_stl_repair_dt3_spikes3d_150_fails_named_error() {
    assert_named_error("Spikes3d150.stl", 150);
}

/// Non-planar open fan loops with no equal weights: the DT3 patch must
/// have the same triangles in the same order as Native.
fn stable_hole(n: usize) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let mut vertices = vec![[0.0, 0.0, 8.0]];
    for i in 0..n {
        let a = std::f64::consts::TAU * i as f64 / n as f64;
        let r = 10.0 * (1.0 + 0.35 * (((i * 37) % 101) as f64 / 50.5 - 1.0));
        let z = 2.0 * (((i * 53) % 97) as f64 / 48.5 - 1.0);
        vertices.push([(r * a.cos()) as f32, (r * a.sin()) as f32, z as f32]);
    }
    let mut faces = Vec::new();
    for i in 0..n {
        let a = 1 + i;
        let b = 1 + (i + 1) % n;
        faces.push([0, b, a]);
    }
    (vertices, faces)
}

#[test]
fn export_stl_repair_dt3_stable_hole_150_matches_native() {
    let (vertices, faces) = stable_hole(150);
    compare_synthetic_covered("Dt3Stable150.stl", &vertices, &faces);
}

#[test]
fn export_stl_repair_dt3_stable_hole_250_matches_native() {
    let (vertices, faces) = stable_hole(250);
    compare_synthetic_covered("Dt3Stable250.stl", &vertices, &faces);
}

/// Almost flat 150-edge hole with rounded-trigonometry offsets: the DT2
/// filter bound must keep the CGAL circle sign on the cancelling rows.
fn almost_flat_rounded_hole(n: usize) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let mut vertices = vec![[0.0, 0.0, 12.0]];
    for i in 0..n {
        let a = std::f64::consts::TAU * i as f64 / n as f64;
        let r = 10.0;
        let z = if i % 2 == 0 {
            0.0
        } else {
            (r * (std::f64::consts::FRAC_PI_2).cos()) as f32
        };
        vertices.push([(r * a.cos()) as f32, (r * a.sin()) as f32, z]);
    }
    let mut faces = Vec::new();
    for i in 0..n {
        faces.push([0, 1 + (i + 1) % n, 1 + i]);
    }
    (vertices, faces)
}

#[test]
fn export_stl_repair_dt3_almost_flat_rounded_150_matches_native() {
    let (vertices, faces) = almost_flat_rounded_hole(150);
    compare_synthetic_covered("Dt3AlmostFlatRounded150.stl", &vertices, &faces);
}

/// A non-planar open ring with a 20,000-vertex boundary: the 3D Delaunay
/// triangulation has more live cells than the ascending Compact_container
/// blocks hold, so DT3 refuses by name instead of using crossing blocks.
fn wavy_ring(n: usize) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let mut state = 88_172_645_463_325_252u64;
    let mut rnd = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        ((state >> 11) as f64 / (1u64 << 53) as f64) * 2.0 - 1.0
    };
    let mut vertices = vec![[0.0, 0.0, 20.0]];
    for i in 0..n {
        let t = std::f64::consts::TAU * i as f64 / n as f64;
        let r = 10.0 * (1.0 + 0.3 * (7.0 * t).cos()) + 0.01 * rnd();
        let z = 3.0 * (7.0 * t).sin() + 0.01 * rnd();
        vertices.push([(r * t.cos()) as f32, (r * t.sin()) as f32, z as f32]);
    }
    let mut faces = Vec::new();
    for i in 0..n {
        faces.push([0, 1 + (i + 1) % n, 1 + i]);
    }
    (vertices, faces)
}

#[test]
fn export_stl_repair_dt3_ring_20000_fails_named_error() {
    let (vertices, faces) = wavy_ring(20_000);
    let error = export_stl(&soup_stl(&vertices, &faces), "WavyRing20000.stl", true).unwrap_err();
    assert!(matches!(error, SliceError::StlRepairOrderDependentHole));
    assert_eq!(
        error.to_string(),
        "STL repair requires a hole triangulation independent of memory layout"
    );
}

/// A triangle that is collinear only after rounding is a valid part of the patch.
#[test]
fn export_stl_repair_nearly_collinear_hole_triangle_matches_native() {
    let vertices = vec![
        [0.6, 0.8, 0.0],
        [0.2, 0.0, 0.0],
        [0.5, 0.7, 0.0],
        [0.4, 0.6, 0.0],
        [0.4, 0.2, 1.0],
        [1.0, 0.4, 0.0],
    ];
    let triangles = vec![[0, 1, 2], [3, 4, 5], [2, 1, 5], [2, 5, 4], [0, 3, 5]];
    compare_synthetic_covered("NearlyCollinearHole.stl", &vertices, &triangles);
}

/// The mean squared distance to the plane equals the limit but for its last bit.
#[test]
fn export_stl_repair_loop_at_the_planarity_limit_matches_native() {
    let vertices = vec![
        [0.2, 0.0, 0.0],
        [0.1, 0.1, 0.0],
        [0.0, 0.2, 0.0],
        [0.0, 0.0, 0.2],
        [0.1, 0.0, 0.0],
        [0.0, 0.1, 0.0],
    ];
    let triangles = vec![
        [0, 1, 2],
        [0, 2, 3],
        [4, 2, 5],
        [4, 3, 2],
        [4, 5, 0],
        [4, 0, 1],
    ];
    compare_synthetic_covered("PlanarityLimit.stl", &vertices, &triangles);
}

/// Cocircular points in a tilted plane. Orientation and circle are exact there,
/// but the order that breaks the tie uses rounded values.
#[test]
fn export_stl_repair_cocircular_tilted_hole_matches_native() {
    let vertices = vec![
        [12.0, 12.0, -12.0],
        [12.0, 12.0, 0.0],
        [8.0, 8.0, -4.0],
        [8.0, 8.0, 8.0],
        [4.0, 12.0, 8.0],
        [4.0, 4.0, 4.0],
        [0.0, 8.0, 4.0],
        [-4.0, 12.0, 4.0],
        [-4.0, 4.0, 0.0],
        [4.0, 4.0, -8.0],
        [16.0, 16.0, -8.0],
        [20.0, 20.0, -4.0],
        [-4.0, 12.0, -8.0],
        [0.0, 8.0, -8.0],
        [-8.0, 8.0, 0.0],
        [12.0, 12.0, 12.0],
        [16.0, 16.0, 4.0],
    ];
    let triangles = vec![
        [0, 1, 2],
        [3, 4, 5],
        [6, 7, 8],
        [4, 6, 5],
        [0, 2, 9],
        [10, 11, 1],
        [12, 13, 8],
        [0, 10, 1],
        [5, 6, 8],
        [8, 13, 9],
        [14, 12, 8],
        [1, 15, 3],
        [11, 16, 1],
        [7, 14, 8],
        [15, 4, 3],
        [1, 16, 15],
    ];
    compare_synthetic_covered("TiltedCocircularHole.stl", &vertices, &triangles);
}
