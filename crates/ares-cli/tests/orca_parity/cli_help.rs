//! `--help`/`-h` is a CLI action (`PrintConfig.cpp:12787-12791`,
//! `OrcaSlicer.cpp:6298-6303`): it prints help and continues, and the run ends
//! with the success report (`OrcaSlicer.cpp:8126-8136`) in `outputdir` or cwd
//! (`:535-586`), with a missing output directory ignored.
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{cli_retained_input::normalize_generator, native_wall_clock::result_comparison_bytes};

const INPUT: &str = "tests/parity/validation/allow-mix-temp/compatible.3mf";

fn input() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(INPUT)
}

fn case_root(case: &str) -> PathBuf {
    let prefix = format!("cli-help-{case}-");
    let mut builder = tempfile::Builder::new();
    builder.prefix(&prefix);
    let root = match std::env::var_os("ARES_PARITY_ARTIFACT_ROOT") {
        Some(root) => builder.tempdir_in(root),
        None => builder.tempdir(),
    }
    .unwrap()
    .keep();
    for side in ["native", "ares"] {
        fs::create_dir(root.join(side)).unwrap();
    }
    root
}

fn output_files(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                walk(&path, base, out);
            } else if path.extension().is_none_or(|extension| extension != "log") {
                out.push(
                    path.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn compare_help_run(
    runner: &crate::runner::OrcaRunner,
    case: &str,
    args: &[&str],
    input: Option<&Path>,
    prepare: impl Fn(&Path),
) {
    let root = case_root(case);
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    prepare(&native_dir);
    prepare(&ares_dir);
    let run_side = |bin: &Path, dir: &Path| {
        let mut command = Command::new(bin);
        command.current_dir(dir).args(args);
        if let Some(input) = input {
            command.arg(input);
        }
        crate::runner::native_command::output(&mut command)
    };
    let native = run_side(runner.bin(), &native_dir);
    let ares = run_side(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_dir);
    fs::write(root.join("native.stdout"), &native.stdout).unwrap();
    fs::write(root.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(root.join("native.stderr"), &native.stderr).unwrap();
    fs::write(root.join("ares.stderr"), &ares.stderr).unwrap();
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert!(!native.stdout.is_empty(), "{root:?}");
    assert!(!ares.stdout.is_empty(), "{root:?}");
    let native_files = output_files(&native_dir);
    assert_eq!(output_files(&ares_dir), native_files, "{root:?}");
    for relative in native_files {
        let read = |side: &str| fs::read(root.join(side).join(&relative)).unwrap();
        let (ares_bytes, native_bytes) = (read("ares"), read("native"));
        if relative.ends_with(".gcode") {
            let gcode = |bytes: &[u8], producer: &str| {
                normalize_generator(&String::from_utf8_lossy(bytes), producer)
            };
            assert_eq!(
                gcode(&ares_bytes, "Ares"),
                gcode(&native_bytes, "OrcaSlicer"),
                "{relative}: {root:?}"
            );
        } else if relative.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "{relative}: {root:?}"
            );
        } else {
            assert_eq!(ares_bytes, native_bytes, "{relative}: {root:?}");
        }
    }
}

#[test]
fn help_action_writes_success_report_like_native() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_help_run(&runner, "cwd", &["--help"], None, |_| {});
    compare_help_run(&runner, "short", &["-h"], None, |_| {});
    compare_help_run(
        &runner,
        "outputdir",
        &["--help", "--outputdir", "out"],
        None,
        |dir| fs::create_dir(dir.join("out")).unwrap(),
    );
    compare_help_run(
        &runner,
        "missing-outputdir",
        &["--help", "--outputdir", "out"],
        None,
        |_| {},
    );
}

#[test]
fn help_action_continues_with_slice_like_native() {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = input();
    compare_help_run(
        &runner,
        "slice",
        &["--help", "--slice", "1", "--outputdir", "out"],
        Some(&input),
        |dir| fs::create_dir(dir.join("out")).unwrap(),
    );
}
