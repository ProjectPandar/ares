use std::path::PathBuf;

use super::{box_mesh, compare_input, compare_resaved, joined_mesh, resaved_by_native};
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

/// Closed box like `flipped_patch_cube`, at another position and size.
fn flipped_patch_box(lo: [f32; 3], hi: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, mut triangles) = box_mesh(lo, hi);
    for face in &mut triangles {
        if *face == [4, 5, 6] || *face == [4, 6, 7] || *face == [0, 1, 5] {
            face.swap(1, 2);
        }
    }
    (vertices, triangles)
}

#[test]
fn cli_repair_winding_multipart_ears_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-multipart-ears-",
        "../../tests/parity/validation/brim_support_and_painted_ears/ears.3mf",
    );
}

#[test]
fn cli_repair_winding_multipart_ears_efc_outline_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-multipart-efc-",
        "../../tests/parity/brim-ears-consumes-efc-outline/ears-efc0-outline0.3mf",
    );
}

#[test]
fn cli_repair_winding_multipart_brim_flow_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-multipart-brim-",
        "../../tests/parity/brim-flow-ratio-state/control.3mf",
    );
}

#[test]
fn cli_repair_winding_multipart_combined_contact_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-multipart-contact-",
        "../../tests/parity/combined-contact-components/near-combined.3mf",
    );
}

#[test]
fn cli_repair_winding_multipart_label_overhang_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-multipart-label-",
        "../../tests/parity/object-label-ids-without-exclusion/overhang.3mf",
    );
}

#[test]
fn cli_repair_winding_multipart_multisland_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-multipart-island-",
        "../../tests/parity/per-object-skirt-brim-types/auto-multisland.3mf",
    );
}

#[test]
fn cli_repair_winding_multipart_two_box_flipped_patch_matches_native() {
    compare_resaved(
        "winding-multipart-two-box.3mf",
        joined_mesh(vec![
            box_mesh([-6.0, -2.0, -5.0], [-2.0, 2.0, 5.0]),
            flipped_patch_box([1.0, -4.0, -5.0], [5.0, 4.0, 5.0]),
        ]),
    );
}

#[test]
fn cli_repair_winding_multipart_three_box_flipped_patches_match_native() {
    compare_resaved(
        "winding-multipart-three-box.3mf",
        joined_mesh(vec![
            flipped_patch_box([-6.0, -2.0, -5.0], [-3.0, 2.0, 5.0]),
            box_mesh([-1.0, -3.0, -5.0], [1.0, 3.0, 5.0]),
            flipped_patch_box([3.0, -1.5, -5.0], [6.0, 1.5, 5.0]),
        ]),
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
