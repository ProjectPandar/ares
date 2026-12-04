use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::Value;

use super::{
    OrcaRunner, application, native_api_cli::NativeCase,
    profile_entry::plater_archive::rewrite_archive,
};

const DUAL: &[u8] = include_bytes!("../../../../../tests/parity/h2c-stock-nozzles/06-hf-dual.3mf");
const SINGLE: &[u8] =
    include_bytes!("../../../../../tests/parity/h2c-stock-nozzles/06-hf-left.3mf");
const START: &str = "machine_start_gcode";
const CHANGE: &str = "change_filament_gcode";
const CENTER: &str = "; tower wait: valid={wipe_tower_center_pos_valid} x={wipe_tower_center_pos_x} y={wipe_tower_center_pos_y}\n";
const WAIT: &str = "; tower wait: valid={wipe_tower_wait_pos_valid} x={wipe_tower_wait_pos_x} y={wipe_tower_wait_pos_y}\n";
const START_CONTROL: &str =
    "; tower startup: has={has_wipe_tower} initial={initial_extruder} total={total_toolchanges}\n";
const CHANGE_CONTROL: &str =
    "; tower change: has={has_wipe_tower} next={next_extruder} previous={previous_extruder}\n";
const COMMAND: &str = "    M620.14 X";
const WAIT_MARKER: &str = "; tower wait:";
const ACTIVE: &str = "; tower wait: valid=true x=202.296 y=229.017";
const INACTIVE: &str = "; tower wait: valid=false x=0 y=0";
const STOCK_FALLBACK: &str = "    M620.14 X95.5 Y336";

#[derive(Clone, Copy)]
enum Route {
    DualOn,
    DualOff,
    SingleOn,
}

#[test]
fn tower_on_stock_start_moves_to_the_tower_wait_position() {
    check_stock_start(
        Route::DualOn,
        "dual-on-stock-start-",
        "    M620.14 X202.296 Y229.017",
    );
}

#[test]
fn tower_off_stock_start_uses_the_fallback_position() {
    check_stock_start(Route::DualOff, "dual-off-stock-start-", STOCK_FALLBACK);
}

#[test]
fn single_filament_stock_start_uses_the_fallback_with_a_tower_requested() {
    check_stock_start(Route::SingleOn, "single-on-stock-start-", STOCK_FALLBACK);
}

#[test]
fn tower_on_start_reports_a_valid_center_position() {
    check_start(
        Route::DualOn,
        "dual-on-center-",
        CENTER,
        WAIT_MARKER,
        ACTIVE,
    );
}

#[test]
fn tower_off_start_reports_the_invalid_zero_center_position() {
    check_start(
        Route::DualOff,
        "dual-off-center-",
        CENTER,
        WAIT_MARKER,
        INACTIVE,
    );
}

#[test]
fn single_filament_start_reports_the_invalid_zero_center_with_a_tower_requested() {
    check_start(
        Route::SingleOn,
        "single-on-center-",
        CENTER,
        WAIT_MARKER,
        INACTIVE,
    );
}

#[test]
fn tower_on_start_reports_the_wait_position_under_the_wait_names() {
    check_start(Route::DualOn, "dual-on-wait-", WAIT, WAIT_MARKER, ACTIVE);
}

#[test]
fn tower_on_start_reports_tower_presence_and_tool_order() {
    check_start_control(
        Route::DualOn,
        "dual-on-control-",
        "; tower startup: has=true initial=0 total=33",
    );
}

#[test]
fn tower_off_start_reports_tower_absence_and_tool_order() {
    check_start_control(
        Route::DualOff,
        "dual-off-control-",
        "; tower startup: has=false initial=0 total=33",
    );
}

#[test]
fn single_filament_start_reports_no_tower_and_no_tool_changes() {
    check_start_control(
        Route::SingleOn,
        "single-on-control-",
        "; tower startup: has=false initial=0 total=0",
    );
}

#[test]
fn stock_tower_change_moves_to_each_transition_wait_position() {
    let block = stock_block(CHANGE, 30);
    let project = project(Route::DualOn, CHANGE, &format!("{CHANGE_CONTROL}{block}"));
    compare(&project, "tower-stock-change-", COMMAND, |native| {
        assert_eq!(native.len(), 33);
        assert_eq!(
            native[..2],
            [
                "    M620.14 X205.333 Y225.904",
                "    M620.14 X226.583 Y234.904"
            ]
        );
    });
}

#[test]
fn tower_change_reports_the_outgoing_and_incoming_filaments() {
    let project = project(Route::DualOn, CHANGE, CHANGE_CONTROL);
    compare(
        &project,
        "tower-change-control-",
        "; tower change:",
        |native| {
            assert_eq!(native.len(), 33);
            assert_eq!(
                native[..2],
                [
                    "; tower change: has=true next=1 previous=0",
                    "; tower change: has=true next=0 previous=1"
                ]
            );
        },
    );
}

fn check_stock_start(route: Route, prefix: &str, expected: &str) {
    let stock = stock_block(START, 135);
    check_start(route, prefix, &stock, COMMAND, expected);
}

fn check_start_control(route: Route, prefix: &str, expected: &str) {
    check_start(route, prefix, "", "; tower startup:", expected);
}

fn check_start(route: Route, prefix: &str, block: &str, marker: &str, expected: &str) {
    let project = project(route, START, &format!("{START_CONTROL}{block}"));
    compare(&project, prefix, marker, |native| {
        assert_eq!(native, [expected])
    });
}

fn stock_block(field: &str, line: usize) -> String {
    let path = super::repo_root().join(format!(
        "OrcaSlicer/resources/profiles/BBL/machine/Bambu Lab H2C 0.4 nozzle template {field}.json"
    ));
    let profile: Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let block: String = profile[field]
        .as_str()
        .unwrap()
        .split_inclusive('\n')
        .skip(line - 1)
        .take(5)
        .collect();
    assert!(block.starts_with("{if wipe_tower_center_pos_valid}\n"));
    block
}

fn project(route: Route, field: &str, insertion: &str) -> Vec<u8> {
    let (base, enabled) = match route {
        Route::DualOn => (DUAL, "1"),
        Route::DualOff => (DUAL, "0"),
        Route::SingleOn => (SINGLE, "1"),
    };
    rewrite_archive(base, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["enable_prime_tower"] = Value::String(enabled.to_owned());
        settings[field] =
            Value::String(format!("{insertion}{}", settings[field].as_str().unwrap()));
        Some(serde_json::to_string(&settings).unwrap())
    })
}

fn compare(project: &[u8], prefix: &str, marker: &str, check_native: impl FnOnce(&[&str])) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "Wipe-tower wait position comparison has no optional OrcaRunner",
        );
        return;
    };
    let case = NativeCase::slice(&runner, project, prefix);
    let native = observations(case.native.as_bytes(), marker);
    check_native(&native);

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
    assert_eq!(observations(&api, marker), native, "API at {:?}", case.root);
    assert_eq!(observations(&cli, marker), native, "CLI at {:?}", case.root);
}

fn observations<'a>(stream: &'a [u8], marker: &str) -> Vec<&'a str> {
    std::str::from_utf8(stream)
        .unwrap()
        .lines()
        .filter(|line| line.starts_with(marker))
        .collect()
}
