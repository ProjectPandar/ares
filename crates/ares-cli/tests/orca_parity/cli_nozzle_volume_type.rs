use crate::{
    artifacts,
    case_support::cli_compatible_expression_group::stage_installed_cli,
    golden,
    runner::{
        OrcaRunner,
        stages::{self, Stage},
    },
};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const MIXED_FLOW: &[u8] =
    include_bytes!("../../../../tests/parity/cli-nozzle-volume-type/h2c-mixed-flow.3mf");
const MANUAL_HIGH_FLOW: &[u8] =
    include_bytes!("../../../../tests/parity/h2c-manual-hybrid/mixed-high-flow.3mf");

#[test]
fn selected_manual_defaults_to_standard() {
    compare_selected(MANUAL_HIGH_FLOW, &[], "Manual", (2, 1, 0));
}

#[test]
fn selected_manual_truncates_the_volume_list() {
    compare_selected(
        MANUAL_HIGH_FLOW,
        &["--filament-volume-map", "1,0"],
        "Manual",
        (2, 4, 1),
    );
}

#[test]
fn selected_manual_fixed_head_overrides_the_volume() {
    compare_selected(
        MANUAL_HIGH_FLOW,
        &["--filament-map", "1", "--filament-volume-map", "1"],
        "Manual",
        (1, 0, 0),
    );
}

#[test]
fn selected_manual_preserves_explicit_high_flow_on_a_mixed_head() {
    compare_selected(
        MANUAL_HIGH_FLOW,
        &["--filament-volume-map", "1"],
        "Manual",
        (2, 4, 1),
    );
}

#[test]
fn selected_manual_preserves_explicit_standard_on_a_mixed_head() {
    compare_selected(
        MANUAL_HIGH_FLOW,
        &["--filament-volume-map", "0"],
        "Manual",
        (2, 1, 0),
    );
}

#[test]
fn selected_manual_saved_standard_matches_native() {
    compare_selected(
        include_bytes!("../../../../tests/parity/h2c-manual-hybrid/mixed-standard.3mf"),
        &[],
        "Manual",
        (2, 1, 0),
    );
}

#[test]
fn selected_auto_for_flush_groups_the_mixed_head() {
    compare_selected(
        include_bytes!("../../../../tests/parity/h2c-auto-flush-hybrid/right-3-3.3mf"),
        &[],
        "Auto For Flush",
        (2, 1, 0),
    );
}

#[test]
fn saved_mixed_flow_rebuilds_the_flush_matrix() {
    compare(&[], "Standard,High Flow", "0,1", "0,99,140,0,0,331,467,0");
}

#[test]
fn matching_explicit_flows_keep_the_saved_flush_matrix() {
    compare(
        &["--nozzle-volume-type", "Standard,High Flow"],
        "Standard,High Flow",
        "0,1",
        "0,147,79,0,0,491,262,0",
    );
}

#[test]
fn changing_the_explicit_flows_rebuilds_the_flush_matrix() {
    compare(
        &["--nozzle-volume-type", "Standard,Standard"],
        "Standard,Standard",
        "0,0",
        "0,99,140,0,0,331,467,0",
    );
}

#[test]
fn short_nozzle_volume_list_is_rejected_before_slicing() {
    let root = project_folder(MIXED_FLOW);
    let result = ares_slice(&root, &["--nozzle-volume-type", "Standard"]);
    assert!(!result.status.success(), "{root:?}");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("nozzle_volume_type: expected at least 2 entries"),
        "{stderr}; {root:?}"
    );
    assert!(!root.join("ares/plate_1.gcode").exists(), "{root:?}");
}

fn project_folder(project: &[u8]) -> std::path::PathBuf {
    let root = tempfile::Builder::new()
        .prefix("h2c-nozzle-volume-type-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(root.join("input.3mf"), project).unwrap();
    root
}

fn ares_slice(root: &Path, flags: &[&str]) -> Output {
    fs::create_dir(root.join("ares")).unwrap();
    let result = Command::new(stage_installed_cli(root))
        .current_dir(root)
        .args(["--slice", "1", "--outputdir", "ares"])
        .args(flags)
        .arg("input.3mf")
        .output()
        .unwrap();
    fs::write(root.join("ares.stdout"), &result.stdout).unwrap();
    fs::write(root.join("ares.stderr"), &result.stderr).unwrap();
    result
}

fn compare_selected(
    project: &[u8],
    flags: &[&str],
    mode: &str,
    (head, nozzle, volume): (i32, i32, i32),
) {
    compare_plate(
        project,
        flags,
        &[
            format!("; filament_map_mode = {mode}"),
            format!("; filament_map = {head}"),
            format!("; filament_nozzle_map = {nozzle}"),
            format!("; filament_volume_map = {volume}"),
        ],
    );
}

fn compare(flags: &[&str], nozzle_types: &str, filament_volumes: &str, matrix: &str) {
    compare_plate(
        MIXED_FLOW,
        flags,
        &[
            format!("; flush_volumes_matrix = {matrix}"),
            format!("; nozzle_volume_type = {nozzle_types}"),
            format!("; filament_volume_map = {filament_volumes}"),
        ],
    );
}

fn compare_plate(project: &[u8], flags: &[&str], expected: &[String]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = project_folder(project);
    fs::create_dir(root.join("native")).unwrap();
    let args = ["--slice", "1", "--outputdir", "native"]
        .into_iter()
        .chain(flags.iter().copied())
        .chain(["input.3mf"])
        .map(str::to_owned);
    stages::run_live(runner.bin(), args, Stage::Slice, &root)
        .unwrap_or_else(|error| panic!("{error} at {root:?}"));
    let native = fs::read_to_string(root.join("native/plate_1.gcode")).unwrap();
    for line in expected {
        assert!(native.lines().any(|s| s == line), "{line} at {root:?}");
    }
    let result = ares_slice(&root, flags);
    assert!(
        result.status.success(),
        "{}; {root:?}",
        String::from_utf8_lossy(&result.stderr)
    );
    let ares = fs::read(root.join("ares/plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(native.as_bytes(), &ares)
        .unwrap_or_else(|error| panic!("{error}; {root:?}"));
}
