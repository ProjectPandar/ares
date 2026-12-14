use super::compare_saved_project;

const TWO_INDEPENDENT_PARTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/sliced-part-source-offsets/two-independent-parts.3mf"
);
const OWNER_REUSE: &[u8] =
    include_bytes!("../../../../../../tests/parity/sliced-shared-mesh/owner-reuse.3mf");
const SAME_PATH_REPEAT: &[u8] =
    include_bytes!("../../../../../../tests/parity/shared-mesh-centering/same-path-repeat.3mf");
const THREE_INDEPENDENT_PARTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/sliced-part-source-offsets/three-independent-parts.3mf"
);
const RESOLVED_SHARED_MESH: &[u8] = include_bytes!(
    "../../../../../../tests/parity/sliced-part-source-offsets/resolved-shared-mesh.3mf"
);
const FOUR_INDEPENDENT_PARTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/sliced-part-source-offsets/four-independent-parts.3mf"
);

#[test]
fn cli_export_stl_saved_project_two_independent_parts_matches_native() {
    compare_saved_project(
        "saved-two-parts",
        TWO_INDEPENDENT_PARTS,
        false,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_two_independent_parts_matches_native() {
    compare_saved_project(
        "saved-two-parts",
        TWO_INDEPENDENT_PARTS,
        true,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_two_shared_parts_matches_native() {
    compare_saved_project(
        "saved-two-shared-parts",
        OWNER_REUSE,
        false,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_two_shared_parts_matches_native() {
    compare_saved_project(
        "saved-two-shared-parts",
        OWNER_REUSE,
        true,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_same_path_repeat_parts_matches_native() {
    compare_saved_project(
        "saved-same-path-repeat-parts",
        SAME_PATH_REPEAT,
        false,
        "obj_1_object-2.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_same_path_repeat_parts_matches_native() {
    compare_saved_project(
        "saved-same-path-repeat-parts",
        SAME_PATH_REPEAT,
        true,
        "obj_1_object-2.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_three_independent_parts_matches_native() {
    compare_saved_project(
        "saved-three-parts",
        THREE_INDEPENDENT_PARTS,
        false,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_three_independent_parts_matches_native() {
    compare_saved_project(
        "saved-three-parts",
        THREE_INDEPENDENT_PARTS,
        true,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_three_resolved_shared_parts_matches_native() {
    compare_saved_project(
        "saved-three-shared-parts",
        RESOLVED_SHARED_MESH,
        false,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_three_resolved_shared_parts_matches_native() {
    compare_saved_project(
        "saved-three-shared-parts",
        RESOLVED_SHARED_MESH,
        true,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_four_independent_parts_matches_native() {
    compare_saved_project(
        "saved-four-parts",
        FOUR_INDEPENDENT_PARTS,
        false,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_four_independent_parts_matches_native() {
    compare_saved_project(
        "saved-four-parts",
        FOUR_INDEPENDENT_PARTS,
        true,
        "obj_1_Probe.stl",
    );
}
