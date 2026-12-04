use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};

use super::{
    OrcaRunner, application, native_api_cli::NativeCase,
    profile_entry::plater_archive::rewrite_archive,
};

const H2C_LEFT: &[u8] =
    include_bytes!("../../../../../tests/parity/h2c-stock-nozzles/06-hf-left.3mf");
const H2C_RIGHT: &[u8] =
    include_bytes!("../../../../../tests/parity/h2c-stock-nozzles/06-hf-right.3mf");
const H2C_DUAL: &[u8] =
    include_bytes!("../../../../../tests/parity/h2c-stock-nozzles/06-hf-dual.3mf");
const ENDER3: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");

const START: &str = "machine_start_gcode";
const END: &str = "machine_end_gcode";
const CHANGE: &str = "change_filament_gcode";
const VOLUME_SIZE: &str = "{size(nozzle_volume_types)}";
const LEFT_VOLUME: &str = "{size(nozzle_volume_types)} |{nozzle_volume_types[0]}|";
const MIXED_VOLUMES: &str =
    "{size(nozzle_volume_types)} |{nozzle_volume_types[0]}|{nozzle_volume_types[1]}|";
const DIAMETER_SIZE: &str = "{size(nozzle_diameter_at_nozzle_id)}";
const H2C_DIAMETERS: &str = "{size(nozzle_diameter_at_nozzle_id)} |{nozzle_diameter_at_nozzle_id[0]}|{nozzle_diameter_at_nozzle_id[1]}|";
const MARKER: &str = "; nozzle template result: ";

#[test]
fn h2c_standard_head_machine_start_reports_one_volume_type() {
    check(
        H2C_LEFT,
        "h2c-left-volume-start-",
        START,
        LEFT_VOLUME,
        "1 |Standard|",
    );
}

#[test]
fn h2c_standard_head_machine_end_reports_one_volume_type() {
    check(
        H2C_LEFT,
        "h2c-left-volume-end-",
        END,
        LEFT_VOLUME,
        "1 |Standard|",
    );
}

#[test]
fn h2c_high_flow_head_machine_start_reports_both_group_volume_types() {
    check(
        H2C_RIGHT,
        "h2c-right-volume-start-",
        START,
        MIXED_VOLUMES,
        "2 |Standard|High Flow|",
    );
}

#[test]
fn h2c_high_flow_head_machine_end_reports_both_group_volume_types() {
    check(
        H2C_RIGHT,
        "h2c-right-volume-end-",
        END,
        MIXED_VOLUMES,
        "2 |Standard|High Flow|",
    );
}

#[test]
fn ender3_machine_start_reports_one_volume_type() {
    check(ENDER3, "ender3-volume-start-", START, VOLUME_SIZE, "1");
}

#[test]
fn ender3_machine_end_reports_one_volume_type() {
    check(ENDER3, "ender3-volume-end-", END, VOLUME_SIZE, "1");
}

#[test]
fn h2c_toolchange_reports_the_standard_and_high_flow_groups() {
    check(
        H2C_DUAL,
        "h2c-mixed-volume-change-",
        CHANGE,
        MIXED_VOLUMES,
        "2 |Standard|High Flow|",
    );
}

#[test]
fn h2c_high_flow_head_machine_start_reports_the_nozzle_diameters() {
    check(
        H2C_RIGHT,
        "h2c-diameter-start-",
        START,
        H2C_DIAMETERS,
        "7 |0.6|0.6|",
    );
}

#[test]
fn h2c_high_flow_head_machine_end_reports_the_nozzle_diameters() {
    check(
        H2C_RIGHT,
        "h2c-diameter-end-",
        END,
        H2C_DIAMETERS,
        "7 |0.6|0.6|",
    );
}

#[test]
fn ender3_machine_start_reports_one_nozzle_diameter() {
    check(ENDER3, "ender3-diameter-start-", START, DIAMETER_SIZE, "1");
}

#[test]
fn ender3_machine_end_reports_one_nozzle_diameter() {
    check(ENDER3, "ender3-diameter-end-", END, DIAMETER_SIZE, "1");
}

fn check(input: &[u8], prefix: &str, template: &str, expression: &str, expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Nozzle template comparison has no optional OrcaRunner");
        return;
    };
    let project = rewrite_archive(input, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        let source = settings[template].as_str().unwrap();
        settings[template] = json!(format!("{source}\n{MARKER}{expression}\n"));
        Some(serde_json::to_string(&settings).unwrap())
    });
    let case = NativeCase::slice(&runner, &project, prefix);
    let native = observations(case.native.as_bytes());
    assert!(!native.is_empty(), "Native at {:?}", case.root);
    if template != CHANGE {
        assert_eq!(native.len(), 1, "Native at {:?}", case.root);
    }
    assert!(
        native.iter().all(|value| *value == expected),
        "Native at {:?}: {native:?}",
        case.root
    );

    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &project,
            GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
            Some(1),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    if let Ok(bytes) = &api {
        fs::write(case.root.join("ares.api.gcode"), bytes).unwrap();
    }
    let cli_path = case.root.join("ares.cli.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(case.root.join("input.3mf"))
        .output()
        .unwrap();
    fs::write(case.root.join("ares.cli.stdout"), &cli.stdout).unwrap();
    fs::write(case.root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    let api = api.unwrap_or_else(|error| panic!("API at {:?}: {error}", case.root));
    assert!(
        cli.status.success(),
        "CLI at {:?}: {}",
        case.root,
        String::from_utf8_lossy(&cli.stderr)
    );
    let cli = fs::read(cli_path).unwrap();
    assert_eq!(observations(&api), native, "API at {:?}", case.root);
    assert_eq!(observations(&cli), native, "CLI at {:?}", case.root);
}

fn observations(stream: &[u8]) -> Vec<&str> {
    std::str::from_utf8(stream)
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix(MARKER))
        .collect()
}
