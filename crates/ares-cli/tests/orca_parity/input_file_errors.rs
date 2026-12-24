#![cfg(target_os = "linux")]
//! Native positional input errors: each file is checked and loaded before the next
//! (`OrcaSlicer.cpp:1724-1740`), on the slice subcommand and the direct routes.
#[path = "saved_float_arguments.rs"]
mod saved_float_arguments;
use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use crate::{
    artifacts,
    case_support::cli_run,
    runner::{OrcaRunner, repo_root},
};

fn root(case: &str) -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix(&format!("input-file-errors-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
}

fn strings(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn presets() -> (String, String) {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let machine = profiles.join("Creality/machine/Creality Ender-3 0.4 nozzle.json");
    let process = profiles.join("Creality/process/0.20mm Standard @Creality Ender3 0.4.json");
    let filament = profiles.join("Creality/filament/Hyper PETG @Ender-3 V4-all.json");
    (
        format!("{};{}", machine.display(), process.display()),
        filament.display().to_string(),
    )
}

fn check(root: &Path, native: &std::process::Output, ares: &std::process::Output, expected: i32) {
    assert_eq!(
        native.status.code(),
        Some(expected),
        "native: {:?}",
        native.stderr
    );
    assert_eq!(
        ares.status.code(),
        Some(expected),
        "ares: {:?}",
        ares.stderr
    );
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let read = |engine: &str| -> Option<Value> {
        let bytes = fs::read(root.join(engine).join("cwd/out/result.json")).ok()?;
        let mut report: Value = serde_json::from_slice(&bytes).unwrap();
        for field in ["prepare_time", "export_time"] {
            if report.get(field).is_some() {
                report[field] = Value::from(0);
            }
        }
        Some(report)
    };
    assert_eq!(
        read("ares"),
        read("native"),
        "result.json differs: {root:?}"
    );
}

fn run_pair(root: &Path, native_argv: &[OsString], ares_argv: &[OsString], expected: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = cli_run(runner.bin(), root, "native", native_argv);
    let ares = cli_run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root,
        "ares",
        ares_argv,
    );
    check(root, &native, &ares, expected);
}

fn inputs(root: &Path, damaged_first: bool) -> (String, String) {
    let bad = root.join("bad.stl");
    fs::write(&bad, b"not an stl file\n").unwrap();
    let first = if damaged_first {
        bad.to_string_lossy().into_owned()
    } else {
        repo_root()
            .join("tests/parity/cube10.stl")
            .to_string_lossy()
            .into_owned()
    };
    let missing = root.join("absent.stl").to_string_lossy().into_owned();
    (first, missing)
}

#[test]
fn slice_subcommand_reports_first_file_error_before_later_missing() {
    let (settings, filament) = presets();
    let resources = repo_root().join("OrcaSlicer/resources");
    for (case, damaged, expected) in [
        ("valid-missing", false, 253),
        ("damaged-missing", true, 250),
    ] {
        let root = root(case);
        let (first, missing) = inputs(root.path(), damaged);
        let native_args = strings(&[
            "--debug",
            "0",
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
            &first,
            &missing,
        ]);
        let ares_args = strings(&[
            "slice",
            "--resources-dir",
            resources.to_str().unwrap(),
            "--load-settings",
            &settings,
            "--load-filaments",
            &filament,
            "-o",
            "out/plate_1.gcode",
            &first,
            &missing,
        ]);
        run_pair(root.path(), &native_args, &ares_args, expected);
    }
}

#[test]
fn direct_routes_report_first_file_error_before_later_missing() {
    let (settings, filament) = presets();
    let actions: &[(&str, &[&str])] = &[
        (
            "slice",
            &["--slice", "0", "--arrange", "0", "--outputdir", "out"],
        ),
        ("export-stl", &["--export-stl", "--outputdir", "out"]),
        (
            "export-3mf",
            &["--export-3mf", "model.3mf", "--outputdir", "out"],
        ),
        (
            "export-settings",
            &["--export-settings", "settings.json", "--outputdir", "out"],
        ),
        ("info", &["--info", "--outputdir", "out"]),
    ];
    for (action, flags) in actions {
        for (case, damaged, expected) in [
            ("valid-missing", false, 253),
            ("damaged-missing", true, 250),
        ] {
            let root = root(&format!("{action}-{case}"));
            let (first, missing) = inputs(root.path(), damaged);
            let mut args: Vec<&str> = vec!["--debug", "0"];
            args.extend_from_slice(flags);
            if *action != "info" {
                args.extend_from_slice(&[
                    "--load-settings",
                    &settings,
                    "--load-filaments",
                    &filament,
                ]);
            }
            args.extend_from_slice(&[&first, &missing]);
            let argv = strings(&args);
            run_pair(root.path(), &argv, &argv, expected);
        }
    }
}

#[test]
fn info_reads_all_inputs_before_loading_presets() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    for (case, missing, damaged, expected) in [
        ("missing", true, false, 253),
        ("damaged", false, true, 250),
        ("preset", false, false, 251),
    ] {
        let root = root(&format!("info-preset-{case}"));
        fs::copy(
            repo_root().join("tests/parity/cube10.stl"),
            root.path().join("a.stl"),
        )
        .unwrap();
        fs::write(root.path().join("bad.stl"), b"not an stl file\n").unwrap();
        fs::write(root.path().join("bad.json"), b"not json\n").unwrap();
        let good = root.path().join("a.stl").to_string_lossy().into_owned();
        let bad = root.path().join("bad.stl").to_string_lossy().into_owned();
        let absent = root.path().join("none.stl").to_string_lossy().into_owned();
        let preset = root.path().join("bad.json").to_string_lossy().into_owned();
        let mut args: Vec<&str> = vec![
            "--debug",
            "0",
            "--info",
            "--load-settings",
            &preset,
            "--outputdir",
            "out",
            &good,
        ];
        if missing {
            args.push(&absent);
        } else if damaged {
            args.push(&bad);
        }
        let argv = strings(&args);
        run_pair(root.path(), &argv, &argv, expected);
    }
}
