//! Parity coverage for the scale refusal inside the core transform loop
//! (`OrcaSlicer.cpp:4938-4960,5142-5148`) against preset, compatibility,
//! mixed-slot, value and downward refusals.
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::Value;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, artifacts, native_wall_clock::result_comparison_bytes, runner::repo_root};

const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const TWO: &str = "tests/parity/saved-many-plates/two-objects.3mf";
const COMPAT: &str = "tests/parity/validation/cli-exit/compat17";

type ScaleCase = (
    &'static str,
    Project,
    &'static [&'static str],
    &'static [&'static str],
    i32,
);

#[derive(Clone, Copy)]
enum Project {
    X1c,
    X1cBad,
    Two,
    TwoBad,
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
        Project::Two => fs::read(root.join(TWO)).unwrap(),
        Project::TwoBad => patched(&root.join(TWO), |config| {
            config["wall_loops"] = Value::String("-3".into());
        }),
    };
    fs::write(cwd.join("model.3mf"), bytes).unwrap();
}

fn run_side(base: &Path, side: &str, bin: &Path, args: &[&str]) -> (Output, PathBuf) {
    let cwd = base.join(side);
    let tmp = cwd.join("tmp");
    let appdir = crate::orca_job_appdir::job_appdir(base.join(format!("{side}-app")));
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = Command::new(bin)
        .current_dir(&cwd)
        .env("TMPDIR", &tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .env("ORCA_JOB_APPDIR", &appdir)
        .arg("--outputdir")
        .arg("out")
        .args(args)
        .arg("model.3mf")
        .output()
        .unwrap();
    (output, cwd)
}

fn normalize(bytes: &[u8], cwd: &Path, base: &Path) -> String {
    String::from_utf8_lossy(bytes)
        .replace(&cwd.display().to_string(), "<cwd>")
        .replace(&base.display().to_string(), "<base>")
}

fn compare_case(
    (runner, case): (&OrcaRunner, &str),
    project: Project,
    files: &[&str],
    args: &[&str],
    expected: i32,
) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("cli-scale-order-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let base = dir.path();
    for side in ["native", "ares"] {
        let cwd = base.join(side);
        fs::create_dir_all(&cwd).unwrap();
        write_project(&cwd, project);
        for file in files {
            let name = Path::new(file).file_name().unwrap();
            fs::copy(repo_root().join(COMPAT).join(name), cwd.join(name)).unwrap();
        }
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
        "{case}: result.json existence mismatch"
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
        "{case}: 00000.log existence mismatch"
    );
    if native_log.exists() {
        assert_eq!(
            normalize(&fs::read(&ares_log).unwrap(), &ares_dir, base),
            normalize(&fs::read(&native_log).unwrap(), &native_dir, base),
            "{case}: 00000.log mismatch"
        );
    }
}

#[test]
fn scale_refusal_follows_preset_compatibility_value_and_transform_order() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let cases: [ScaleCase; 11] = [
        (
            "missing-preset",
            Project::X1c,
            &[],
            &[
                "--load-settings",
                "missing.json",
                "--scale",
                "0",
                "--slice",
                "0",
            ],
            253,
        ),
        (
            "process-excluding-slice9",
            Project::X1c,
            &["process-compatible-excluding.json"],
            &[
                "--load-settings",
                "process-compatible-excluding.json",
                "--scale",
                "0",
                "--slice",
                "9",
            ],
            239,
        ),
        (
            "two-incompatible-slice0",
            Project::Two,
            &[
                "machine-same-name.json",
                "process-compatible-excluding.json",
            ],
            &[
                "--load-settings",
                "machine-same-name.json;process-compatible-excluding.json",
                "--scale",
                "0",
                "--slice",
                "0",
            ],
            239,
        ),
        (
            "new-machine-slice0",
            Project::X1c,
            &[
                "machine-same-name.json",
                "process-compatible-excluding.json",
            ],
            &[
                "--load-settings",
                "machine-same-name.json;process-compatible-excluding.json",
                "--scale",
                "0",
                "--slice",
                "0",
            ],
            240,
        ),
        (
            "invalid-value-none",
            Project::X1cBad,
            &[],
            &["--scale=-1", "--slice", "1"],
            238,
        ),
        (
            "invalid-value-downward",
            Project::TwoBad,
            &[],
            &["--downward-check", "--scale", "0", "--slice", "0"],
            238,
        ),
        (
            "up-to-date-export-log",
            Project::X1c,
            &[],
            &["--uptodate", "--scale", "0", "--export-3mf", "out/o.3mf"],
            254,
        ),
        (
            "repetitions-before-scale",
            Project::X1c,
            &[],
            &["--repetitions", "2", "--scale", "0", "--slice", "0"],
            254,
        ),
        (
            "downward-export-log",
            Project::Two,
            &[],
            &[
                "--downward-check",
                "--scale",
                "0",
                "--export-3mf",
                "out/o.3mf",
            ],
            254,
        ),
        (
            "scale-after-slice0",
            Project::X1c,
            &[],
            &["--scale", "0", "--slice", "0"],
            254,
        ),
        (
            "none-export-log",
            Project::X1c,
            &[],
            &["--scale", "0", "--export-3mf", "out/o.3mf"],
            254,
        ),
    ];
    for (case, project, files, args, expected) in cases {
        compare_case((&runner, case), project, files, args, expected);
    }
}
