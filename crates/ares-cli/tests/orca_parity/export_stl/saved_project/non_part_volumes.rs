use super::{compare_saved_project, compare_saved_project_files};

const MODIFIER_VOLUME: &[u8] =
    include_bytes!("../../../../../../tests/parity/seam-physical-plane/control.3mf");
const NEGATIVE_VOLUME: &[u8] =
    include_bytes!("../../../../../../tests/parity/saved-nonordinary-volumes/negative.3mf");
const SUPPORT_BLOCKER_VOLUME: &[u8] =
    include_bytes!("../../../../../../tests/parity/saved-nonordinary-volumes/blocker.3mf");
const SUPPORT_ENFORCER_VOLUME: &[u8] =
    include_bytes!("../../../../../../tests/parity/saved-nonordinary-volumes/enforcer.3mf");
const MODIFIER_AND_NEGATIVE_VOLUMES: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-wall-modifier-then-cutter.3mf"
);
const PRECISE_SEAM_VOLUME: &[u8] =
    include_bytes!("../../../../../../tests/parity/saved-precise-seam-volumes/center.3mf");
const MIXED_NONPART_OBJECTS: &[u8] =
    include_bytes!("../../../../../../tests/parity/saved-nonordinary-volumes/mixed.3mf");

#[test]
fn cli_export_stl_saved_project_modifier_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-modifier-volume",
        MODIFIER_VOLUME,
        false,
        "obj_1_ring.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_modifier_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-modifier-volume",
        MODIFIER_VOLUME,
        true,
        "obj_1_ring.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_negative_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-negative-volume",
        NEGATIVE_VOLUME,
        false,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_negative_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-negative-volume",
        NEGATIVE_VOLUME,
        true,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_support_blocker_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-support-blocker-volume",
        SUPPORT_BLOCKER_VOLUME,
        false,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_support_blocker_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-support-blocker-volume",
        SUPPORT_BLOCKER_VOLUME,
        true,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_support_enforcer_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-support-enforcer-volume",
        SUPPORT_ENFORCER_VOLUME,
        false,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_support_enforcer_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-support-enforcer-volume",
        SUPPORT_ENFORCER_VOLUME,
        true,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_modifier_and_negative_volumes_dropped_matches_native() {
    compare_saved_project(
        "saved-modifier-negative-volumes",
        MODIFIER_AND_NEGATIVE_VOLUMES,
        false,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_modifier_and_negative_volumes_dropped_matches_native() {
    compare_saved_project(
        "saved-modifier-negative-volumes",
        MODIFIER_AND_NEGATIVE_VOLUMES,
        true,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_precise_seam_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-precise-seam-volume",
        PRECISE_SEAM_VOLUME,
        false,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_precise_seam_volume_dropped_matches_native() {
    compare_saved_project(
        "saved-precise-seam-volume",
        PRECISE_SEAM_VOLUME,
        true,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_mixed_nonpart_objects_matches_native() {
    compare_saved_project_files(
        "saved-mixed-nonpart-objects",
        MIXED_NONPART_OBJECTS,
        false,
        &["obj_1_cube10.stl", "obj_2_cube10.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_mixed_nonpart_objects_matches_native() {
    compare_saved_project_files(
        "saved-mixed-nonpart-objects",
        MIXED_NONPART_OBJECTS,
        true,
        &["obj_1_cube10.stl", "obj_2_cube10.stl"],
    );
}
