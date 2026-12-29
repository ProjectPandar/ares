//! Parity coverage for refusal order, transform order and refusal logs
//! (`OrcaSlicer.cpp:2972-3005,4228-4284,4723-4960,5142-5148,5291-5299`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, artifacts, native_wall_clock::result_comparison_bytes, runner::repo_root};

const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const MIX: &str = "tests/parity/mixed-filament-runtime/fixed-whole.3mf";
const COMPAT: &str = "tests/parity/validation/cli-exit/compat17";
const EXPLICIT: &str = "tests/parity/bbl-explicit-settings";
const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const BASE: &str = "tests/parity/cli-refusal-order/base.3mf";

#[derive(Clone, Copy)]
enum Project {
    X1c,
    X1cBad,
    MixOrphan,
    Mk4Bad,
    Base,
}

fn patched(source: &Path, mut edit: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut input = ZipArchive::new(Cursor::new(fs::read(source).unwrap())).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let name = file.name().to_owned();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            edit(&mut config);
            bytes = serde_json::to_vec(&config).unwrap();
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn write_project(cwd: &Path, project: Project) {
    let root = repo_root();
    let bytes = match project {
        Project::X1c => fs::read(root.join(X1C)).unwrap(),
        Project::X1cBad => patched(&root.join(X1C), |config| {
            config["layer_height"] = Value::String("0".into());
        }),
        Project::MixOrphan => patched(&root.join(MIX), |config| {
            config["filament_settings_id"] =
                json!(["Bambu PLA Basic @BBL X1C", "Bambu PLA Basic @BBL X1C"]);
            config["enable_mixed_color_sublayer"] = Value::String("1".into());
            config["filament_mixed_components"] = json!(["", "", "1,2"]);
            if let Some(groups) = config["inherits_group"].as_array() {
                let kept = groups[..groups.len().min(4)].to_vec();
                config["inherits_group"] = Value::Array(kept);
            }
        }),
        Project::Mk4Bad => patched(&root.join(MK4), |config| {
            config["layer_height"] = Value::String("0".into());
        }),
        Project::Base => fs::read(root.join(BASE)).unwrap(),
    };
    fs::write(cwd.join("model.3mf"), bytes).unwrap();
}

fn run_side(base: &Path, side: &str, bin: &Path, args: &[&str]) -> (Output, PathBuf) {
    let cwd = base.join(side);
    let tmp = cwd.join("tmp");
    let appdir = artifacts::root_from_env().unwrap().join("orca-app-250");
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .arg("--debug")
        .arg("0")
        .arg("--outputdir")
        .arg("out")
        .args(args)
        .arg("model.3mf")
        .output()
        .unwrap();
    (output, cwd)
}

fn normalize(bytes: &[u8], cwd: &Path, base: &Path) -> String {
    let text = String::from_utf8_lossy(bytes)
        .replace(&cwd.display().to_string(), "<cwd>")
        .replace(&base.display().to_string(), "<base>");
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        if let Some((prefix, rest)) = line.split_once("setting file: ")
            && let Some((_, tail)) = rest.split_once("/resources/")
        {
            out.push_str(prefix);
            out.push_str("setting file: <install>/resources/");
            out.push_str(tail);
        } else {
            out.push_str(line);
        }
    }
    out
}

fn copy_files(cwd: &Path, files: &[(&str, &str)]) {
    for (dir, name) in files {
        fs::copy(repo_root().join(dir).join(name), cwd.join(name)).unwrap();
    }
}

fn compare_case(
    runner: &OrcaRunner,
    case: &str,
    project: Project,
    files: &[(&str, &str)],
    args: &[&str],
    expected: i32,
) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("cli-refusal-order-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let base = dir.path();
    for side in ["native", "ares"] {
        let cwd = base.join(side);
        fs::create_dir_all(&cwd).unwrap();
        write_project(&cwd, project);
        copy_files(&cwd, files);
    }
    let (native, native_dir) = run_side(base, "native", runner.bin(), args);
    assert_eq!(
        native.status.code(),
        Some(expected),
        "Native {case} stderr: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(base, "ares", Path::new(env!("CARGO_BIN_EXE_ares")), args);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares {case} exit code differed; stderr: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        normalize(&ares.stdout, &ares_dir, base),
        normalize(&native.stdout, &native_dir, base),
        "{case}: stdout mismatch"
    );
    assert_eq!(
        normalize(&ares.stderr, &ares_dir, base),
        normalize(&native.stderr, &native_dir, base),
        "{case}: stderr mismatch"
    );
    let native_rj = native_dir.join("out/result.json");
    let ares_rj = ares_dir.join("out/result.json");
    assert_eq!(
        ares_rj.exists(),
        native_rj.exists(),
        "{case}: result existence"
    );
    if native_rj.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(&ares_rj).unwrap()),
            result_comparison_bytes(&fs::read(&native_rj).unwrap()),
            "{case}: result.json mismatch"
        );
    }
    let native_log = native_dir.join("00000.log");
    let ares_log = ares_dir.join("00000.log");
    assert_eq!(
        ares_log.exists(),
        native_log.exists(),
        "{case}: log existence"
    );
    if native_log.exists() {
        assert_eq!(
            normalize(&fs::read(&ares_log).unwrap(), &ares_dir, base),
            normalize(&fs::read(&native_log).unwrap(), &native_dir, base),
            "{case}: 00000.log mismatch"
        );
    }
    let native_gcode = native_dir.join("out/plate_1.gcode");
    if native_gcode.exists() {
        let ares_gcode = ares_dir.join("out/plate_1.gcode");
        let count = |path: &Path| {
            String::from_utf8_lossy(&fs::read(path).unwrap())
                .lines()
                .filter(|line| *line == "; print_compatible_printers = ")
                .count()
        };
        assert_eq!(count(&native_gcode), 1, "{case}: native config key");
        assert_eq!(count(&ares_gcode), 1, "{case}: ares config key");
    }
}

