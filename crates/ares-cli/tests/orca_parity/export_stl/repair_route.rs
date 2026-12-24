use std::{fs, path::Path};

use super::{ares, compare, native, write_native_presets};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn cli_repair_no_volume_preserves_original_stl_quietly() {
    compare_no_volume(&["arrange-hull/duplicate-minimal.stl"]);
}

#[test]
fn cli_repair_no_volume_still_repairs_the_next_input() {
    compare_no_volume(&[
        "arrange-hull/duplicate-minimal.stl",
        "stl-closed-import-repair/contradiction-rollback.stl",
    ]);
}

#[test]
fn cli_repair_stl_route_cube10_degenerate_matches_native() {
    compare_covered("tests/parity/cli-info/cube10-degenerate.stl");
}

#[test]
fn cli_repair_stl_route_cube10_open_matches_native() {
    compare_covered("tests/parity/cli-info/cube10-open.stl");
}

#[test]
fn cli_repair_stl_route_overhang_matches_native() {
    compare_covered("tests/parity/overhang.stl");
}

#[test]
fn cli_repair_stl_route_contradiction_rollback_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/contradiction-rollback.stl");
}

#[test]
fn cli_repair_stl_route_bridge_matches_native() {
    compare_covered("tests/parity/support-blocker-sliced/bridge.stl");
}

#[test]
fn cli_repair_stl_route_sparse_runtime_matches_native() {
    compare_covered("tests/profiles/filament-gcode-slots/sparse-runtime.stl");
}

#[test]
fn cli_repair_stl_route_disconnected_inward_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/disconnected-inward.stl");
}

#[test]
fn cli_repair_stl_route_disconnected_opposite_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/disconnected-opposite.stl");
}

#[test]
fn cli_repair_stl_route_disconnected_scaled_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/disconnected-scaled.stl");
}

#[test]
fn cli_repair_stl_route_epsilon_adjacent_below_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/epsilon-adjacent-below.stl");
}

#[test]
fn cli_repair_stl_route_epsilon_below_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/epsilon-below.stl");
}

#[test]
fn cli_repair_stl_route_float_volume_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/float-volume.stl");
}

#[test]
fn cli_repair_stl_route_excluded_high_valence_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/excluded-high-valence.stl");
}

#[test]
fn cli_repair_stl_route_excluded_open_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/excluded-open.stl");
}

#[test]
fn cli_repair_stl_route_excluded_degenerate_matches_native() {
    compare_covered("tests/parity/stl-closed-import-repair/excluded-degenerate.stl");
}

/// The reversed front triangle leaves a square opening after orientation.
/// Its two legal diagonals distinguish the cocircular tie-break.
fn open_flipped_cube_mesh() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let vertices = vec![
        [-5.0, -5.0, -5.0],
        [5.0, -5.0, -5.0],
        [5.0, 5.0, -5.0],
        [-5.0, 5.0, -5.0],
        [-5.0, -5.0, 5.0],
        [5.0, -5.0, 5.0],
        [5.0, 5.0, 5.0],
        [-5.0, 5.0, 5.0],
    ];
    let triangles = vec![
        [0, 2, 1],
        [0, 3, 2],
        [0, 1, 5],
        [0, 4, 5],
        [2, 3, 7],
        [2, 7, 6],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    (vertices, triangles)
}

#[test]
fn cli_repair_stl_route_open_flipped_face_matches_native() {
    let (vertices, triangles) = open_flipped_cube_mesh();
    compare_synthetic_covered("open-flipped-face.stl", &vertices, &triangles);
}

#[test]
fn cli_repair_stl_route_concave_hexagon_matches_native() {
    // The notch splits the cap into two subtrees of the hole tracer.
    let vertices = [
        [-6.0, -5.0, 5.0],
        [6.0, -5.0, 5.0],
        [6.0, 0.0, 5.0],
        [1.0, 0.0, 5.0],
        [1.0, 5.0, 5.0],
        [-6.0, 5.0, 5.0],
        [0.0, -2.0, -5.0],
    ];
    let sides: Vec<_> = (0..6).map(|i| [(i + 1) % 6, i, 6]).collect();
    compare_synthetic_covered("concave-hexagon.stl", &vertices, &sides);
}

