#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::process::Output;
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::native_wall_clock::result_comparison_bytes;

struct Row<'a> {
    label: &'a str,
    source: &'a str,
    presets: bool,
    extra: &'a [&'a str],
    outputdir: &'a str,
    expect_output: bool,
}

fn repo_path(relative: &str) -> PathBuf {
    crate::runner::repo_root().join(relative)
}

fn inventory(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap())
            .collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path();
            let relative = path.strip_prefix(root).unwrap();
            let name = relative.to_string_lossy().replace('\\', "/");
            if entry.file_type().unwrap().is_dir() {
                out.push(format!("{name}/"));
                walk(root, &path, out);
            } else {
                out.push(name);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

fn run_engine(executable: &Path, row: &Row<'_>, base: &Path) -> (Output, PathBuf) {
    let cwd = base.join("cwd");
    let appdir = crate::orca_job_appdir::job_appdir(base.join("appdir"));
    let tmpdir = base.join("tmp");
    for dir in [&cwd, &appdir, &tmpdir] {
        fs::create_dir_all(dir).unwrap();
    }
    let source = repo_path(row.source);
    let input = cwd.join(source.file_name().unwrap());
    fs::copy(&source, &input).unwrap();
    let mut argv: Vec<OsString> = Vec::new();
    if row.presets {
        let settings = format!(
            "{};{}",
            repo_path("tests/parity/arachne/machine.json").display(),
            repo_path("tests/parity/arachne/process.json").display()
        );
        argv.extend([
            "--load-settings".into(),
            settings.into(),
            "--load-filaments".into(),
            repo_path("tests/parity/arachne/filament.json").into_os_string(),
        ]);
    }
    argv.extend(
        ["--debug", "1", "--slice", "1", "--outputdir", row.outputdir]
            .into_iter()
            .map(OsString::from),
    );
    argv.extend(row.extra.iter().map(|arg| (*arg).into()));
    argv.push(input.file_name().unwrap().into());
    let output = Command::new(executable)
        .current_dir(&cwd)
        .env("ORCA_JOB_APPDIR", &appdir)
        .env("ORCA_250_JOB_APPDIR", &appdir)
        .args(argv)
        .output()
        .unwrap();
    (output, cwd)
}

fn compare_row(native_bin: &Path, row: &Row<'_>) {
    let native_base = tempfile::tempdir().unwrap();
    let ares_base = tempfile::tempdir().unwrap();
    let (native, native_cwd) = run_engine(native_bin, row, native_base.path());
    let (ares, ares_cwd) = run_engine(Path::new(env!("CARGO_BIN_EXE_ares")), row, ares_base.path());
    let context = format!("{} outputdir={}", row.label, row.outputdir);
    assert_eq!(native.status.code(), Some(156), "{context}");
    assert_eq!(ares.status.code(), native.status.code(), "{context}");
    assert_eq!(ares.stdout, native.stdout, "{context} stdout");
    assert_eq!(ares.stderr, native.stderr, "{context} stderr");
    let native_inventory = inventory(&native_cwd);
    let ares_inventory = inventory(&ares_cwd);
    assert_eq!(ares_inventory, native_inventory, "{context} inventory");
    let output_prefix = format!("{}/", row.outputdir);
    let has_output = |files: &[String]| files.iter().any(|name| name.starts_with(&output_prefix));
    assert_eq!(has_output(&ares_inventory), row.expect_output, "{context}");
    for name in &native_inventory {
        let native_path = native_cwd.join(name);
        let ares_path = ares_cwd.join(name);
        if name.ends_with('/') {
            assert!(ares_path.is_dir(), "{context} {name}");
            continue;
        }
        let native_bytes = fs::read(&native_path).unwrap();
        let ares_bytes = fs::read(&ares_path).unwrap();
        if name.ends_with("/result.json") || name == "result.json" {
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "{context} {name}"
            );
        } else {
            assert_eq!(ares_bytes, native_bytes, "{context} {name}");
        }
    }
}

#[test]
fn export_error_missing_output_parent_matches_native() {
    let Some(native) = crate::native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    for (outputdir, expect_output) in [("new", true), ("a/b", false)] {
        compare_row(
            &native,
            &Row {
                label: "label-error",
                source: "tests/parity/sequential-incoming-tool-prime/two-boxes.3mf",
                presets: false,
                extra: &["--support-object-skip-flush=1"],
                outputdir,
                expect_output,
            },
        );
    }
}

#[test]
fn process_errors_missing_output_parent_leave_no_directory() {
    let Some(native) = crate::native_environment::binary("ARES_ORCA_BIN") else {
        return;
    };
    for (label, source, presets) in [
        (
            "prime-tower-exclusion",
            "tests/parity/type1-generated-footprint/explicit-west-low.3mf",
            false,
        ),
        (
            "no-layers",
            "tests/parity/inspect-paint-tiny/tiny-cube.stl",
            true,
        ),
    ] {
        for outputdir in ["new", "a/b"] {
            compare_row(
                &native,
                &Row {
                    label,
                    source,
                    presets,
                    extra: &[],
                    outputdir,
                    expect_output: false,
                },
            );
        }
    }
}
