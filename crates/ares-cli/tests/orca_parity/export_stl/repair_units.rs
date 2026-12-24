//! `repair_soup` (`MeshRepair.cpp:1077-1146`): closed parts are taken first,
//! the rest is repaired unit by unit, and all shells are resolved together.

use super::{
    repair_degenerate::compare_mesh,
    repair_multi::{Mesh, box_mesh, joined},
    repair_route::compare_synthetic_covered,
};

fn cube(corner: [f32; 3], size: f32) -> Mesh {
    box_mesh(corner, corner.map(|x| x + size))
}

/// Without the last `count` triangles.
fn open((vertices, mut triangles): Mesh, count: usize) -> Mesh {
    triangles.truncate(triangles.len() - count);
    (vertices, triangles)
}

fn compare_both(name: &str, mesh: Mesh) {
    compare_synthetic_covered(&format!("{name}.stl"), &mesh.0, &mesh.1);
    compare_mesh(&format!("{name}.3mf"), mesh);
}

/// A cube without a bottom triangle, with four triangles on top.
fn open_with_split_top([x, y, z]: [f32; 3], size: f32) -> Mesh {
    let (mut vertices, mut triangles) = cube([x, y, z], size);
    vertices.push([x + size / 2.0, y + size / 2.0, z + size]);
    triangles.retain(|face| ![[0, 2, 1], [4, 5, 6], [4, 6, 7]].contains(face));
    triangles.extend([[4, 5, 8], [5, 6, 8], [6, 7, 8], [7, 4, 8]]);
    (vertices, triangles)
}

#[test]
fn export_stl_repair_units_follow_taken_shells() {
    // The last part is the largest and still comes last.
    compare_both(
        "OpenClosedOpen",
        joined(vec![
            open(cube([0.0; 3], 10.0), 1),
            cube([30.0, 0.0, 0.0], 10.0),
            open_with_split_top([60.0, 0.0, 0.0], 10.0),
        ]),
    );
}

#[test]
fn export_stl_repair_unit_shells_largest_first() {
    // The gap between the open parts is below the soup tolerance, so they
    // share one unit, whose larger shell comes first.
    compare_both(
        "UnitShells",
        joined(vec![
            open(cube([60.0, 0.0, 0.0], 10.0), 1),
            open_with_split_top([60.0, 0.0, 10.001], 4.0),
        ]),
    );
}

#[test]
fn export_stl_repair_keeps_coincident_closed_shells() {
    compare_both(
        "SameBoxTwice",
        joined(vec![cube([0.0; 3], 10.0), cube([0.0; 3], 10.0)]),
    );
}

#[test]
fn export_stl_repair_keeps_closed_shells_sharing_a_side() {
    compare_both(
        "TouchingSides",
        joined(vec![cube([0.0; 3], 10.0), cube([10.0, 0.0, 0.0], 10.0)]),
    );
}

#[test]
fn export_stl_repair_resolves_taken_and_repaired_shells_together() {
    // The nested part becomes closed and is removed inside the taken shell.
    compare_both(
        "OpenNested",
        joined(vec![cube([0.0; 3], 20.0), open(cube([5.0; 3], 10.0), 2)]),
    );
}

#[test]
fn export_stl_repair_drops_an_internal_wall() {
    let (vertices, mut triangles) = cube([0.0; 3], 10.0);
    triangles.extend([[0, 4, 6], [0, 6, 2]]);
    compare_synthetic_covered("InternalWall.stl", &vertices, &triangles);
}

/// Two wedges use the edge 0-1 four times.
fn wedges() -> Mesh {
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [0.0, 0.0, 10.0],
        [10.0, 0.0, 0.0],
        [10.0, 0.0, 10.0],
        [10.0, 10.0, 0.0],
        [10.0, 10.0, 10.0],
        [-10.0, 0.0, 0.0],
        [-10.0, 0.0, 10.0],
        [-10.0, -10.0, 0.0],
        [-10.0, -10.0, 10.0],
    ];
    let wedge = |[a, b, c, d, e, f]: [usize; 6]| {
        [
            [a, e, c],
            [b, d, f],
            [a, c, d],
            [a, d, b],
            [c, e, f],
            [c, f, d],
            [e, a, b],
            [e, b, f],
        ]
    };
    let mut triangles = wedge([0, 1, 2, 3, 4, 5]).to_vec();
    triangles.extend(wedge([0, 1, 6, 7, 8, 9]));
    (vertices, triangles)
}

#[test]
fn export_stl_repair_cuts_an_edge_with_four_faces() {
    compare_both("Wedges", wedges());
}

