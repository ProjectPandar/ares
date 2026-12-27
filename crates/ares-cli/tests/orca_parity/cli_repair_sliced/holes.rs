use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use super::{box_mesh, compare_input, compare_resaved, joined_mesh, materialize, mesh_fixture};
use crate::{
    OrcaRunner, artifacts,
    case_support::cli_no_check::{gcode, inventory, run},
};

#[path = "export_routes.rs"]
mod export_routes;
#[path = "saved_export.rs"]
mod saved_export;

/// Cube at +/-5 with the top face (z = 5) removed: one horizontal
/// planar boundary cycle.
fn open_top_cube() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, mut triangles) = box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]);
    triangles.retain(|face| *face != [4, 5, 6] && *face != [4, 6, 7]);
    (vertices, triangles)
}

/// Cube with the y = -5 side face removed: one vertical planar
/// boundary cycle that layer planes cross.
fn open_side_cube() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, mut triangles) = box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]);
    triangles.retain(|face| *face != [0, 1, 5] && *face != [0, 5, 4]);
    (vertices, triangles)
}

#[test]
fn cli_repair_planar_top_hole_saved_volume_matches_native() {
    compare_resaved("open-top.3mf", open_top_cube());
}

#[test]
fn cli_repair_planar_side_hole_saved_volume_matches_native() {
    compare_resaved("open-side.3mf", open_side_cube());
}

/// Open bucket with 101 planar top edges. Plane fitting accumulates the
/// centroid as a sum before dividing, matching CGAL::centroid; adding
/// each point divided by the count drifts above the fit tolerance.
fn flat_hole_101_bucket() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let sides = 101usize;
    let mut vertices = vec![[0.0, 0.0, -5.0]];
    for z in [-5.0, 5.0] {
        for i in 0..sides {
            let angle = std::f64::consts::TAU * i as f64 / sides as f64;
            vertices.push([(5.0 * angle.cos()) as f32, (5.0 * angle.sin()) as f32, z]);
        }
    }
    let bottom = |i: usize| 1 + i % sides;
    let top = |i: usize| 1 + sides + i % sides;
    let mut triangles = Vec::with_capacity(3 * sides);
    for i in 0..sides {
        triangles.push([0, bottom(i + 1), bottom(i)]);
        triangles.push([bottom(i), bottom(i + 1), top(i + 1)]);
        triangles.push([bottom(i), top(i + 1), top(i)]);
    }
    (vertices, triangles)
}

#[test]
fn cli_repair_flat_101_edge_hole_saved_volume_matches_native() {
    compare_resaved("flat-hole-101.3mf", flat_hole_101_bucket());
}

/// Two stacked boxes (wide box on a narrow box), centred on the
/// origin in z like the corpus mesh, each missing one bent
/// corner: two triangles are replaced by a diagonal tent pair,
/// leaving one non-planar quadrilateral loop per box. The corner
/// column edge joins the two loop vertices that are not
/// consecutive along the loop.
fn stacked_open_mesh(
    half: f32,
    wide: f32,
    y_half: f32,
    lower_top: f32,
    upper_top: f32,
) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (h, w, y) = (half, wide, y_half);
    let base = -upper_top / 2.0;
    let vertices = vec![
        [-h, -y, base],
        [-h, y, base],
        [h, y, base],
        [h, -y, base],
        [-h, -y, base + lower_top],
        [-h, y, base + lower_top],
        [h, -y, base + lower_top],
        [h, y, base + lower_top],
        [-w, -y, base + lower_top],
        [-w, y, base + lower_top],
        [w, y, base + lower_top],
        [w, -y, base + lower_top],
        [-w, -y, base + upper_top],
        [-w, y, base + upper_top],
        [w, -y, base + upper_top],
        [w, y, base + upper_top],
    ];
    let triangles = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 2, 5],
        [4, 6, 2],
        [0, 3, 6],
        [0, 6, 4],
        [1, 5, 7],
        [1, 7, 2],
        [0, 4, 5],
        [0, 5, 1],
        [3, 2, 7],
        [3, 7, 6],
        [8, 9, 10],
        [8, 10, 11],
        [12, 10, 13],
        [12, 14, 10],
        [8, 11, 14],
        [8, 14, 12],
        [9, 13, 15],
        [9, 15, 10],
        [8, 12, 13],
        [8, 13, 9],
        [11, 10, 15],
        [11, 15, 14],
    ]
    .into_iter()
    .collect();
    (vertices, triangles)
}

#[test]
fn cli_repair_bent_quad_stacked_boxes_saved_volume_matches_native() {
    compare_resaved(
        "bent-quad-stacked.3mf",
        stacked_open_mesh(5.0, 15.0, 5.0, 10.0, 15.0),
    );
}

#[test]
fn cli_repair_bent_quad_low_stacked_boxes_saved_volume_matches_native() {
    compare_resaved(
        "bent-quad-low.3mf",
        stacked_open_mesh(5.0, 15.0, 5.0, 5.0, 15.0),
    );
}

#[test]
fn cli_repair_bent_quad_deep_stacked_boxes_saved_volume_matches_native() {
    compare_resaved(
        "bent-quad-deep.3mf",
        stacked_open_mesh(5.0, 15.0, 5.0, 12.0, 15.0),
    );
}

