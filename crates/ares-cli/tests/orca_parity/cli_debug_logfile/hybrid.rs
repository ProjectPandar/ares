use std::{fs, path::Path};

use super::{parent::run, saved_template::artifact_dir};
use crate::{
    case_support::{cli_no_check::inventory, export_3mf_sliced::invoke},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const AUTO: &str = "h2c-auto-flush-hybrid/alternate-maxima.3mf";
const GROUPED: &str = "filament-group-flush-mechanisms/h2c_manual_multi_nozzle_hybrid.3mf";
const WARNING: &str = "get_extruder_variant_string, unsupported NozzleVolumeType=2\n";
const TWO_WARNINGS: &str = "get_extruder_variant_string, unsupported NozzleVolumeType=2\nget_extruder_variant_string, unsupported NozzleVolumeType=2\n";
const PLAIN: &str = "found slicing or export error for partplate 1\n";
const CREATED: &str = "[WARNING]: the parent path out is not there, create it!\n";
const SLICE: &[&str] = &["--slice", "1", "--outputdir", "out"];

fn slice(source: &str, flags: &[&str], expected: &str) {
    run(
        ("hybrid-lookup-", source),
        &[],
        &[SLICE, flags].concat(),
        true,
        (0, expected),
    );
}

fn refused_slice(source: &str, flags: &[&str], expected: &str) {
    run(
        ("hybrid-lookup-", source),
        &[],
        &[SLICE, flags].concat(),
        true,
        (156, expected),
    );
}

#[test]
fn multi_nozzle_reports_each_lookup() {
    refused_slice(GROUPED, &[], &format!("{TWO_WARNINGS}{PLAIN}"));
}

#[test]
fn automatic_head_uses_a_physical_volume_at_export() {
    slice(AUTO, &[], TWO_WARNINGS);
}

#[test]
fn left_hybrid_head_logs_at_load() {
    slice("h2c-auto-flush-hybrid/left-hybrid.3mf", &[], TWO_WARNINGS);
}

#[test]
fn right_hybrid_with_high_flow_nozzles() {
    slice("h2c-auto-flush-hybrid/right-0-3.3mf", &[], TWO_WARNINGS);
}

#[test]
fn right_hybrid_with_both_volumes() {
    slice("h2c-auto-flush-hybrid/right-3-3.3mf", &[], TWO_WARNINGS);
}

#[test]
fn manual_standard_assignment_logs_only_at_load() {
    slice("h2c-manual-hybrid/mixed-standard.3mf", &[], TWO_WARNINGS);
}

#[test]
fn manual_high_flow_assignment_logs_only_at_load() {
    action(
        "h2c-manual-hybrid/mixed-high-flow.3mf",
        &[],
        SLICE,
        (0, &format!("{TWO_WARNINGS}{CREATED}")),
    );
}

#[test]
fn standard_automatic_control_is_silent() {
    slice("h2c-auto-flush-hybrid/control.3mf", &[], "");
}

#[test]
fn grouped_non_hybrid_control_is_silent() {
    slice(
        "filament-group-flush-mechanisms/h2c_manual_multi_nozzle.3mf",
        &[],
        "",
    );
}

#[test]
fn load_precedes_vendor_lookup_and_directory_creation() {
    run(
        ("hybrid-lookup-", AUTO),
        &["--filament-settings-id", "Routing PLA 1"],
        SLICE,
        false,
        (
            0,
            &format!(
                "{WARNING}find_preset_vendor Could not find vendor for preset Routing PLA 1\n{WARNING}{CREATED}"
            ),
        ),
    );
}

#[test]
fn fatal_only_suppresses_load_and_export() {
    refused_slice(
        GROUPED,
        &["--debug", "0", "--logfile", "nested/hybrid.log"],
        "",
    );
}

#[test]
fn explicit_file_receives_load_and_export() {
    refused_slice(
        GROUPED,
        &["--debug", "1", "--logfile", "nested/hybrid.log"],
        &format!("{TWO_WARNINGS}{PLAIN}"),
    );
}

#[test]
fn all_plates_create_the_parent_between_load_and_export() {
    action(
        GROUPED,
        &[],
        &["--slice", "0", "--outputdir", "out"],
        (156, &format!("{TWO_WARNINGS}{PLAIN}")),
    );
}

#[test]
fn more_layers_change_the_number_of_lookups() {
    action(
        GROUPED,
        &["--layer-height", "0.10"],
        SLICE,
        (156, &format!("{TWO_WARNINGS}{PLAIN}")),
    );
}

#[test]
fn tool_errors_bracket_layer_lookups() {
    action(
        GROUPED,
        &["--machine-start-gcode", "T7", "--machine-end-gcode", "T9"],
        SLICE,
        (156, &format!("{TWO_WARNINGS}{PLAIN}")),
    );
}

#[test]
fn settings_export_checks_each_saved_head() {
    action(
        AUTO,
        &["--nozzle-volume-type", "Hybrid,Hybrid"],
        &["--export-settings", "settings.json"],
        (0, &TWO_WARNINGS.repeat(2)),
    );
}

#[test]
fn saved_export_logs_before_thumbnails() {
    action(
        AUTO,
        &[],
        &["--export-3mf", "export.3mf"],
        (0, TWO_WARNINGS),
    );
}

#[test]
fn sliced_export_uses_the_resolved_volume() {
    action(
        AUTO,
        &[],
        &["--slice", "1", "--export-3mf", "export.3mf"],
        (0, TWO_WARNINGS),
    );
}

fn action(source: &str, save_flags: &[&str], flags: &[&str], (exit, expected): (i32, &str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("hybrid-lookup-");
    let save = root.join("save/cwd");
    fs::create_dir_all(&save).unwrap();
    let path = repo_root().join("tests/parity").join(source);
    let save_args = [
        &["--export-3mf", "saved.3mf"][..],
        save_flags,
        &[path.to_str().unwrap()],
    ]
    .concat();
    assert_eq!(invoke(runner.bin(), &save, &save_args), Some(0), "{root:?}");
    let input = fs::read(save.join("saved.3mf")).unwrap();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let args = [flags, &["input.3mf"]].concat();
    for (cwd, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        fs::write(cwd.join("input.3mf"), &input).unwrap();
        assert_eq!(invoke(bin, cwd, &args), Some(exit), "{cwd:?}");
        assert_eq!(fs::read(cwd.join("input.3mf")).unwrap(), input);
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{root:?}"
        );
    }
    let read = |dir: &Path, file: &str| fs::read(dir.join(file)).unwrap();
    if flags.contains(&"--export-settings") {
        assert_eq!(
            read(&native, "settings.json"),
            read(&ares, "settings.json"),
            "{root:?}"
        );
    } else if exit == 0 {
        let report = if flags.contains(&"--outputdir") {
            "out/result.json"
        } else {
            "result.json"
        };
        let stable = |dir: &Path| result_comparison_bytes(&read(dir, report));
        assert_eq!(stable(&native), stable(&ares), "{root:?}");
    }
    if exit == 0 && flags.contains(&"--outputdir") {
        let file = "out/plate_1.gcode";
        for dir in [&native, &ares] {
            assert!(fs::metadata(dir.join(file)).unwrap().len() > 0);
        }
    }
    for dir in [&native, &ares] {
        let log =
            fs::read_to_string(dir.join("00000.log")).unwrap_or_else(|e| panic!("{dir:?}: {e}"));
        if flags.contains(&"--export-3mf") {
            assert!(fs::metadata(dir.join("export.3mf")).unwrap().len() > 0);
            let rest = log
                .strip_prefix(expected)
                .unwrap_or_else(|| panic!("{dir:?}: {log}"));
            assert!(!rest.contains("get_extruder_variant_string"), "{dir:?}");
        } else {
            assert_eq!(log, expected, "{dir:?}");
        }
    }
    assert_eq!(inventory(&native), inventory(&ares), "{root:?}");
}
