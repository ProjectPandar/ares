//! `OrcaSlicer.cpp:1104-1153, 4725-4750`: an empty `--downward-settings`
//! expands the `cli_config.json` default list (spec:
//! docs/architecture/cli-downward-default-targets.md).
#![cfg(target_os = "linux")]

use std::{fs, path::PathBuf};

use serde_json::json;

use crate::{
    case_support::cli_inventory as inventory, golden::compare_ordered_bytes_generator_only,
};

#[path = "cli_downward_default_targets/support.rs"]
mod support;

use support::{
    argv, assert_default_failure, assert_failure_report, assert_report_equal, default_failure_case,
    edited_case, engine, fixture, machine_fixture, pair, path, stock,
};

#[test]
fn x1c_saved_default_list_slice_one_matches_native() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-slice1-");
    let input = stock("x1c");
    let args = argv(&[
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--downward-check",
        &input,
    ]);
    default_failure_case(&runner, &root, &args, &args);
}

#[test]
fn x1c_saved_default_list_absent_output_directory_matches_native() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-absent-");
    let input = stock("x1c");
    let args = argv(&[
        "--slice",
        "1",
        "--outputdir",
        "absent",
        "--downward-check",
        &input,
    ]);
    let (native, ares, native_cwd, ares_cwd) = pair(&runner, &root, (&args, &args));
    assert_default_failure((&native, &ares), (&native_cwd, &ares_cwd));
    assert_eq!(inventory(&native_cwd), ["out/"]);
    assert_eq!(inventory(&ares_cwd), ["out/"]);
    assert!(!native_cwd.join("absent").exists());
    assert!(!ares_cwd.join("absent").exists());
}

#[test]
fn x1c_saved_default_list_slice_zero_matches_native() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-slice0-");
    let input = stock("x1c");
    let args = argv(&[
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--downward-check",
        &input,
    ]);
    default_failure_case(&runner, &root, &args, &args);
}

#[test]
fn x1c_saved_default_list_with_load_settings_slice_one_matches_native() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-load-slice1-");
    let machine = machine_fixture(&root);
    let input = stock("x1c");
    let args = argv(&[
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--downward-check",
        "--load-settings",
        &machine,
        &input,
    ]);
    default_failure_case(&runner, &root, &args, &args);
}

#[test]
fn x1c_saved_default_list_with_load_settings_slice_zero_matches_native() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-load-slice0-");
    let machine = machine_fixture(&root);
    let input = stock("x1c");
    let args = argv(&[
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--downward-check",
        "--load-settings",
        &machine,
        &input,
    ]);
    default_failure_case(&runner, &root, &args, &args);
}

#[test]
fn x1c_saved_default_list_slice_subcommand_matches_native() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-slice-subcommand-");
    let input = stock("x1c");
    let native = argv(&[
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--downward-check",
        &input,
    ]);
    let ares = argv(&[
        "slice",
        "--downward-check",
        "-o",
        "out/plate_1.gcode",
        &input,
    ]);
    default_failure_case(&runner, &root, &native, &ares);
}

#[test]
fn non_bbl_saved_control_matches_native() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-mk4-");
    let input = stock("mk4");
    let args = argv(&[
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--downward-check",
        &input,
    ]);
    let (native, ares, native_cwd, ares_cwd) = pair(&runner, &root, (&args, &args));
    assert_eq!(native.status.code(), Some(0));
    assert_eq!(ares.status.code(), Some(0));
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd));
    let (native_report, ares_report) = assert_report_equal(&native_cwd, &ares_cwd);
    assert!(native_report.get("downward_compatible_machine").is_none());
    assert!(ares_report.get("downward_compatible_machine").is_none());
    let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
    assert_eq!(
        compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode),
        Ok(())
    );
}

#[test]
fn edited_x1c_identity_controls_keep_default_list_empty() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-edited-");
    let source = PathBuf::from(stock("x1c"));
    edited_case(
        &runner,
        (&root, &source),
        ("unknown-model", |settings| {
            settings.insert("printer_model".into(), json!("Bambu Lab X9"));
        }),
    );
    edited_case(
        &runner,
        (&root, &source),
        ("name-not-in-map", |settings| {
            settings.insert("printer_model".into(), json!("Bambu Lab A1 mini"));
        }),
    );
    edited_case(
        &runner,
        (&root, &source),
        ("missing-model", |settings| {
            settings.remove("printer_model");
        }),
    );
}

#[test]
fn explicit_downward_settings_target_wins_over_default_list() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-explicit-");
    let input = stock("x1c");
    let missing = root.join("missing.json");
    let args = argv(&[
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--downward-check",
        "--downward-settings",
        missing.to_str().unwrap(),
        &input,
    ]);
    let (native, ares, native_cwd, ares_cwd) = pair(&runner, &root, (&args, &args));
    assert_eq!(native.status.code(), Some(253));
    assert_eq!(ares.status.code(), native.status.code());
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(
        native.stderr,
        format!(
            "operator(): can not find setting file: {}\n",
            missing.display()
        )
        .as_bytes()
    );
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd));
    assert_failure_report(&native_cwd, &ares_cwd);
}

#[test]
fn direct_stl_control_does_not_expand_default_list() {
    let Some(runner) = engine() else {
        return;
    };
    let root = fixture("downward-default-stl-");
    let input = path("tests/parity/stl-exact-repeated-corners/clean.stl");
    let args = argv(&[
        "--slice",
        "1",
        "--downward-check",
        "--outputdir",
        "out",
        &input,
    ]);
    let (native, ares, native_cwd, ares_cwd) = pair(&runner, &root, (&args, &args));
    assert_eq!(ares.status.code(), native.status.code());
    assert_eq!(ares.stdout, native.stdout);
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd));
    let stderr = String::from_utf8_lossy(&ares.stderr);
    assert!(!stderr.contains("machine_full"), "{stderr}");
    if native_cwd.join("out/result.json").exists() {
        assert_report_equal(&native_cwd, &ares_cwd);
    }
}
