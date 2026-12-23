use super::resaved;

const SETTINGS: &str = "Metadata/project_settings.config";

fn compare_settings(fixture: &str, selector: &str, options: &[&str]) {
    resaved::compare(fixture, selector, options, SETTINGS, |native, ares| {
        assert_eq!(native, ares, "project settings for {fixture}");
    });
}

#[test]
fn explicit_cli_map_reaches_project_settings() {
    compare_settings(
        "h2c-manual-hybrid/mixed-high-flow.3mf",
        "1",
        &["--filament-map", "1", "--filament-volume-map", "1"],
    );
}

#[test]
fn explicit_cli_nozzle_map_reaches_project_settings() {
    compare_settings(
        "h2c-manual-hybrid/mixed-high-flow.3mf",
        "1",
        &["--filament-nozzle-map", "1"],
    );
}

#[test]
fn explicit_cli_maps_reach_project_settings_on_two_filament_plate() {
    compare_settings(
        "cli-nozzle-volume-type/h2c-mixed-flow.3mf",
        "1",
        &["--filament-map", "1,1", "--filament-volume-map", "1,0"],
    );
}

#[test]
fn explicit_cli_nozzle_map_reaches_project_settings_on_two_filament_plate() {
    compare_settings(
        "cli-nozzle-volume-type/h2c-mixed-flow.3mf",
        "1",
        &["--filament-nozzle-map", "1,0"],
    );
}

#[test]
fn explicit_cli_map_keeps_verbatim_value_in_project_settings() {
    compare_settings(
        "h2c-manual-hybrid/mixed-high-flow.3mf",
        "1",
        &["--filament-map", "-1"],
    );
}

#[test]
fn all_plates_explicit_cli_maps_reach_project_settings() {
    compare_settings(
        "cli-nozzle-volume-type/h2c-mixed-flow.3mf",
        "0",
        &["--filament-map", "2,1", "--filament-nozzle-map", "1,0"],
    );
}

#[test]
fn nozzle_diameter_override_keeps_project_settings_map_shape() {
    compare_settings(
        "flush-volumes-matrix-cli/k1-single-pla.3mf",
        "1",
        &["--nozzle-diameter", "0.4,0.4"],
    );
}
