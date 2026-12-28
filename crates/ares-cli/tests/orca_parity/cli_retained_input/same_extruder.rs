#[cfg(target_os = "linux")]
use std::{fs, path::Path, process::Command};

use ares_core::GenerationMetadata;
use serde_json::json;

#[cfg(target_os = "linux")]
use super::ALL_MAPS;
use super::{INPUT, with_settings};
use crate::runner::{OrcaRunner, native_api_cli::NativeCase};
#[cfg(target_os = "linux")]
use crate::{
    artifacts, case_support::cli_compatible_expression_group::stage_installed_cli, golden,
};

#[cfg(target_os = "linux")]
#[test]
fn explicit_selected_plate_rams_between_nozzles_on_the_same_extruder() {
    compare_direct("same-extruder-selected-", INPUT, "1", &ALL_MAPS, true);
}

#[cfg(target_os = "linux")]
#[test]
fn embedded_all_plates_ram_between_nozzles_on_the_same_extruder() {
    compare_direct("same-extruder-all-plates-", INPUT, "0", &[], true);
}

#[cfg(target_os = "linux")]
#[test]
fn zero_nozzle_change_travel_time_still_rams_on_the_same_extruder() {
    let project = with_settings(json!({"filament_ramming_travel_time_nc": ["0", "0"]}));
    compare_direct(
        "same-extruder-zero-travel-",
        &project,
        "1",
        &ALL_MAPS,
        false,
    );
}

#[test]
fn saved_nozzle_manual_project_rams_through_the_api_and_slice_subcommand() {
    compare_saved(INPUT, "same-extruder-saved-nozzle-manual-");
}

#[test]
fn saved_manual_project_groups_nozzles_and_rams_within_the_assigned_extruder() {
    let project = with_settings(json!({"filament_map_mode": "Manual"}));
    compare_saved(&project, "same-extruder-saved-manual-");
}

#[cfg(target_os = "linux")]
fn compare_direct(prefix: &str, project: &[u8], plate: &str, flags: &[&str], reverse: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let run = |bin: &Path, name: &str| {
        let cwd = root.join(name);
        let out = cwd.join("out");
        fs::create_dir_all(&out).unwrap();
        let result = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&cwd)
                .args(["--slice", plate, "--outputdir", "out"])
                .args(flags)
                .arg(&input),
        );
        fs::write(cwd.join("stdout"), &result.stdout).unwrap();
        fs::write(cwd.join("stderr"), &result.stderr).unwrap();
        assert!(
            result.status.success(),
            "{cwd:?}: {:?}",
            result.status.code()
        );
        fs::read(out.join("plate_1.gcode")).unwrap()
    };
    let native = run(runner.bin(), "native");
    let ares = run(&stage_installed_cli(&root), "ares");
    assert_ramming(std::str::from_utf8(&native).unwrap(), reverse);
    golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("{root:?}: {error}"));
}

fn compare_saved(project: &[u8], prefix: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, project, prefix);
    assert_ramming(&case.native, true);
    case.compare(GenerationMetadata::deterministic(1980, 1, 1, 0, 0, 0));
}

fn assert_ramming(native: &str, reverse: bool) {
    assert!(native.contains("; filament_map = 2,2\n"));
    let starts = native
        .lines()
        .filter(|line| line.starts_with("M632 "))
        .count();
    assert!(starts > 0);
    assert_eq!(
        starts,
        native.lines().filter(|line| *line == "M633").count()
    );
    let has_reverse = native.split("\nM632 ").skip(1).any(|section| {
        section
            .split_once("\nM633\n")
            .unwrap()
            .0
            .lines()
            .any(|line| {
                let Some(words) = line.strip_prefix("G1 ") else {
                    return false;
                };
                words
                    .split_whitespace()
                    .any(|word| word.starts_with(['X', 'Y']))
                    && !words.split_whitespace().any(|word| word.starts_with('E'))
            })
    });
    assert_eq!(has_reverse, reverse);
}
