use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};

use super::{OrcaRunner, inventory, normalized_gcode, normalized_report};
use crate::runner::native_cleanup_abort;

pub(super) const CUBE: &str = "cube10.stl";
pub(super) const WEDGE: &str = "non-symmetric-wedge.stl";
pub(super) const TOWER: &str = "layer-fan-priority/step-tower.obj";
pub(super) const SHORT_FACE: &str = "model-load/short-face.obj";
pub(super) const BROKEN: &str = "broken.stl";
pub(super) const EMPTY: &str = "empty.stl";
pub(super) const MISSING: &str = "missing.stl";

macro_rules! plate_cases {
    ($($case:ident: $profiles:expr, $arrange:expr, $inputs:expr => $expected:expr;)+) => {
        $(
            mod $case {
                use super::*;

                #[test]
                fn all_plates() {
                    compare($profiles, 0, $arrange, &$inputs, $expected);
                }

                #[test]
                fn first_plate() {
                    compare($profiles, 1, $arrange, &$inputs, $expected);
                }
            }
        )+
    };
}
pub(super) use plate_cases;

pub(super) enum Expected {
    Slice(u32),
    Failure(i32),
    Unmatched,
}

pub(super) fn compare(
    presets: Option<[&str; 3]>,
    selection: u32,
    arrange: Option<u32>,
    inputs: &[&str],
    expected: Expected,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let repo = crate::runner::repo_root();
    let mut args = Vec::new();
    if let Some([machine, process, filament]) = presets {
        let profiles = repo.join("OrcaSlicer/resources/profiles");
        args.extend([
            "--load-settings".to_owned(),
            format!(
                "{};{}",
                profiles.join(machine).display(),
                profiles.join(process).display()
            ),
            "--load-filaments".to_owned(),
            profiles.join(filament).display().to_string(),
        ]);
    }
    args.extend(["--slice".to_owned(), selection.to_string()]);
    if let Some(mode) = arrange {
        args.extend(["--arrange".to_owned(), mode.to_string()]);
    }
    args.extend(["--outputdir".to_owned(), "out".to_owned()]);
    args.extend(inputs.iter().map(|&file| {
        let path = match file {
            BROKEN | EMPTY | MISSING => root.join(file),
            _ => repo.join("tests/parity").join(file),
        };
        match file {
            BROKEN => fs::write(&path, b"not a mesh\n").unwrap(),
            EMPTY => fs::write(&path, b"").unwrap(),
            _ => {}
        }
        path.display().to_string()
    }));
    fs::write(root.join("argv.txt"), args.join("\n")).unwrap();
    let run = |engine: &str, bin: &Path| {
        let cwd = root.join(engine);
        let out = cwd.join("out");
        fs::create_dir_all(&out).unwrap();
        let appdir = crate::orca_job_appdir::job_appdir(cwd.join("app"));
        let (exit, stdout, stderr) = if engine == "native" {
            let argv: Vec<std::ffi::OsString> = args.iter().map(std::ffi::OsString::from).collect();
            let test = native_cleanup_abort::test_name();
            let lane = native_cleanup_abort::lane();
            let config = native_cleanup_abort::RunConfig {
                artifact_dir: &cwd,
                source_cwd: &cwd,
                args: &argv,
                test: &test,
                lane: &lane,
            };
            let executed = native_cleanup_abort::run_capped(&config, |plan, _| {
                let child = Command::new(bin)
                    .current_dir(&plan.cwd)
                    .env("ORCA_JOB_APPDIR", &appdir)
                    .env("ORCA_250_JOB_APPDIR", &appdir)
                    .env("TMPDIR", &plan.tmp)
                    .args(&plan.args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                    .unwrap();
                let pid = child.id();
                let result = child.wait_with_output().unwrap();
                native_cleanup_abort::AttemptResult {
                    value: (),
                    pid,
                    signal: native_cleanup_abort::terminating_signal(&result.status),
                    exit_code: result.status.code(),
                    stdout: result.stdout,
                    stderr: result.stderr,
                }
            });
            match executed {
                Ok(success) => {
                    fs::write(cwd.join("stdout.log"), &success.stdout).unwrap();
                    fs::write(cwd.join("stderr.log"), &success.stderr).unwrap();
                    let exit = success.exit_code.expect("CLI terminated by signal");
                    fs::write(cwd.join("exit"), exit.to_string()).unwrap();
                    (exit, success.stdout, success.stderr)
                }
                Err(native_cleanup_abort::RunError::Exhausted { last, marker }) => {
                    fs::write(cwd.join("stdout.log"), &last.stdout).unwrap();
                    fs::write(cwd.join("stderr.log"), &last.stderr).unwrap();
                    native_cleanup_abort::exhausted_panic(&test, &lane, &last, &marker);
                }
                Err(native_cleanup_abort::RunError::Setup { attempt, detail }) => {
                    panic!("native cleanup abort rerun setup failed at attempt {attempt}: {detail}")
                }
            }
        } else {
            let child = Command::new(bin)
                .current_dir(&cwd)
                .env("ORCA_JOB_APPDIR", &appdir)
                .env("ORCA_250_JOB_APPDIR", &appdir)
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let result = child.wait_with_output().unwrap();
            fs::write(cwd.join("stdout.log"), &result.stdout).unwrap();
            fs::write(cwd.join("stderr.log"), &result.stderr).unwrap();
            let exit = result.status.code().expect("CLI terminated by signal");
            fs::write(cwd.join("exit"), exit.to_string()).unwrap();
            (exit, result.stdout, result.stderr)
        };
        let (code, files): (_, &[_]) = match expected {
            Expected::Slice(_) => (0, &["plate_1.gcode", "result.json"]),
            Expected::Failure(code) => (code, &["result.json"]),
            Expected::Unmatched => (0, &["result.json"]),
        };
        assert_eq!(exit, code.rem_euclid(256), "{cwd:?}");
        assert_eq!(inventory(&out), files, "{out:?}");
        let report = normalized_report(&out);
        assert_eq!(report["return_code"], code, "{out:?}");
        match expected {
            Expected::Slice(count) => {
                assert_eq!(
                    report["sliced_plates"][0]["triangle_count"], count,
                    "{out:?}"
                );
            }
            Expected::Unmatched => assert_eq!(report["plate_index"], selection, "{out:?}"),
            Expected::Failure(-6 | -3) => assert_eq!(report["plate_index"], 0, "{out:?}"),
            Expected::Failure(_) => {}
        }
        (report, stdout, stderr)
    };
    let native = run("native", runner.bin());
    let ares = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(ares.0, native.0, "report at {root:?}");
    assert_eq!(ares.1, native.1, "stdout at {root:?}");
    assert_eq!(ares.2, native.2, "stderr at {root:?}");
    if matches!(expected, Expected::Slice(_)) {
        let stream = normalized_gcode(&root.join("native/out/plate_1.gcode"));
        assert!(!stream.is_empty(), "{root:?}");
        assert!(
            normalized_gcode(&root.join("ares/out/plate_1.gcode")) == stream,
            "whole G-code differs at {root:?}"
        );
    }
}
