use super::resaved;

const SETTINGS: &str = "Metadata/project_settings.config";

fn compare_settings(fixture: &str, selector: &str, options: &[&str]) {
    resaved::compare(fixture, selector, options, SETTINGS, |native, ares| {
        assert_eq!(native, ares, "project settings for {fixture}");
    });
}

fn volume_map(bytes: &[u8]) -> serde_json::Value {
    let settings: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    settings["filament_volume_map"].clone()
}

#[test]
fn selected_manual_high_flow_keeps_loaded_project_volume_map() {
    compare_settings("h2c-manual-hybrid/mixed-high-flow.3mf", "1", &[]);
}

#[test]
fn selected_manual_right_high_flow_keeps_loaded_project_volume_map() {
    compare_settings("h2c-stock-nozzles/06-hf-right.3mf", "1", &[]);
}

#[test]
fn selected_manual_two_filament_keeps_loaded_project_volume_map() {
    compare_settings("non-tower-retraction/h2c-outgoing.3mf", "1", &[]);
}

#[test]
fn selected_manual_wiped_plate_keeps_loaded_project_volume_map() {
    compare_settings("cli-nozzle-volume-type/h2c-mixed-flow.3mf", "1", &[]);
}

#[test]
fn selected_manual_standard_keeps_loaded_project_volume_map() {
    compare_settings("h2c-manual-hybrid/mixed-standard.3mf", "1", &[]);
}

#[test]
fn all_plates_manual_keeps_loaded_project_volume_map() {
    compare_settings("h2c-manual-hybrid/mixed-high-flow.3mf", "0", &[]);
}

#[test]
fn explicit_cli_volume_map_reaches_project_settings() {
    resaved::compare(
        "h2c-manual-hybrid/mixed-high-flow.3mf",
        "1",
        &["--filament-map", "1", "--filament-volume-map", "1"],
        SETTINGS,
        |native, ares| {
            assert_eq!(
                volume_map(native),
                volume_map(ares),
                "explicit project volume map"
            );
        },
    );
}
