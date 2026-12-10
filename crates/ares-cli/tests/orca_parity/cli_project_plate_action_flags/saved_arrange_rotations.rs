use super::{ALL, FIRST};
#[path = "saved_arrange_rotations/route_helpers.rs"]
mod route_helpers;
use route_helpers::{
    compare, compare_embedded_all, compare_equal_bed_refresh, compare_larger_bed_refresh,
    compare_no_fit, compare_other_refresh, compare_route,
};

const ENDER_3: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");
const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

#[test]
fn no_fit_on_a_saved_plate_reports_native_arrange_failure() {
    compare_no_fit("saved", false);
}

#[test]
fn no_fit_on_a_replacement_plate_reports_native_arrange_failure() {
    compare_no_fit("replacement", true);
}

#[test]
fn rotation_fits_a_long_prism_on_the_narrow_saved_plate() {
    compare("narrow-enabled", true, "1", &["--allow-rotations"]);
}

#[test]
fn rotation_uses_the_last_true_flag_on_the_narrow_saved_plate() {
    compare(
        "narrow-last-on",
        true,
        "1",
        &["--allow-rotations=0", "--allow-rotations"],
    );
}

#[test]
fn rotation_changes_arrangement_on_a_fitting_saved_plate() {
    compare("fits-enabled", false, "1", &["--allow-rotations"]);
}

#[test]
fn rotation_defaults_off_on_a_fitting_saved_plate() {
    compare("fits-default", false, "1", &[]);
}

#[test]
fn rotation_uses_the_last_off_flag_on_a_fitting_saved_plate() {
    compare(
        "fits-last-off",
        false,
        "1",
        &["--allow-rotations", "--allow-rotations=OFF"],
    );
}

#[test]
fn rotation_does_not_arrange_a_fixed_saved_plate() {
    compare("fits-fixed", false, "0", &["--allow-rotations"]);
}

#[test]
fn embedded_all_plate_arrange_forces_saved_plate_rebuild() {
    compare_embedded_all("embedded-arrange-on", &["--arrange", "1"], FIRST);
}

#[test]
fn embedded_all_plate_arrange_off_preserves_saved_plates() {
    compare_embedded_all("embedded-arrange-off", &["--arrange", "0"], ALL);
}

#[test]
fn embedded_all_plate_arrange_omitted_preserves_saved_plates() {
    compare_embedded_all("embedded-arrange-omitted", &[], ALL);
}

#[test]
fn rotation_forwards_through_replacement_presets() {
    compare_route(
        "replacement-selected",
        "1",
        &[
            "--load-settings",
            "machine.json;process.json",
            "--load-filaments",
            "filament.json",
        ],
        ["0x0", "52x0", "52x92", "0x92"],
    );
}

#[test]
fn rotation_forwards_through_selected_refresh() {
    compare_route(
        "refresh-selected",
        "1",
        &[
            "--uptodate",
            "--uptodate-settings",
            "machine.json;process.json",
            "--uptodate-filaments",
            "filament.json",
        ],
        ["0x0", "56x0", "56x96", "0x96"],
    );
}

#[test]
fn rotation_forwards_through_all_plate_refresh() {
    compare_route(
        "refresh-all",
        "0",
        &[
            "--uptodate",
            "--uptodate-settings",
            "machine.json;process.json",
            "--uptodate-filaments",
            "filament.json",
        ],
        ["0x0", "56x0", "56x96", "0x96"],
    );
}

#[test]
fn equal_bed_refresh_forces_all_plate_arrangement() {
    compare_equal_bed_refresh("force", &["--arrange", "1"], FIRST);
}

#[test]
fn equal_bed_refresh_preserves_plates_when_disabled() {
    compare_equal_bed_refresh("disabled", &["--arrange", "0"], ALL);
}

#[test]
fn equal_bed_refresh_preserves_plates_by_default() {
    compare_equal_bed_refresh("omitted", &[], ALL);
}

#[test]
fn larger_bed_refresh_preserves_wipe_tower_vectors() {
    compare_larger_bed_refresh();
}

#[test]
fn other_refresh_height_change_forces_all_plate_arrangement() {
    compare_other_refresh("height", FIRST);
}

#[test]
fn other_refresh_origin_change_forces_all_plate_arrangement() {
    compare_other_refresh("origin", FIRST);
}

#[test]
fn other_refresh_exclusion_change_forces_all_plate_arrangement() {
    compare_other_refresh("exclusion", FIRST);
}
