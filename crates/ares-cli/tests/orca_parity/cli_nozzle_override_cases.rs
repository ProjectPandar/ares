//! STL load-settings and saved-project replacement-printer routes with
//! `--nozzle-diameter` (`OrcaSlicer.cpp:3336-3341,4168`).
#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::{
    artifacts, golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes, runner::OrcaRunner,
};

const K1: &[u8] =
    include_bytes!("../../../../tests/parity/flush-volumes-matrix-cli/k1-single-pla.3mf");
const H2C_MIXED_FLOW: &[u8] =
    include_bytes!("../../../../tests/parity/cli-nozzle-volume-type/h2c-mixed-flow.3mf");

#[test]
fn stl_load_settings_nozzle_override_slice_matches_native() {
    compare(
        "stl-slice",
        None,
        &[
            "--debug",
            "0",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--arrange",
            "0",
            "--load-settings",
            "machine.json;process.json",
            "--load-filaments",
            "filament.json",
            "--nozzle-diameter",
            "0.4,0.4",
            "first.stl",
        ],
    );
}

#[test]
fn stl_load_settings_nozzle_override_export_settings_matches_native() {
    compare(
        "stl-export",
        None,
        &[
            "--debug",
            "0",
            "--arrange",
            "0",
            "--export-settings",
            "out/settings.json",
            "--load-settings",
            "machine.json;process.json",
            "--load-filaments",
            "filament.json",
            "--nozzle-diameter",
            "0.4,0.4",
            "first.stl",
        ],
    );
}

#[test]
fn saved_project_replacement_printer_nozzle_override_matches_native() {
    compare(
        "saved-replacement",
        Some(K1),
        &[
            "--debug",
            "0",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--arrange",
            "0",
            "--load-settings",
            "machine.json;process.json",
            "--load-filaments",
            "filament.json",
            "--nozzle-diameter",
            "0.4,0.4",
            "input.3mf",
        ],
    );
}

#[test]
fn saved_project_nozzle_override_export_settings_matches_native() {
    compare(
        "saved-export",
        Some(K1),
        &[
            "--debug",
            "0",
            "--export-settings",
            "out/settings.json",
            "--nozzle-diameter",
            "0.4,0.4",
            "input.3mf",
        ],
    );
}

#[test]
fn saved_project_nozzle_override_sizes_the_volume_type_flag_like_native() {
    compare(
        "saved-export-flow",
        Some(K1),
        &[
            "--debug",
            "0",
            "--export-settings",
            "out/settings.json",
            "--nozzle-diameter",
            "0.4,0.4",
            "--nozzle-volume-type",
            "High Flow",
            "input.3mf",
        ],
    );
}

#[test]
fn fewer_nozzles_on_the_command_line_keep_the_loaded_flows_in_an_export() {
    compare(
        "fewer-nozzles-export",
        Some(H2C_MIXED_FLOW),
        &[
            "--debug",
            "0",
            "--export-settings",
            "out/settings.json",
            "--nozzle-diameter",
            "0.4",
            "input.3mf",
        ],
    );
}

fn compare(label: &str, project: Option<&[u8]>, args: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-nozzle-override-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    write_fixture(&root, project);
    let native = root.join("native");
    let ares = root.join("ares");
    for (dir, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let cwd = dir.join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        for file in fixture_files(project.is_some()) {
            fs::copy(root.join(file), cwd.join(file)).unwrap();
        }
        let code = super::invoke_cli(bin, &cwd, args);
        fs::write(dir.join("exit"), format!("{code:?}\n")).unwrap();
    }
    let context = format!("{label}; {root:?}");
    assert_eq!(
        fs::read(ares.join("exit")).unwrap(),
        fs::read(native.join("exit")).unwrap(),
        "{context}"
    );
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{channel}: {context}"
        );
    }
    assert_eq!(
        super::cli_inventory(&ares_cwd),
        super::cli_inventory(&native_cwd),
        "{context}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native_report), Some(ares_report)) => assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "result.json: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    compare_optional(
        &native_cwd.join("out/plate_1.gcode"),
        &ares_cwd.join("out/plate_1.gcode"),
        |native, ares| {
            compare_ordered_bytes_generator_only(native, ares)
                .unwrap_or_else(|error| panic!("gcode: {context}: {error}"))
        },
        &context,
    );
    compare_optional(
        &native_cwd.join("out/settings.json"),
        &ares_cwd.join("out/settings.json"),
        |native, ares| assert!(native == ares, "settings.json: {context}"),
        &context,
    );
}

fn compare_optional(native: &Path, ares: &Path, compare: impl FnOnce(&[u8], &[u8]), context: &str) {
    match (fs::read(native).ok(), fs::read(ares).ok()) {
        (Some(native), Some(ares)) => compare(&native, &ares),
        (None, None) => {}
        _ => panic!("output presence mismatch: {context}"),
    }
}

fn fixture_files(saved: bool) -> impl Iterator<Item = &'static str> {
    [
        "first.stl",
        "machine.json",
        "process.json",
        "filament.json",
        "input.3mf",
    ]
    .into_iter()
    .filter(move |file| *file != "input.3mf" || saved)
}

fn write_fixture(root: &Path, project: Option<&[u8]>) {
    super::cli_mtcpp::write_fixture(root, true);
    let machine: Value =
        serde_json::from_slice(&fs::read(root.join("machine.json")).unwrap()).unwrap();
    let mut machine = machine;
    machine["nozzle_diameter"] = json!(["0.4", "0.4"]);
    machine["printer_extruder_id"] = json!(["1", "2"]);
    machine["printer_extruder_variant"] = json!(["Direct Drive Standard", "Direct Drive Standard"]);
    machine["nozzle_volume_type"] = json!(["Standard", "Standard"]);
    machine["printer_model"] = json!("Synthetic single nozzle");
    fs::write(
        root.join("machine.json"),
        serde_json::to_vec(&machine).unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("process.json"),
        serde_json::to_vec(&json!({
            "type": "process", "name": "Synthetic walls", "from": "system",
            "compatible_printers": ["Synthetic single nozzle"], "layer_height": "0.2",
            "initial_layer_print_height": "0.2", "sparse_infill_density": "0%",
            "top_shell_layers": "0", "bottom_shell_layers": "0", "enable_prime_tower": "0"
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("filament.json"),
        serde_json::to_vec(&json!({
            "type": "filament", "name": "Synthetic PLA", "from": "system",
            "filament_id": "SYNTH_PLA", "filament_diameter": ["1.75"],
            "filament_is_support": ["0"], "filament_extruder_variant": ["Direct Drive Standard"]
        }))
        .unwrap(),
    )
    .unwrap();
    if let Some(project) = project {
        fs::write(root.join("input.3mf"), project).unwrap();
    }
}
