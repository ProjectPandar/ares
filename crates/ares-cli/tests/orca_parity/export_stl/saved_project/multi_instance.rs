use super::{compare_saved_project, compare_saved_project_files};

const ALONG: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/along.3mf");
const STAGGERED: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/staggered.3mf");
const THREE_PART_COPIES: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-placement/ir3-v2-three-part-copies-along-belt-one-slot.3mf"
);
const TWO_INSTANCES_PAINTED: &[u8] = include_bytes!(
    "../../../../../../tests/parity/painted-fuzzy/stock-fuzzy-painted-two-instances.3mf"
);
const THREE_INSTANCES_TWO_OBJECTS: &[u8] = include_bytes!(
    "../../../../../../tests/parity/print-order-as-obj-list/three-instance-default.3mf"
);
const INSTANCE_ALLOCATION: &[u8] = include_bytes!(
    "../../../../../../tests/parity/model-instance-label-allocation/build-allocation.3mf"
);

#[test]
fn cli_export_stl_saved_project_two_instances_matches_native() {
    compare_saved_project("saved-two-instances", ALONG, false, "obj_1_cube10.stl");
}

#[test]
fn cli_export_stls_saved_project_two_instances_matches_native() {
    compare_saved_project("saved-two-instances", ALONG, true, "obj_1_cube10.stl");
}

#[test]
fn cli_export_stl_saved_project_staggered_instances_matches_native() {
    compare_saved_project(
        "saved-staggered-instances",
        STAGGERED,
        false,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_staggered_instances_matches_native() {
    compare_saved_project(
        "saved-staggered-instances",
        STAGGERED,
        true,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_two_instances_three_parts_matches_native() {
    compare_saved_project(
        "saved-two-instances-three-parts",
        THREE_PART_COPIES,
        false,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_two_instances_three_parts_matches_native() {
    compare_saved_project(
        "saved-two-instances-three-parts",
        THREE_PART_COPIES,
        true,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_two_painted_instances_matches_native() {
    compare_saved_project(
        "saved-two-painted-instances",
        TWO_INSTANCES_PAINTED,
        false,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_two_painted_instances_matches_native() {
    compare_saved_project(
        "saved-two-painted-instances",
        TWO_INSTANCES_PAINTED,
        true,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_multi_instance_two_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-instance-two-objects",
        THREE_INSTANCES_TWO_OBJECTS,
        false,
        &["obj_1_cube10.stl", "obj_2_cube10.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_multi_instance_two_objects_matches_native() {
    compare_saved_project_files(
        "saved-multi-instance-two-objects",
        THREE_INSTANCES_TWO_OBJECTS,
        true,
        &["obj_1_cube10.stl", "obj_2_cube10.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_instance_allocation_matches_native() {
    compare_saved_project_files(
        "saved-instance-allocation",
        INSTANCE_ALLOCATION,
        false,
        &["obj_1_cube10.stl", "obj_2_allocation-second.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_instance_allocation_matches_native() {
    compare_saved_project_files(
        "saved-instance-allocation",
        INSTANCE_ALLOCATION,
        true,
        &["obj_1_cube10.stl", "obj_2_allocation-second.stl"],
    );
}
