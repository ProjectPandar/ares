//! `GCode.cpp:1095-1100,1475-1481`: Type-1 change-filament fan-mover markers.

use serde_json::json;

use super::filament_printer_option_fixture::compare_edited;

const SAVED_PAINTED: &[u8] = include_bytes!("../../../../tests/parity/saved-painted/pdiffer.3mf");
const H2C: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.8-same-head.3mf");
const J1: &[u8] = include_bytes!("../../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");

#[test]
fn type1_change_filament_fan_mover_markers_match_native() {
    for (label, project, edits) in [
        (
            "saved-kickstart",
            SAVED_PAINTED,
            vec![("fan_kickstart", json!("1"))],
        ),
        ("h2c-kickstart", H2C, vec![("fan_kickstart", json!("1"))]),
        (
            "saved-speedup",
            SAVED_PAINTED,
            vec![("fan_speedup_time", json!("0.5"))],
        ),
        (
            "j1-type1-kickstart",
            J1,
            vec![
                ("wipe_tower_type", json!("type1")),
                ("fan_kickstart", json!("1")),
            ],
        ),
        (
            "j1-type1-control",
            J1,
            vec![
                ("wipe_tower_type", json!("type1")),
                ("fan_kickstart", json!("0")),
                ("fan_speedup_time", json!("0")),
            ],
        ),
    ] {
        compare_edited(
            &format!("type1-fan-markers-{label}-"),
            project,
            edits.as_slice(),
        );
    }
}