/// The `mesh-edge-pairing/crossing-gaps.3mf` mesh as a synthetic STL:
/// Native cannot slice it (exit 155 either way) but its raw repair
/// export completes (13→12 triangles), so the raw route is its
/// parity witness. The corpus `.3mf` itself cannot ride the raw
/// route (auxiliary archive members), hence the synthetic copy.
fn crossing_gaps_mesh() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [10.0, 0.0, 0.0],
        [0.0, 10.0, 0.0],
        [10.0, 10.0, 0.0],
        [0.0, 0.0, 2.0],
        [10.0, 0.0, 2.0],
        [0.0, 10.0, 2.0],
        [10.0, 10.0, 2.0],
        [20.0, 15.0, 0.0],
    ];
    let triangles = vec![
        [3, 6, 7],
        [0, 4, 2],
        [2, 4, 6],
        [1, 3, 5],
        [3, 7, 5],
        [3, 7, 8],
        [0, 2, 1],
        [1, 2, 3],
        [4, 5, 6],
        [5, 7, 6],
        [0, 1, 4],
        [1, 5, 4],
        [2, 6, 3],
    ];
    (vertices, triangles)
}

#[test]
fn cli_repair_stl_route_open_crossing_gaps_matches_native() {
    let (vertices, triangles) = crossing_gaps_mesh();
    compare_synthetic_covered("open-crossing-gaps.stl", &vertices, &triangles);
}

#[test]
fn cli_repair_stl_route_majority_opposite_duplicate_matches_native() {
    let (vertices, mut triangles) = tetra_mesh([0.0, 0.0, 0.0]);
    triangles.push([0, 2, 1]);
    triangles.push([0, 1, 2]);
    compare_synthetic_covered("majority-opposite.stl", &vertices, &triangles);
}

#[test]
fn cli_repair_stl_route_tie_duplicate_in_surviving_region_matches_native() {
    let (vertices, mut triangles) = tetra_mesh([0.0, 0.0, 0.0]);
    triangles.push([0, 1, 2]);
    compare_synthetic_covered("tie-surviving.stl", &vertices, &triangles);
}

#[test]
fn cli_repair_stl_route_tie_duplicate_own_region_matches_native() {
    let (mut vertices, mut triangles) = tetra_mesh([20.0, 0.0, 0.0]);
    vertices.extend([[0.0, 0.0, 0.0], [0.0, 9.0, 0.0], [12.0, 0.0, 0.0]]);
    triangles.push([4, 5, 6]);
    triangles.push([4, 6, 5]);
    compare_synthetic_covered("tie-own-region.stl", &vertices, &triangles);
}

#[test]
fn cli_repair_stl_route_flat_shell_beside_voluminous_matches_native() {
    let (vertices, triangles) = joined_mesh(vec![
        tetra_mesh([0.0, 0.0, 0.0]),
        flat_tetra_mesh([20.0, 0.0, 0.0]),
    ]);
    compare_synthetic_covered("flat-beside.stl", &vertices, &triangles);
}

/// Outward tetrahedron with vertices A, B, C, D at +shift, +x, +y, +z arms.
fn tetra_mesh(shift: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let [x, y, z] = shift;
    let vertices = vec![
        [x, y, z],
        [x + 10.0, y, z],
        [x, y + 10.0, z],
        [x, y, z + 10.0],
    ];
    let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    (vertices, triangles)
}

/// Tetrahedron squashed to 0.001 height: encloses volume far below the
/// flat-shell cutoff for its area at this scale.
fn flat_tetra_mesh(shift: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let [x, y, z] = shift;
    let vertices = vec![
        [x, y, z],
        [x + 10.0, y, z],
        [x, y + 10.0, z],
        [x, y, z + 0.001],
    ];
    let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    (vertices, triangles)
}

type Mesh = (Vec<[f32; 3]>, Vec<[usize; 3]>);

fn joined_mesh(parts: Vec<Mesh>) -> Mesh {
    let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
    for (part_vertices, part_triangles) in parts {
        let offset = vertices.len();
        vertices.extend(part_vertices);
        triangles.extend(
            part_triangles
                .into_iter()
                .map(|[a, b, c]| [a + offset, b + offset, c + offset]),
        );
    }
    (vertices, triangles)
}

