#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use super::cli_no_check::inventory;
use crate::{native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const INPUT_3MF: &[u8] =
    include_bytes!("../../../../tests/parity/validation/allow-mix-temp/compatible.3mf");
const ASSEMBLY_3MF: &[u8] =
    include_bytes!("../../../../tests/parity/auto-lift-query-frame/project.3mf");
const MESH_STL: &[u8] = include_bytes!("../../../../tests/parity/cube10.stl");
const PAINT_STL: &[u8] =
    include_bytes!("../../../../tests/parity/inspect-paint-tiny/tiny-cube.stl");

struct Outcome {
    root: PathBuf,
    native_dir: PathBuf,
    ares_dir: PathBuf,
    native: Output,
    ares: Output,
}

fn case_root(name: &str) -> PathBuf {
    let builder = &mut tempfile::Builder::new();
    let prefix = format!("cli-early-report-{name}-");
    builder.prefix(&prefix);
    match std::env::var_os("ARES_PARITY_ARTIFACT_ROOT") {
        Some(root) => builder.tempdir_in(root),
        None => builder.tempdir(),
    }
    .unwrap()
    .keep()
}

fn execute(bin: &Path, cwd: &Path, tmp: &Path, args: &[&str]) -> Output {
    crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(cwd)
            .env("TMPDIR", tmp)
            .env("TMP", tmp)
            .env("TEMP", tmp)
            .args(args),
    )
}

fn run_pair(
    runner: &OrcaRunner,
    name: &str,
    inputs: &[(&str, &[u8])],
    out_exists: bool,
    (native_args, ares_args): (&[&str], &[&str]),
) -> Outcome {
    let root = case_root(name);
    let tmp = root.join("tmp");
    fs::create_dir(&tmp).unwrap();
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();
    let shared = root.join("shared");
    fs::create_dir(&shared).unwrap();
    for (filename, bytes) in inputs {
        fs::write(native_dir.join(filename), bytes).unwrap();
        fs::write(ares_dir.join(filename), bytes).unwrap();
        fs::write(shared.join(filename), bytes).unwrap();
    }
    if out_exists {
        fs::create_dir(native_dir.join("out")).unwrap();
        fs::create_dir(ares_dir.join("out")).unwrap();
    }
    let native = execute(runner.bin(), &native_dir, &tmp, native_args);
    let ares = execute(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &ares_dir,
        &tmp,
        ares_args,
    );
    Outcome {
        root,
        native_dir,
        ares_dir,
        native,
        ares,
    }
}

impl Outcome {
    fn assert_same(&self, expected_code: i32, log_exists: bool, report_exists: bool) {
        assert_eq!(
            self.native.status.code(),
            Some(expected_code),
            "native status at {:?}: {}",
            self.root,
            String::from_utf8_lossy(&self.native.stderr)
        );
        assert_eq!(
            self.ares.status.code(),
            self.native.status.code(),
            "status at {:?}",
            self.root
        );
        assert_eq!(
            self.ares.stdout, self.native.stdout,
            "stdout at {:?}",
            self.root
        );
        assert_eq!(
            self.ares.stderr, self.native.stderr,
            "stderr at {:?}",
            self.root
        );
        assert_eq!(
            inventory(&self.ares_dir),
            inventory(&self.native_dir),
            "inventory at {:?}",
            self.root
        );
        assert_eq!(
            self.native_dir.join("00000.log").is_file(),
            log_exists,
            "native log presence at {:?}",
            self.root
        );
        assert_eq!(
            self.ares_dir.join("00000.log").is_file(),
            log_exists,
            "ares log presence at {:?}",
            self.root
        );
        assert_eq!(
            self.native_dir.join("out/result.json").is_file(),
            report_exists,
            "native report presence at {:?}",
            self.root
        );
        assert_eq!(
            self.ares_dir.join("out/result.json").is_file(),
            report_exists,
            "ares report presence at {:?}",
            self.root
        );
        assert!(
            !self.native_dir.join("result.json").exists(),
            "cwd report at {:?}",
            self.root
        );
        assert!(
            !self.ares_dir.join("result.json").exists(),
            "cwd report at {:?}",
            self.root
        );
        if log_exists {
            assert_eq!(
                fs::read(self.ares_dir.join("00000.log")).unwrap(),
                fs::read(self.native_dir.join("00000.log")).unwrap(),
                "log at {:?}",
                self.root
            );
        }
        if report_exists {
            assert_eq!(
                result_comparison_bytes(&fs::read(self.ares_dir.join("out/result.json")).unwrap()),
                result_comparison_bytes(
                    &fs::read(self.native_dir.join("out/result.json")).unwrap()
                ),
                "report at {:?}",
                self.root
            );
        }
    }
}

