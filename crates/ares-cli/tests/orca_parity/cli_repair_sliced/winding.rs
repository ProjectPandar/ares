use std::path::PathBuf;

use super::{box_mesh, compare_input, compare_resaved, resaved_by_native};
use crate::{artifacts, runner::OrcaRunner};

/// Closed cube whose top patch (both faces) and one side face are
/// wound backwards: every edge is still used exactly twice, but the
/// patch boundary edges run in the same direction on both sides.
fn flipped_patch_cube() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, mut triangles) = box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]);
    for face in &mut triangles {
        if *face == [4, 5, 6] || *face == [4, 6, 7] || *face == [0, 1, 5] {
            face.swap(1, 2);
        }
    }
    (vertices, triangles)
}

#[test]
fn cli_repair_winding_flipped_patch_saved_volume_matches_native() {
    compare_resaved("winding-patch.3mf", flipped_patch_cube());
}

#[test]
fn cli_repair_winding_cube_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-cube-",
        "../../tests/parity/m400-priority/g4-dual-control.3mf",
    );
}

#[test]
fn cli_repair_winding_inner_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-inner-",
        "../../tests/parity/validation/brim_support_and_painted_ears/inner-only.3mf",
    );
}

fn compare_tracked_resaved(prefix: &str, relative: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let tracked = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
    let resaved = resaved_by_native(&runner, &root, &tracked);
    compare_input(&resaved, &["--repair", "--slice", "1"], None);
}