pub(super) fn soup_stl(vertices: &[[f32; 3]], triangles: &[[usize; 3]]) -> Vec<u8> {
    let mut model = vec![b'X'; 80];
    model.extend(u32::try_from(triangles.len()).unwrap().to_le_bytes());
    for face in triangles {
        model.extend([0; 12]);
        for point in face.map(|i| vertices[i]) {
            model.extend(point.into_iter().flat_map(f32::to_le_bytes));
        }
        model.extend([0x12, 0x34]);
    }
    model
}

#[test]
fn cli_repair_cracks_flat_fans_beside_solid_match_native() {
    let (vertices, faces) = tetra_mesh([30.0, 0.0, 0.0]);
    let solid = soup_stl(&vertices, &faces);
    let mut model =
        fs::read(repo_root().join("tests/parity/arrange-hull/duplicate-minimal.stl")).unwrap();
    model.extend_from_slice(&solid[84..]);
    let count = u32::try_from((model.len() - 84) / 50).unwrap();
    model[80..84].copy_from_slice(&count.to_le_bytes());
    compare_soup("flat-fans-beside-solid.stl", &model);
}

#[test]
fn cli_repair_cracks_t_junction_matches_native() {
    // The two short edges meet just off the long edge of the first face.
    let vertices = [
        [0.0, 0.0, 0.0],
        [0.0, 8.0, 0.0],
        [8.0, 0.0, 0.0],
        [3.0, 0.0001, 0.0002],
        // Keep the shortest edge below the gap to either endpoint so
        // the STL importer's nearby-edge pass leaves the junction open.
        [0.0, 0.0, 2.0],
    ];
    let faces = [[0, 1, 2], [0, 3, 4], [3, 2, 4], [0, 4, 1], [2, 1, 4]];
    compare_synthetic_covered("t-junction.stl", &vertices, &faces);
}

pub(in crate::case_support) fn compare_synthetic_covered(
    name: &str,
    vertices: &[[f32; 3]],
    triangles: &[[usize; 3]],
) {
    compare_soup(name, &soup_stl(vertices, triangles));
}

fn compare_soup(name: &str, bytes: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_native_presets(root);
    fs::write(root.join(name), bytes).unwrap();
    for plural in [false, true] {
        let _ = fs::remove_dir_all(root.join("native-true"));
        let _ = fs::remove_dir_all(root.join("ares-true"));
        let expected = native(&runner, name, plural, true);
        let actual = ares(&runner, name, plural, true);
        compare(&expected, &actual);
    }
}

/// Raw `--repair` export bytes equal Native's on both routes.
pub(in crate::case_support) fn compare_covered(relative: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_native_presets(root);
    let name = Path::new(relative)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    fs::copy(repo_root().join(relative), root.join(&name)).unwrap();
    for plural in [false, true] {
        let _ = fs::remove_dir_all(root.join("native-true"));
        let _ = fs::remove_dir_all(root.join("ares-true"));
        let expected = native(&runner, &name, plural, true);
        let actual = ares(&runner, &name, plural, true);
        compare(&expected, &actual);
    }
}

fn compare_no_volume(paths: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_native_presets(root);
    let mut inputs = Vec::new();
    for path in paths {
        let name = Path::new(path).file_name().unwrap().to_str().unwrap();
        fs::copy(repo_root().join("tests/parity").join(path), root.join(name)).unwrap();
        inputs.push(name);
    }
    for plural in [false, true] {
        for dir in ["native-false", "native-true", "ares-true"] {
            let _ = fs::remove_dir_all(root.join(dir));
        }
        let control = super::native_inputs(&runner, &inputs, plural, false);
        let expected = super::native_inputs(&runner, &inputs, plural, true);
        assert_eq!(expected.len(), inputs.len());
        assert_eq!(control[0], expected[0], "failed volume must be unchanged");
        if inputs.len() == 2 {
            assert_ne!(control[1].1, expected[1].1, "second input must change");
        }
        let actual = super::export(
            root,
            super::ares_command(root),
            &inputs,
            plural,
            ("ares", true),
        );
        compare(&expected, &actual);
        // Qhull diagnostics already occur at import. Compare exactly what
        // explicit repair adds to the default Native stream.
        let baseline = fs::read(root.join("native-false/stderr.log")).unwrap();
        let repaired = fs::read(root.join("native-true/stderr.log")).unwrap();
        let actual = fs::read(root.join("ares-true/stderr.log")).unwrap();
        let added = repaired.strip_prefix(baseline.as_slice()).unwrap();
        assert_eq!(actual, added);
        assert!(actual.is_empty());
    }
}
