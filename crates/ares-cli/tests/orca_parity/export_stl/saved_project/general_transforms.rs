use super::{compare_saved_project, compare_saved_project_files};

const ROTATED_SCALED: &[u8] = include_bytes!(
    "../../../../../../tests/parity/plate-loaded-label-first-entry/k1-rotated-scaled.3mf"
);
const SCALED: &[u8] =
    include_bytes!("../../../../../../tests/parity/saved-affine-instances/scaled.3mf");
const STACKED_COMPONENTS: &[u8] =
    include_bytes!("../../../../../../tests/parity/seam-paint-volumes/k1-stack-plain.3mf");
const MIRROR_GROUP: &[u8] =
    include_bytes!("../../../../../../tests/parity/print-object-centering/mirror-group.3mf");
const TARGET_MIRROR: &[u8] =
    include_bytes!("../../../../../../tests/parity/crosshatch-ordering/target-mirror.3mf");
const FRONT_EDGE_ARC: &[u8] = include_bytes!(
    "../../../../../../tests/parity/spiral-lift-printable-area/front-edge-eager-arc-0.3mf"
);

#[test]
fn cli_export_stl_saved_project_rotated_scaled_matches_native() {
    compare_saved_project(
        "saved-rotated-scaled",
        ROTATED_SCALED,
        false,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_rotated_scaled_matches_native() {
    compare_saved_project(
        "saved-rotated-scaled",
        ROTATED_SCALED,
        true,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_scaled_instance_matches_native() {
    compare_saved_project("saved-scaled-instance", SCALED, false, "obj_1_cube10.stl");
}

#[test]
fn cli_export_stls_saved_project_scaled_instance_matches_native() {
    compare_saved_project("saved-scaled-instance", SCALED, true, "obj_1_cube10.stl");
}

#[test]
fn cli_export_stl_saved_project_component_transforms_matches_native() {
    compare_saved_project(
        "saved-component-transforms",
        STACKED_COMPONENTS,
        false,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_component_transforms_matches_native() {
    compare_saved_project(
        "saved-component-transforms",
        STACKED_COMPONENTS,
        true,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_mirror_group_matches_native() {
    compare_saved_project(
        "saved-mirror-group",
        MIRROR_GROUP,
        false,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_mirror_group_matches_native() {
    compare_saved_project("saved-mirror-group", MIRROR_GROUP, true, "obj_1_cube10.stl");
}

#[test]
fn cli_export_stl_saved_project_target_mirror_matches_native() {
    compare_saved_project_files(
        "saved-target-mirror",
        TARGET_MIRROR,
        false,
        &["obj_1_cube10.stl", "obj_2_cube10.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_target_mirror_matches_native() {
    compare_saved_project_files(
        "saved-target-mirror",
        TARGET_MIRROR,
        true,
        &["obj_1_cube10.stl", "obj_2_cube10.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_all_transform_sources_matches_native() {
    compare_saved_project(
        "saved-all-transform-sources",
        FRONT_EDGE_ARC,
        false,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_all_transform_sources_matches_native() {
    compare_saved_project(
        "saved-all-transform-sources",
        FRONT_EDGE_ARC,
        true,
        "obj_1_cube10.stl",
    );
}
