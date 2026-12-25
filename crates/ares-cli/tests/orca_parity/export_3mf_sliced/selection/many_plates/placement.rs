//! `--slice N --export-3mf` places the plates with the clearances of the file
//! (`OrcaSlicer.cpp:1911-1916,5329-5341`) and writes the merged settings (`:3202-3205,3905-3990`).
use super::{Presets, SMALLER_BED, TWO, compare, rejected};

const SECOND_BRIM: &str = "../belt-brim-fallback/auto-brim-on-second-plate.3mf";
const TWO_NOZZLES: &str = "../nozzle-reader-clearance/two.3mf";
const BY_OBJECT: &str = "--print-sequence=by object";
const RADIUS: &str = "--extruder-clearance-radius";

#[test]
fn saved_second_plate_with_a_new_clearance_is_arranged_like_native() {
    compare(
        SECOND_BRIM,
        Presets::Embedded,
        &["--slice", "2", BY_OBJECT, RADIUS, "90"],
        &[2],
    );
}

#[test]
fn saved_second_plate_with_a_new_clearance_ignores_arrange_off_like_native() {
    compare(
        SECOND_BRIM,
        Presets::Embedded,
        &["--slice", "2", BY_OBJECT, RADIUS, "90", "--arrange", "0"],
        &[2],
    );
}

#[test]
fn saved_second_plate_without_room_for_a_new_clearance_matches_native_failure() {
    rejected(SMALLER_BED, &["--slice", "2", BY_OBJECT, RADIUS, "90"], &[]);
}

#[test]
fn saved_second_plate_with_loaded_filament_and_new_clearance_is_arranged_like_native() {
    compare(
        TWO_NOZZLES,
        Presets::BambuFilament,
        &["--slice", "2", BY_OBJECT, RADIUS, "70"],
        &[2],
    );
}

#[test]
fn saved_all_plates_with_a_new_clearance_keep_their_positions_like_native() {
    compare(
        TWO_NOZZLES,
        Presets::BambuFilament,
        &["--slice", "0", BY_OBJECT, RADIUS, "70"],
        &[1, 2],
    );
}

#[test]
fn saved_plates_of_a_two_nozzle_project_match_native() {
    compare(TWO_NOZZLES, Presets::Embedded, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_flush_volumes_of_one_filament_match_native() {
    compare(SECOND_BRIM, Presets::Embedded, &["--slice", "0"], &[1, 2]);
}

#[test]
fn saved_all_plates_oriented_match_native() {
    compare(
        TWO,
        Presets::Embedded,
        &["--slice", "0", "--orient", "1"],
        &[1, 2],
    );
}