#[test]
fn refusal_order_and_logs_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let compat = [
        (COMPAT, "machine-same-name.json"),
        (COMPAT, "process-compatible-excluding.json"),
    ];
    let excl = [(COMPAT, "process-compatible-excluding.json")];
    let x1c = [
        (EXPLICIT, "machine.json"),
        (EXPLICIT, "process.json"),
        (EXPLICIT, "pla.json"),
    ];
    let cases: [(&str, Project, &[(&str, &str)], &[&str], i32); 22] = [
        (
            "info-incompatible-before-repetition",
            Project::X1c,
            &compat,
            &[
                "--load-settings",
                "machine-same-name.json;process-compatible-excluding.json",
                "--info",
                "--repetitions",
                "2",
            ],
            240,
        ),
        (
            "export3mf-incompatible-before-repetition",
            Project::X1c,
            &compat,
            &[
                "--load-settings",
                "machine-same-name.json;process-compatible-excluding.json",
                "--repetitions",
                "2",
                "--export-3mf",
                "out/o.3mf",
            ],
            240,
        ),
        (
            "exportstl-excluding-before-repetition",
            Project::X1c,
            &excl,
            &[
                "--load-settings",
                "process-compatible-excluding.json",
                "--export-stl",
                "--repetitions",
                "2",
            ],
            239,
        ),
        (
            "slice0-export3mf-incompatible-before-repetition",
            Project::X1c,
            &compat,
            &[
                "--load-settings",
                "machine-same-name.json;process-compatible-excluding.json",
                "--slice",
                "0",
                "--repetitions",
                "2",
                "--export-3mf",
                "out/o.3mf",
            ],
            240,
        ),
        (
            "slice0-mixed-slot-log",
            Project::MixOrphan,
            &[],
            &["--slice", "0", "--repetitions", "2"],
            187,
        ),
        (
            "slice0-invalid-value-before-repetition",
            Project::X1cBad,
            &[],
            &["--slice", "0", "--repetitions", "2"],
            238,
        ),
        (
            "info-invalid-value-before-downward",
            Project::X1cBad,
            &[],
            &["--downward-check", "--info", "--repetitions", "2"],
            238,
        ),
        (
            "slice0-downward-missing-valid",
            Project::X1c,
            &[],
            &["--downward-check", "--slice", "0", "--repetitions", "2"],
            253,
        ),
        (
            "info-downward-missing-valid",
            Project::X1c,
            &[],
            &["--downward-check", "--info", "--repetitions", "2"],
            253,
        ),
        (
            "slice9-repetitions-plate-range",
            Project::X1c,
            &[],
            &["--slice", "9", "--repetitions", "2"],
            254,
        ),
        (
            "slice9-plate-range",
            Project::X1c,
            &[],
            &["--slice", "9"],
            254,
        ),
        (
            "slice9-repetitions-preset-warning",
            Project::X1c,
            &x1c,
            &[
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "pla.json",
                "--slice",
                "9",
                "--repetitions",
                "2",
            ],
            254,
        ),
        (
            "slice0-orient-after-repetition",
            Project::X1c,
            &x1c,
            &[
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "pla.json",
                "--slice",
                "0",
                "--repetitions",
                "2",
                "--orient",
                "1",
            ],
            254,
        ),
        (
            "scale-before-repetition",
            Project::X1c,
            &[],
            &["--scale", "0", "--repetitions", "2", "--slice", "0"],
            254,
        ),
        (
            "repetition-before-scale",
            Project::X1c,
            &[],
            &["--repetitions", "2", "--scale", "0", "--slice", "0"],
            254,
        ),
        (
            "slice1-export3mf-save-log",
            Project::X1c,
            &[],
            &[
                "--slice",
                "1",
                "--repetitions",
                "2",
                "--export-3mf",
                "out/o.3mf",
            ],
            243,
        ),
        (
            "info-scale-incompatible",
            Project::X1c,
            &compat,
            &[
                "--load-settings",
                "machine-same-name.json;process-compatible-excluding.json",
                "--scale",
                "0",
                "--info",
            ],
            240,
        ),
        (
            "exportstl-scale-excluding",
            Project::X1c,
            &excl,
            &[
                "--load-settings",
                "process-compatible-excluding.json",
                "--scale",
                "0",
                "--export-stl",
            ],
            239,
        ),
        (
            "mixed-slot-log-and-upward",
            Project::MixOrphan,
            &x1c,
            &[
                "--load-settings",
                "machine.json;process.json",
                "--load-filaments",
                "pla.json",
                "--slice",
                "0",
                "--repetitions",
                "2",
                "--export-3mf",
                "out/o.3mf",
            ],
            187,
        ),
        (
            "vendor-miss-log-slice9",
            Project::Mk4Bad,
            &[],
            &["--slice", "9"],
            238,
        ),
        (
            "up-to-date-variant-logs-export-stl",
            Project::X1c,
            &[],
            &["--uptodate", "--export-stl", "--repetitions", "2"],
            254,
        ),
        (
            "non-bbl-slice-keeps-print-compatible-printers",
            Project::Base,
            &[],
            &["--slice", "0"],
            0,
        ),
    ];
    for (case, project, files, args, expected) in cases {
        compare_case(&runner, case, project, files, args, expected);
    }
}