/// Without its collinear facet, a loop of this part visits one vertex twice.
/// Neither hole filler closes it, so the part stays open.
fn never_closes() -> Mesh {
    let vertices = vec![
        [0.0, 20.0, 10.0],
        [0.0, 0.0, 20.0],
        [10.0, 0.0, 10.0],
        [10.0, 0.0, 0.0],
        [20.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [20.0, 0.0, 20.0],
        [10.0, 20.0, 0.0],
    ];
    let triangles = vec![
        [0, 1, 2],
        [1, 0, 3],
        [4, 5, 0],
        [3, 1, 5],
        [6, 2, 0],
        [2, 1, 4],
        [6, 1, 7],
        [6, 1, 4],
    ];
    (vertices, triangles)
}

#[test]
fn export_stl_repair_one_open_unit_keeps_the_whole_input() {
    let closes = || open(cube([60.0, 0.0, 0.0], 10.0), 1);
    // The STL importer already changes the open part.
    compare_mesh("ClosesThenOpen.3mf", joined(vec![closes(), never_closes()]));
    compare_mesh("OpenThenCloses.3mf", joined(vec![never_closes(), closes()]));
}

/// Parts of boxes that touch along edges, with facets missing and flipped.
/// Cracks are stitched before the holes are filled, and the stitched edges
/// decide the first corner of the facets.
#[test]
fn export_stl_repair_stitches_edges_in_upstream_order() {
    let vertices = vec![
        [0.0, 0.0, 10.0],
        [10.0, 0.0, 10.0],
        [10.0, 10.0, 10.0],
        [10.0, 10.0, 20.0],
        [10.0, 10.0, 0.0],
        [10.0, 20.0, 10.0],
        [20.0, 10.0, 10.0],
        [10.0, 20.0, 20.0],
        [20.0, 20.0, 10.0],
        [20.0, 20.0, 20.0],
        [20.0, 10.0, 20.0],
    ];
    let triangles = vec![
        [0, 2, 1],
        [4, 2, 6],
        [1, 6, 2],
        [2, 3, 10],
        [2, 10, 6],
        [5, 9, 7],
        [5, 9, 8],
        [2, 8, 6],
        [2, 8, 5],
        [3, 10, 9],
        [3, 7, 9],
    ];
    compare_mesh("StitchOrder.3mf", (vertices, triangles));
}

/// A hole gets one of two equally good diagonals. The border edge with the
/// lowest number starts the loop and so decides between them.
#[test]
fn export_stl_repair_tied_diagonal_depends_on_edge_order() {
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [0.0, 10.0, 0.0],
        [0.0, 10.0, 10.0],
        [0.0, 0.0, 10.0],
        [10.0, 0.0, 0.0],
        [10.0, 10.0, 0.0],
        [10.0, 10.0, 10.0],
        [10.0, 0.0, 10.0],
        [10.0, 20.0, 10.0],
        [20.0, 10.0, 10.0],
        [20.0, 10.0, 0.0],
        [20.0, 20.0, 0.0],
        [30.0, 10.0, 0.0],
        [30.0, 20.0, 0.0],
        [30.0, 20.0, 10.0],
        [30.0, 10.0, 10.0],
    ];
    let triangles = vec![
        [0, 2, 1],
        [0, 2, 3],
        [0, 7, 3],
        [0, 4, 7],
        [1, 6, 5],
        [0, 1, 5],
        [3, 6, 7],
        [5, 6, 8],
        [5, 6, 9],
        [5, 10, 9],
        [12, 13, 14],
        [12, 14, 15],
        [10, 15, 9],
        [10, 13, 12],
        [10, 11, 13],
        [9, 15, 14],
    ];
    compare_mesh("TiedDiagonal.3mf", (vertices, triangles));
}

/// The volume of a flat shell is rounding noise, and the limit is just as small.
/// The order of the sums decides whether the shell stays.
#[test]
fn export_stl_repair_keeps_flat_shell_above_the_volume_limit() {
    let vertices = vec![
        [1.8, 1.2, 0.0],
        [1.8, 0.6, 0.0],
        [1.8, 1.8, 0.0],
        [1.8, 0.0, 0.0],
        [0.6, 0.0, 1.2],
        [1.2, 1.2, 0.0],
        [0.0, 0.0, 0.0],
    ];
    let triangles = vec![
        [0, 1, 2],
        [3, 1, 0],
        [4, 5, 1],
        [0, 3, 5],
        [6, 2, 0],
        [0, 2, 3],
        [2, 1, 3],
    ];
    compare_synthetic_covered("FlatShellNoise.stl", &vertices, &triangles);
}
