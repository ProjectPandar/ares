//! `GCode.cpp:3726-3745`: physical-extruder remap zero-fills unmatched slots.

use serde_json::json;

use super::filament_printer_option_fixture::compare_edited;

const CONTROL: &[u8] =
    include_bytes!("../../../../tests/parity/modifier-feature-filament/control.3mf");
const SMALL_SEQ: &[u8] =
    include_bytes!("../../../../tests/parity/sequential-fan-mover/small-seq-default-off.3mf");

#[test]
fn physical_extruder_map_holes_zero_fill_first_filaments_and_controls() {
    for (label, project, map) in [
        ("control-11", CONTROL, json!(["1", "1"])),
        ("control-00", CONTROL, json!(["0", "0"])),
        ("control-10", CONTROL, json!(["1", "0"])),
        ("small-11", SMALL_SEQ, json!(["1", "1"])),
        ("small-00", SMALL_SEQ, json!(["0", "0"])),
    ] {
        compare_edited(
            &format!("physical-map-{label}-"),
            project,
            &[("physical_extruder_map", map)],
        );
    }
}
