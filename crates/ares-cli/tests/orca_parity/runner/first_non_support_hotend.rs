use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::Value;

use super::{
    OrcaRunner, application, native_api_cli::NativeCase,
    profile_entry::plater_archive::rewrite_archive,
};

const H2C: &[u8] = include_bytes!("../../../../../tests/parity/h2c-stock-nozzles/04-06-left.3mf");
const ENDER3: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");
const START: &str = "machine_start_gcode";
const MARKER: &str = "; startup template: ";

#[test]
fn stock_h2c_start_block_selects_the_first_non_support_hotend() {
    let path = super::repo_root().join(
        "OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab H2C 0.4 nozzle template machine_start_gcode.json",
    );
    let profile: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let block = profile[START]
        .as_str()
        .unwrap()
        .lines()
        .skip(126)
        .take(6)
        .collect::<Vec<_>>()
        .join("\n");
    let project = with_start_template(H2C, |start| format!("{block}\n{start}"));
    check_start(
        &project,
        "h2c-stock-start-hotend-",
        "M640.8 T A",
        "M640.8 T A0 H-1",
    );
}

#[test]
fn saved_h2c_start_reports_static_hotends_and_unused_slot() {
    check_saved_start(
        H2C,
        "h2c-start-hotends-",
        "{size(first_non_support_hotend)} {first_non_support_hotend[0]} {first_non_support_hotend[1]}",
        "2 -1 -1",
    );
}

#[test]
fn saved_ender3_start_reports_the_physical_extruder_as_hotend() {
    check_saved_start(
        ENDER3,
        "ender3-start-hotends-",
        "{size(first_non_support_hotend)} {first_non_support_hotend[0]}",
        "1 0",
    );
}

#[test]
fn h2c_start_reports_neighbouring_filament_and_scalar_hotend_values() {
    check_saved_start(
        H2C,
        "h2c-start-neighbours-",
        concat!(
            "f0={first_non_support_filaments[0]} t0={first_non_support_tools[0]} ",
            "f1={first_non_support_filaments[1]} t1={first_non_support_tools[1]} ",
            "initial={initial_no_support_extruder} hotend={initial_no_support_hotend}",
        ),
        "f0=0 t0=0 f1=-1 t1=-1 initial=0 hotend=-1",
    );
}

#[test]
fn ender3_start_reports_neighbouring_filament_and_scalar_hotend_values() {
    check_saved_start(
        ENDER3,
        "ender3-start-neighbours-",
        concat!(
            "f0={first_non_support_filaments[0]} t0={first_non_support_tools[0]} ",
            "initial={initial_no_support_extruder} hotend={initial_no_support_hotend}",
        ),
        "f0=0 t0=0 initial=0 hotend=0",
    );
}

fn check_saved_start(input: &[u8], prefix: &str, expression: &str, expected: &str) {
    let project = with_start_template(input, |start| format!("{MARKER}{expression}\n{start}"));
    check_start(&project, prefix, MARKER, &format!("{MARKER}{expected}"));
}

fn with_start_template(input: &[u8], template: impl Fn(&str) -> String) -> Vec<u8> {
    rewrite_archive(input, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings[START] = Value::String(template(settings[START].as_str().unwrap()));
        Some(serde_json::to_string(&settings).unwrap())
    })
}

fn check_start(project: &[u8], prefix: &str, line_prefix: &str, expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Startup hotend comparison has no optional OrcaRunner");
        return;
    };
    let case = NativeCase::slice(&runner, project, prefix);
    let native = observations(case.native.as_bytes(), line_prefix);
    assert_eq!(native, [expected], "Native at {:?}", case.root);

    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            project,
            GenerationMetadata::deterministic(2026, 1, 1, 0, 0, 0),
            Some(1),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    match &api {
        Ok(bytes) => fs::write(case.root.join("ares.api.gcode"), bytes),
        Err(error) => fs::write(case.root.join("ares.api.error"), error.to_string()),
    }
    .unwrap();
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
    assert_eq!(
        observations(&api, line_prefix),
        native,
        "API at {:?}",
        case.root
    );
    assert_eq!(
        observations(&cli, line_prefix),
        native,
        "CLI at {:?}",
        case.root
    );
}

fn observations<'a>(stream: &'a [u8], prefix: &str) -> Vec<&'a str> {
    std::str::from_utf8(stream)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with(prefix))
        .collect()
}
