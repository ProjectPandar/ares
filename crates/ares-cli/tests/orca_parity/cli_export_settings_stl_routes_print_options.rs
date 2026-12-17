#![cfg(target_os = "linux")]

use super::cli_export_settings_stl_routes::{PresetInputs, compare_stl_route};

#[test]
fn cli_export_settings_stl_print_options_file_without_presets() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--layer-height",
            "0.3",
            "--sparse-infill-density",
            "15%",
            "--wall-loops",
            "3",
        ],
        &["first.stl"],
        PresetInputs::None,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_print_options_stdout_without_presets() {
    compare_stl_route(
        &[
            "--export-settings",
            "-",
            "--layer-height",
            "0.3",
            "--sparse-infill-density",
            "15%",
            "--wall-loops",
            "3",
        ],
        &["first.stl"],
        PresetInputs::None,
        0,
        &["result.json"],
    );
}

#[test]
fn cli_export_settings_stl_print_options_two_inputs_without_presets() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--layer-height",
            "0.3",
        ],
        &["first.stl", "second.stl"],
        PresetInputs::None,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_print_options_machine_column_without_presets() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--layer-height",
            "0.3",
            "--nozzle-diameter",
            "0.6",
        ],
        &["first.stl"],
        PresetInputs::None,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_print_options_default_value_without_presets() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--layer-height",
            "0.2",
        ],
        &["first.stl"],
        PresetInputs::None,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_print_options_before_failing_slice_without_presets() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--layer-height",
            "0.3",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        &["first.stl"],
        PresetInputs::None,
        205,
        &["00000.log", "out/result.json", "out/settings.json"],
    );
}

#[test]
fn cli_export_settings_stl_print_options_after_failing_slice_without_presets() {
    compare_stl_route(
        &[
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--export-settings",
            "out/settings.json",
            "--layer-height",
            "0.3",
        ],
        &["first.stl"],
        PresetInputs::None,
        205,
        &["00000.log", "out/result.json"],
    );
}

#[test]
fn cli_export_settings_stl_print_options_file_settings_only() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--layer-height",
            "0.3",
        ],
        &["first.stl"],
        PresetInputs::Settings,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_print_options_matching_loaded_value_settings_only() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--layer-height",
            "0.2",
        ],
        &["first.stl"],
        PresetInputs::Settings,
        0,
        &["out/settings.json", "result.json"],
    );
}

#[test]
fn cli_export_settings_stl_print_options_file_filaments_only() {
    compare_stl_route(
        &[
            "--export-settings",
            "out/settings.json",
            "--layer-height",
            "0.3",
            "--filament-density",
            "1.25",
        ],
        &["first.stl"],
        PresetInputs::Filaments,
        0,
        &["out/settings.json", "result.json"],
    );
}
