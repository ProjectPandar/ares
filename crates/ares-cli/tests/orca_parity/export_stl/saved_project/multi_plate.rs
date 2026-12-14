use super::compare_saved_project_files;

const AUTO_BRIM_BOTH_PLATES: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf"
);
const AUTO_BRIM_FIRST_PLATE: &[u8] = include_bytes!(
    "../../../../../../tests/parity/belt-brim-fallback/auto-brim-on-first-plate.3mf"
);
const SELECTED_PLATE: &[u8] =
    include_bytes!("../../../../../../tests/parity/object-layer-profiles/selected-plate.3mf");
const CUSTOM_GCODE_TWO_PLATES: &[u8] =
    include_bytes!("../../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const THREE_OBJECTS_TWO_PLATES: &[u8] = include_bytes!(
    "../../../../../../tests/parity/planar-cut/distribute-three-objects-two-plates.3mf"
);
const PLATE_LOCAL: &[u8] =
    include_bytes!("../../../../../../tests/parity/shared-mesh-centering/plate-local.3mf");

#[test]
fn cli_export_stl_saved_project_two_plates_matches_native() {
    compare_saved_project_files(
        "saved-two-plates",
        AUTO_BRIM_BOTH_PLATES,
        false,
        &["obj_1_cube-plate-1.stl", "obj_2_cube-plate-2.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_two_plates_matches_native() {
    compare_saved_project_files(
        "saved-two-plates",
        AUTO_BRIM_BOTH_PLATES,
        true,
        &["obj_1_cube-plate-1.stl", "obj_2_cube-plate-2.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_first_plate_objects_matches_native() {
    compare_saved_project_files(
        "saved-first-plate-objects",
        AUTO_BRIM_FIRST_PLATE,
        false,
        &["obj_1_cube-plate-1.stl", "obj_2_cube-plate-2.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_first_plate_objects_matches_native() {
    compare_saved_project_files(
        "saved-first-plate-objects",
        AUTO_BRIM_FIRST_PLATE,
        true,
        &["obj_1_cube-plate-1.stl", "obj_2_cube-plate-2.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_selected_plate_objects_matches_native() {
    compare_saved_project_files(
        "saved-selected-plate-objects",
        SELECTED_PLATE,
        false,
        &["obj_1_boundary.stl", "obj_2_boundary.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_selected_plate_objects_matches_native() {
    compare_saved_project_files(
        "saved-selected-plate-objects",
        SELECTED_PLATE,
        true,
        &["obj_1_boundary.stl", "obj_2_boundary.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_custom_gcode_two_plates_matches_native() {
    compare_saved_project_files(
        "saved-custom-gcode-two-plates",
        CUSTOM_GCODE_TWO_PLATES,
        false,
        &["obj_1_cube10.stl", "obj_2_cube10.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_custom_gcode_two_plates_matches_native() {
    compare_saved_project_files(
        "saved-custom-gcode-two-plates",
        CUSTOM_GCODE_TWO_PLATES,
        true,
        &["obj_1_cube10.stl", "obj_2_cube10.stl"],
    );
}

#[test]
fn cli_export_stl_saved_project_three_objects_two_plates_matches_native() {
    compare_saved_project_files(
        "saved-three-objects-two-plates",
        THREE_OBJECTS_TWO_PLATES,
        false,
        &[
            "obj_1_cut-prism.stl",
            "obj_2_cut-prism.stl",
            "obj_3_cut-prism.stl",
        ],
    );
}

#[test]
fn cli_export_stls_saved_project_three_objects_two_plates_matches_native() {
    compare_saved_project_files(
        "saved-three-objects-two-plates",
        THREE_OBJECTS_TWO_PLATES,
        true,
        &[
            "obj_1_cut-prism.stl",
            "obj_2_cut-prism.stl",
            "obj_3_cut-prism.stl",
        ],
    );
}

#[test]
fn cli_export_stl_saved_project_plate_local_objects_matches_native() {
    compare_saved_project_files(
        "saved-plate-local-objects",
        PLATE_LOCAL,
        false,
        &["obj_1_object-2.stl", "obj_2_object-3.stl"],
    );
}

#[test]
fn cli_export_stls_saved_project_plate_local_objects_matches_native() {
    compare_saved_project_files(
        "saved-plate-local-objects",
        PLATE_LOCAL,
        true,
        &["obj_1_object-2.stl", "obj_2_object-3.stl"],
    );
}
