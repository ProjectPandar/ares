//! `GCodeProcessor.cpp:4430-4435,651-652`: role-tag prepare-stage boundary.

use serde_json::{Value, json};

use super::filament_printer_option_fixture::{
    compare_edited, compare_with_options, statistics_match,
};

const MYTOOLCHANGER: &[u8] =
    include_bytes!("../../../../tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf");
const PLA_CAPS: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/pla-caps.3mf");

#[test]
fn type1_prepare_time_matches_native_in_header_and_statistics() {
    for (label, project, edits) in [
        (
            "mytoolchanger-type1",
            MYTOOLCHANGER,
            vec![("wipe_tower_type", json!("type1"))],
        ),
        (
            "bbl-control",
            PLA_CAPS,
            vec![("wipe_tower_type", json!("type1"))],
        ),
        (
            "mytoolchanger-type2-control",
            MYTOOLCHANGER,
            vec![("wipe_tower_type", json!("type2"))],
        ),
    ] {
        compare_edited(
            &format!("type1-prepare-{label}-"),
            project,
            edits.as_slice(),
        );
    }
    let edited = super::filament_printer_option_fixture::edit_config(
        MYTOOLCHANGER,
        &[("wipe_tower_type", json!("type1"))],
    );
    let case = compare_with_options(
        "type1-prepare-statistics-",
        &edited,
        &["--export-statistics"],
    );
    let native: Value = serde_json::from_slice(
        &std::fs::read(case.root.join("native/plate_1.statistics.json")).unwrap(),
    )
    .unwrap();
    let ares: Value = serde_json::from_slice(
        &std::fs::read(case.root.join("ares.cli.out/plate_1.statistics.json")).unwrap(),
    )
    .unwrap();
    statistics_match(native, ares, &case.root);
}
