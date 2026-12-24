//! Border snapping: a ring whose point spacing equals the snap tolerance
//! must produce Native's snapped positions and fill.

use super::repair_route::compare_synthetic_covered;

fn ring(n: usize) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let h = 50.0;
    let r = 1e-4 * h * n as f64 / std::f64::consts::TAU;
    let mut vertices = Vec::with_capacity(n + 1);
    for i in 0..n {
        let a = std::f64::consts::TAU * i as f64 / n as f64;
        vertices.push([(r * a.cos()) as f32, (r * a.sin()) as f32, 0.0]);
    }
    vertices.push([0.0, 0.0, h as f32]);
    let faces = (0..n).map(|i| [n, i, (i + 1) % n]).collect();
    (vertices, faces)
}

#[test]
fn export_stl_repair_snap_ring_100_matches_native() {
    let (vertices, faces) = ring(100);
    compare_synthetic_covered("SnapRing100.stl", &vertices, &faces);
}

/// A T-junction next to a seam: the seam gap equals the snap tolerance (5)
/// and the rounded projected point is a last-bit above tolerance, while the
/// exact point-segment distance is equal. The interior tiny edge keeps the
/// STL importer's nearby-edge pass from closing the junction first.
fn exact_t_junction() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let vertices = vec![
        [13118.0, 38.0, 8185.0],
        [15000.0, 16000.0, 12000.0],
        [13062.0, -4.0, 8185.0],
        [13079.0, 15.0, 8185.0],
        [-15000.0, -16000.0, -12000.0],
        [13115.376, 37.9924, 8183.363],
    ];
    let faces = vec![
        [0, 1, 2],
        [0, 3, 4],
        [3, 2, 4],
        [0, 4, 5],
        [4, 1, 5],
        [1, 0, 5],
        [2, 1, 4],
    ];
    (vertices, faces)
}

#[test]
fn export_stl_repair_snap_t_junction_exact_distance_matches_native() {
    let (vertices, faces) = exact_t_junction();
    compare_synthetic_covered("SnapTJunctionExact.stl", &vertices, &faces);
}

/// A regular 12-point ring whose 12 adjacent pairs all have the same
/// distance: the pair order comes from the k-d tree.
fn tie_ring() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let n = 12;
    let h = 50.0;
    let r = 1e-4 * h * n as f64 / std::f64::consts::TAU;
    let mut vertices = Vec::with_capacity(n + 1);
    for i in 0..n {
        let a = std::f64::consts::TAU * i as f64 / n as f64;
        vertices.push([(r * a.cos()) as f32, (r * a.sin()) as f32, 0.0]);
    }
    vertices.push([0.0, 0.0, h as f32]);
    let faces = (0..n).map(|i| [n, i, (i + 1) % n]).collect();
    (vertices, faces)
}

#[test]
fn export_stl_repair_snap_tie_ring_12_matches_native() {
    let (vertices, faces) = tie_ring();
    compare_synthetic_covered("SnapTieRing12.stl", &vertices, &faces);
}