/// Two disjoint open-top cubes in one mesh: each shell carries its
/// own planar loop.
fn two_open_top_cubes() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let shifted = |dx: f32| {
        let (vertices, triangles) = open_top_cube();
        (
            vertices
                .into_iter()
                .map(|[x, y, z]| [x + dx, y, z])
                .collect(),
            triangles,
        )
    };
    joined_mesh(vec![shifted(-6.0), shifted(6.0)])
}

#[test]
fn cli_repair_planar_two_shells_saved_volume_matches_native() {
    compare_resaved("open-two-shells.3mf", two_open_top_cubes());
}

fn duplicate_box(extra: &[[usize; 3]]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, mut triangles) = box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]);
    triangles.extend(extra.iter().copied());
    (vertices, triangles)
}

/// Open pyramid wound inward: apex above a planar square loop,
/// every face written apex-first, so the planar fill closes the
/// shell inward and shell resolution after filling must reverse
/// it (the sparse-runtime corpus predicate; apex-first faces keep
/// the loader's signed volume at zero, matching the corpus file).
fn inward_open_pyramid() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let vertices = vec![
        [0.0, 0.0, 5.0],
        [-5.0, -5.0, -5.0],
        [5.0, -5.0, -5.0],
        [5.0, 5.0, -5.0],
        [-5.0, 5.0, -5.0],
    ];
    let triangles = vec![[0, 2, 1], [0, 3, 2], [0, 4, 3], [0, 1, 4]];
    (vertices, triangles)
}

#[test]
fn cli_repair_majority_opposite_duplicate_saved_volume_matches_native() {
    let fixture = materialize(
        "majority-opposite.3mf",
        &mesh_fixture(duplicate_box(&[[0, 2, 1], [0, 1, 2]])),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_tie_duplicate_in_surviving_region_saved_volume_matches_native() {
    let fixture = materialize(
        "tie-surviving.3mf",
        &mesh_fixture(duplicate_box(&[[0, 1, 2]])),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_tie_duplicate_own_region_saved_volume_matches_native() {
    let sheet = (
        vec![[15.0, -5.0, -5.0], [15.0, 5.0, -5.0], [15.0, 0.0, 5.0]],
        vec![[0, 1, 2], [0, 2, 1]],
    );
    let mesh = joined_mesh(vec![box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]), sheet]);
    let fixture = materialize("tie-own-region.3mf", &mesh_fixture(mesh));
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_flat_shell_beside_voluminous_saved_volume_matches_native() {
    let mesh = joined_mesh(vec![
        box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]),
        box_mesh([8.0, -5.0, -5.0], [18.0, 5.0, -4.9996]),
    ]);
    let fixture = materialize("flat-beside.3mf", &mesh_fixture(mesh));
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_excluded_high_valence_direct_stl_matches_native() {
    let input = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/stl-closed-import-repair/excluded-high-valence.stl");
    compare_direct_stl(&input);
}

#[test]
fn cli_repair_contradiction_rollback_direct_stl_matches_native() {
    let input = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/stl-closed-import-repair/contradiction-rollback.stl");
    compare_direct_stl(&input);
}

fn compare_direct_stl(input: &Path) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-front-direct-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let profiles =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles");
    let machine = profiles.join("Snapmaker/machine/Snapmaker U1 (0.4 nozzle).json");
    let process = profiles.join("Snapmaker/process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json");
    let filament = profiles.join("Snapmaker/filament/Generic PETG @U1 0.4 nozzle.json");
    let mut argv: Vec<OsString> = [
        "--debug".into(),
        "0".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into_os_string(),
        "--repair".into(),
        "--arrange".into(),
        "1".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
    ]
    .to_vec();
    argv.push(input.as_os_str().to_owned());
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    assert!(
        !gcode(&native_cwd).is_empty() && gcode(&ares_cwd) == gcode(&native_cwd),
        "G-code differs: {root:?}"
    );
}

#[test]
fn cli_repair_filled_inward_pyramid_saved_volume_matches_native() {
    let fixture = materialize("inward-pyramid.3mf", &mesh_fixture(inward_open_pyramid()));
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

/// Fan shell under a bent quadrilateral loop: corners C and D
/// lifted unevenly so both diagonals pass validity and the loop
/// is not exact-planar. The CDT2 phase decides the diagonal.
fn bent_quad_fan_shell() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let vertices = vec![
        [-5.0, -5.0, 0.0],
        [5.0, -5.0, 0.0],
        [5.0, 5.0, 2.0],
        [-5.0, 5.0, 0.5],
        [0.0, 0.0, -10.0],
    ];
    let triangles = vec![[4, 0, 1], [4, 1, 2], [4, 2, 3], [4, 3, 0]];
    (vertices, triangles)
}

#[test]
fn cli_repair_bent_quad_cdt2_saved_volume_matches_native() {
    let fixture = materialize("bent-quad-cdt2.3mf", &mesh_fixture(bent_quad_fan_shell()));
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[path = "plate_ids.rs"]
mod plate_ids;
