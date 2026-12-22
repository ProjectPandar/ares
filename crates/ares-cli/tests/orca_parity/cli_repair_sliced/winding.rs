use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use super::super::cli_no_check::{gcode, inventory, run};
use super::{
    box_mesh, compare_input, compare_resaved, joined_mesh, materialize, mesh_fixture,
    resaved_by_native,
};
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

#[path = "winding_multi.rs"]
mod winding_multi;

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
fn cli_repair_multipart_skirt_flush_saved_volume_matches_native() {
    compare_tracked_resaved_gcode(
        "cli-repair-multipart-skirt-",
        "../../tests/parity/validation/skirt_wipe_tower_flush/skirt-flush-support.3mf",
    );
}

#[test]
fn cli_repair_winding_fansplit_shared_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-fansplit-shared-",
        "../../tests/parity/mesh-edge-pairing/shared-original.3mf",
    );
}

#[test]
fn cli_repair_winding_fansplit_arachne_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-fansplit-arachne-",
        "../../tests/parity/mesh-edge-pairing/arachne-shared.3mf",
    );
}

#[test]
fn cli_repair_winding_fansplit_six_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-fansplit-six-",
        "../../tests/parity/mesh-edge-pairing/six-original.3mf",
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

/// Outer closed box with a redundant outward inner box: shell
/// resolution drops the inner shell.
fn nested_outward_boxes() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    joined_mesh(vec![
        box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]),
        box_mesh([-2.5, -2.5, -2.5], [2.5, 2.5, 2.5]),
    ])
}

/// Two disjoint boxes with the second wound inward: shell
/// resolution reverses the second shell.
fn disjoint_inverted_box() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    joined_mesh(vec![
        box_mesh([-6.0, -3.0, -5.0], [-2.0, 3.0, 1.0]),
        inverted_box([2.0, -3.0, -5.0], [6.0, 3.0, 1.0]),
    ])
}

fn inverted_box(lo: [f32; 3], hi: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, triangles) = box_mesh(lo, hi);
    (
        vertices,
        triangles.into_iter().map(|[a, b, c]| [a, c, b]).collect(),
    )
}

/// Three nested boxes with the middle and inner shells wound inward:
/// shell resolution keeps the middle inverted and reverses the inner.
fn nested_mixed_boxes() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    joined_mesh(vec![
        box_mesh([-6.0, -6.0, -5.0], [6.0, 6.0, 5.0]),
        inverted_box([-4.0, -4.0, -5.0], [4.0, 4.0, 5.0]),
        inverted_box([-2.0, -2.0, -5.0], [2.0, 2.0, 5.0]),
    ])
}

#[test]
fn cli_repair_nested_outward_shell_removed_matches_native() {
    compare_resaved("nested-outward.3mf", nested_outward_boxes());
}

#[test]
fn cli_repair_disjoint_inverted_shell_reversed_matches_native() {
    compare_resaved("disjoint-inverted.3mf", disjoint_inverted_box());
}

#[test]
fn cli_repair_nested_mixed_shell_rewritten_matches_native() {
    compare_resaved("nested-mixed.3mf", nested_mixed_boxes());
}

/// G-code witness for the skirt-flush input: Native prints tree-support
/// placeable-area warnings on stdout for it that the sliced route does
/// not reproduce (a separate pre-existing stdout gap), so this helper
/// asserts exit, inventory, report and whole G-code without stdout or
/// stderr equality.
fn compare_tracked_resaved_gcode(prefix: &str, relative: &str) {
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
    let argv: Vec<OsString> = [
        "--debug",
        "0",
        "--repair",
        "--slice",
        "1",
        "--outputdir",
        "out",
    ]
    .into_iter()
    .map(OsString::from)
    .chain(std::iter::once(resaved.clone().into_os_string()))
    .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert!(native_cwd.join("out/plate_1.gcode").exists(), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let actual = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&actual) == result_comparison_bytes(&native_report),
        "complete report differs: {root:?}"
    );
    assert!(
        gcode(&ares_cwd) == gcode(&native_cwd),
        "G-code differs: {root:?}"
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

#[test]
fn cli_repair_winding_decimated_cube_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-winding-decimated-cube-",
        "../../tests/parity/crosshatch-ordering/target-decim.3mf",
    );
}

fn open_cube_with_reversed_front() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, mut triangles) = box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]);
    triangles.retain(|face| *face != [4, 5, 6] && *face != [4, 6, 7]);
    for face in &mut triangles {
        if *face == [0, 5, 4] {
            face.swap(1, 2);
        }
    }
    (vertices, triangles)
}

#[test]
fn cli_repair_open_flipped_face_saved_volume_matches_native() {
    let fixture = materialize(
        "flipped-face-cube.3mf",
        &mesh_fixture(open_cube_with_reversed_front()),
    );
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_open_touching_holes_saved_volume_matches_native() {
    // The top and the missing front triangle meet only at vertex 5.
    let (vertices, mut triangles) = open_cube_with_reversed_front();
    triangles.retain(|face| *face != [0, 1, 5]);
    let fixture = materialize("touching-holes.3mf", &mesh_fixture((vertices, triangles)));
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_open_equal_area_vote_saved_volume_matches_native() {
    let (vertices, mut triangles) = open_cube_with_reversed_front();
    // Four more reversals give five equal-area triangles of each sign.
    for face in &mut triangles[6..] {
        face.swap(1, 2);
    }
    let fixture = materialize("equal-area-vote.3mf", &mesh_fixture((vertices, triangles)));
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_open_odd_original_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-open-odd-original-",
        "../../tests/parity/mesh-edge-pairing/odd-original.3mf",
    );
}

#[test]
fn cli_repair_open_odd_reverse_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-open-odd-reverse-",
        "../../tests/parity/mesh-edge-pairing/odd-reverse.3mf",
    );
}

#[test]
fn cli_repair_open_odd_rotated_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-open-odd-rotated-",
        "../../tests/parity/mesh-edge-pairing/odd-rotated.3mf",
    );
}

#[test]
fn cli_repair_weld_border_slits_saved_volume_matches_native() {
    compare_tracked_resaved(
        "cli-repair-weld-border-slits-",
        "../../tests/parity/crosshatch-ordering/target-zeronormal.3mf",
    );
}

#[test]
fn cli_repair_weld_border_wider_gaps_beside_closed_box_matches_native() {
    let (corners, faces) = box_mesh([-5.0; 3], [5.0; 3]);
    // Each pair of opposite panels has its own vertices. After the
    // first weld 16 of 26 edges are open in the remaining soup. The
    // intact box must leave before that fraction is calculated.
    let mut parts = vec![box_mesh([8.0, -2.0, -5.0], [12.0, 2.0, -1.0])];
    for (panels, (axis, gap)) in
        faces
            .as_chunks::<4>()
            .0
            .iter()
            .zip([(2, 0.0), (1, 0.001), (0, 0.01)])
    {
        let mut vertices = corners.clone();
        for vertex in &mut vertices {
            vertex[axis] -= gap * vertex[axis].signum();
        }
        parts.push((vertices, panels.to_vec()));
    }
    compare_resaved("gapped-panels.3mf", joined_mesh(parts));
}
