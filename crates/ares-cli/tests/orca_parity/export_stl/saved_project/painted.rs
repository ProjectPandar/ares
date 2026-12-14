use super::compare_saved_project;

const SEAM_PAINT_FRONT: &[u8] =
    include_bytes!("../../../../../../tests/parity/seam-paint-spiral/k1-front.3mf");
const SEAM_PAINT_REAR: &[u8] =
    include_bytes!("../../../../../../tests/parity/seam-paint-random/k1-rear.3mf");
const SUPPORT_PAINT_OVERHANG: &[u8] =
    include_bytes!("../../../../../../tests/parity/support-ironing/overhang-organic.3mf");
const COLOUR_PAINT_PRISM: &[u8] = include_bytes!(
    "../../../../../../tests/parity/painted-fuzzy/stock-fuzzy-painted-prism-mmu-fuzzy.3mf"
);
const FUZZY_PAINT_CUBE: &[u8] =
    include_bytes!("../../../../../../tests/parity/painted-fuzzy/stock-fuzzy-painted-face.3mf");
const SUPPORT_PAINT_GRID: &[u8] =
    include_bytes!("../../../../../../tests/parity/planar-auto-brim-support/auto-grid.3mf");

#[test]
fn cli_export_stl_saved_project_seam_paint_matches_native() {
    compare_saved_project(
        "saved-seam-paint",
        SEAM_PAINT_FRONT,
        false,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_seam_paint_matches_native() {
    compare_saved_project(
        "saved-seam-paint",
        SEAM_PAINT_FRONT,
        true,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_seam_paint_rear_matches_native() {
    compare_saved_project(
        "saved-seam-paint-rear",
        SEAM_PAINT_REAR,
        false,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_seam_paint_rear_matches_native() {
    compare_saved_project(
        "saved-seam-paint-rear",
        SEAM_PAINT_REAR,
        true,
        "obj_1_Probe.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_support_paint_overhang_matches_native() {
    compare_saved_project(
        "saved-support-paint-overhang",
        SUPPORT_PAINT_OVERHANG,
        false,
        "obj_1_overhang.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_support_paint_overhang_matches_native() {
    compare_saved_project(
        "saved-support-paint-overhang",
        SUPPORT_PAINT_OVERHANG,
        true,
        "obj_1_overhang.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_colour_paint_prism_matches_native() {
    compare_saved_project(
        "saved-colour-paint-prism",
        COLOUR_PAINT_PRISM,
        false,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_colour_paint_prism_matches_native() {
    compare_saved_project(
        "saved-colour-paint-prism",
        COLOUR_PAINT_PRISM,
        true,
        "obj_1_two-region-prism.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_fuzzy_paint_cube_matches_native() {
    compare_saved_project(
        "saved-fuzzy-paint-cube",
        FUZZY_PAINT_CUBE,
        false,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_fuzzy_paint_cube_matches_native() {
    compare_saved_project(
        "saved-fuzzy-paint-cube",
        FUZZY_PAINT_CUBE,
        true,
        "obj_1_cube10.stl",
    );
}

#[test]
fn cli_export_stl_saved_project_support_paint_grid_matches_native() {
    compare_saved_project(
        "saved-support-paint-grid",
        SUPPORT_PAINT_GRID,
        false,
        "obj_1_overhang.stl",
    );
}

#[test]
fn cli_export_stls_saved_project_support_paint_grid_matches_native() {
    compare_saved_project(
        "saved-support-paint-grid",
        SUPPORT_PAINT_GRID,
        true,
        "obj_1_overhang.stl",
    );
}
