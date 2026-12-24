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

/// Several vertices share a point, and an earlier pair moved one of them. The
/// next pair starts from the vertex whose border edge has the lowest number.
#[test]
fn export_stl_repair_snap_moves_from_the_first_border_vertex_matches_native() {
    let vertices = vec![
        [-4.0, 0.0, 4.0],
        [-3.99922, -0.0004723953, 3.9991984],
        [0.0, 0.0, 8.0],
        [4.0, -4.0, 0.0],
        [8.0, 0.0, 0.0],
        [4.0, 0.0, 4.0],
        [4.0, 4.0, 0.0],
        [3.9981227, 4.0, -0.0014419033],
        [0.0, 8.0, 0.0],
        [0.0, 4.0, -4.0],
        [4.0, 0.0, -4.0],
        [0.0, 0.0, -8.0],
        [0.0, -8.0, 0.0],
        [0.0, -4.0, -4.0],
        [-3.999519, -0.0005510642, 3.9988697],
        [-8.0, 0.0, 0.0],
    ];
    let triangles = vec![
        [0, 1, 2],
        [3, 4, 5],
        [6, 7, 8],
        [9, 10, 11],
        [6, 10, 9],
        [4, 3, 10],
        [3, 12, 13],
        [10, 13, 11],
        [3, 13, 10],
        [14, 0, 15],
        [7, 9, 8],
    ];
    compare_synthetic_covered("SnapFirstVertex.stl", &vertices, &triangles);
}

/// The search for the nearest edge and the split of that edge must round the
/// projected point the same way.
#[test]
fn export_stl_repair_snap_splits_an_edge_where_the_search_found_it_matches_native() {
    let vertices = vec![
        [1.0, 1.0, 2.0],
        [2.0, 2.0, 0.0],
        [1.0, 2.0, 0.0],
        [0.0, 2.0, 0.0],
        [2.0, 1.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, 1.0, 2.0],
    ];
    let triangles = vec![
        [0, 1, 2],
        [3, 0, 2],
        [3, 4, 0],
        [5, 3, 0],
        [1, 5, 2],
        [2, 5, 4],
        [2, 4, 3],
        [0, 6, 5],
        [6, 0, 3],
        [6, 3, 5],
    ];
    compare_synthetic_covered("SnapSplitPoint.stl", &vertices, &triangles);
}
