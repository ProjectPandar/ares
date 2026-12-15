use super::resaved;

const HYBRID: &str = "h2c-manual-hybrid/mixed-high-flow.3mf";

fn plate_blocks(bytes: &[u8]) -> Vec<&str> {
    std::str::from_utf8(bytes)
        .unwrap()
        .split("<plate>")
        .skip(1)
        .map(|block| block.split_once("</plate>").unwrap().0)
        .collect()
}

fn compare(fixture: &str, selector: &str, options: &[&str]) {
    resaved::compare(
        fixture,
        selector,
        options,
        "Metadata/model_settings.config",
        |native, ares| {
            let expected = plate_blocks(native);
            assert!(!expected.is_empty());
            assert_eq!(expected, plate_blocks(ares), "plate records for {fixture}");
        },
    );
}

#[test]
fn automatic_plate_records_both_standard_volumes() {
    compare("acceleration-jerk-variants/endpoint-contact.3mf", "1", &[]);
}

#[test]
fn automatic_plate_records_resolved_high_flow_volume() {
    compare("h2c-auto-flush-hybrid/alternate-maxima.3mf", "1", &[]);
}

#[test]
fn manual_plate_can_leave_both_maps_absent() {
    compare(
        "brim-collision-volumes/j1-per-extruder-inner-only-empty.3mf",
        "1",
        &[],
    );
}

#[test]
fn manual_plate_keeps_its_head_map_without_volumes() {
    compare("printer-physical-identity/P0.3mf", "1", &[]);
}

#[test]
fn selected_manual_plate_gains_a_volume_map() {
    compare("h2c-stock-nozzles/02-left.3mf", "1", &[]);
}

#[test]
fn manual_plate_retains_volumes_chosen_before_grouping() {
    compare("non-tower-retraction/h2c-outgoing.3mf", "1", &[]);
}

#[test]
fn selected_manual_plate_replaces_saved_volume() {
    compare(HYBRID, "1", &[]);
}

#[test]
fn slicing_all_plates_keeps_saved_manual_volume() {
    compare(HYBRID, "0", &[]);
}

#[test]
fn automatic_override_preserves_manual_plate_mode() {
    compare(HYBRID, "1", &["--filament-map-mode", "Auto For Flush"]);
}

#[test]
fn manual_override_updates_maps_but_keeps_automatic_plate_mode() {
    compare(
        "h2c-auto-flush-hybrid/right-3-3.3mf",
        "1",
        &[
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "2",
            "--filament-volume-map",
            "1",
        ],
    );
}

#[test]
fn single_head_keeps_plate_options_unchanged() {
    compare("validation/exclude-outline-identity.3mf", "1", &[]);
}