fn with_slice_subcommand(args: &[&'static str]) -> Vec<&'static str> {
    let mut prefixed = vec!["slice"];
    prefixed.extend_from_slice(args);
    prefixed
}

#[test]
fn metadata_size_mismatch_uses_native_log_and_outputdir_report() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, flag) in [("name", "--metadata-name"), ("value", "--metadata-value")] {
        for out_exists in [false, true] {
            let args = [
                "--slice",
                "1",
                "--outputdir",
                "out",
                flag,
                "census",
                "model.3mf",
            ];
            let outcome = run_pair(
                &runner,
                &format!(
                    "metadata-{label}-{}",
                    if out_exists { "out" } else { "absent" }
                ),
                &[("model.3mf", INPUT_3MF)],
                out_exists,
                (&args, &args),
            );
            outcome.assert_same(254, true, out_exists);
        }
    }
}

#[test]
fn load_assemble_list_conflict_uses_native_log_and_outputdir_report() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native_args = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--load-assemble-list",
        "census.json",
        "model.3mf",
    ];
    for out_exists in [false, true] {
        for (route, subcommand) in [("top-level", false), ("slice", true)] {
            let ares_args = if subcommand {
                with_slice_subcommand(&native_args)
            } else {
                native_args.to_vec()
            };
            let outcome = run_pair(
                &runner,
                &format!(
                    "load-assemble-{route}-{}",
                    if out_exists { "out" } else { "absent" }
                ),
                &[("model.3mf", INPUT_3MF), ("census.json", b"{}\n")],
                out_exists,
                (&native_args, &ares_args),
            );
            outcome.assert_same(254, true, out_exists);
        }
    }
}

#[test]
fn assemble_empty_volume_uses_native_log_and_outputdir_report() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native_args = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--assemble",
        "--arrange",
        "0",
        "project.3mf",
    ];
    for out_exists in [false, true] {
        for (route, subcommand) in [("top-level", false), ("slice", true)] {
            let ares_args = if subcommand {
                with_slice_subcommand(&native_args)
            } else {
                native_args.to_vec()
            };
            let outcome = run_pair(
                &runner,
                &format!(
                    "assemble-empty-{route}-{}",
                    if out_exists { "out" } else { "absent" }
                ),
                &[("project.3mf", ASSEMBLY_3MF)],
                out_exists,
                (&native_args, &ares_args),
            );
            outcome.assert_same(206, true, out_exists);
        }
    }
}

#[test]
fn inspect_mesh_outputdir_failure_and_success_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let scenarios = [
        (
            "reject",
            vec![
                "--inspect-mesh",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            254,
        ),
        (
            "success",
            vec![
                "--inspect-mesh",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            0,
        ),
    ];
    for out_exists in [false, true] {
        for (label, args, expected_code) in &scenarios {
            let outcome = run_pair(
                &runner,
                &format!(
                    "inspect-mesh-{label}-{}",
                    if out_exists { "out" } else { "absent" }
                ),
                &[("cube10.stl", MESH_STL)],
                out_exists,
                (args, args),
            );
            outcome.assert_same(*expected_code, false, out_exists);
        }
    }
}

#[test]
fn inspect_paint_outputdir_failure_and_success_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let scenarios = [
        (
            "reject",
            vec![
                "--inspect-paint",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "../shared/tiny.stl",
            ],
            254,
        ),
        (
            "success",
            vec![
                "--inspect-paint",
                "--outputdir",
                "out",
                "../shared/tiny.stl",
            ],
            0,
        ),
    ];
    for out_exists in [false, true] {
        for (label, args, expected_code) in &scenarios {
            let outcome = run_pair(
                &runner,
                &format!(
                    "inspect-paint-{label}-{}",
                    if out_exists { "out" } else { "absent" }
                ),
                &[("tiny.stl", PAINT_STL)],
                out_exists,
                (args, args),
            );
            outcome.assert_same(*expected_code, false, out_exists);
        }
    }
}
