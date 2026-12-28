//! `--info` combined with export actions prints model info and lets the
//! export action own output files, result reporting, and exit status.
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::export_3mf::{archive_members, compare_archive_members};
use crate::{
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";

struct Case<'a> {
    name: &'a str,
    args: &'a [&'a str],
    exit: i32,
    prepare: &'a [&'a str],
}

fn case_root(name: &str) -> PathBuf {
    let prefix = format!("cli-info-export-combinations-{name}-");
    let mut builder = tempfile::Builder::new();
    builder.prefix(&prefix);
    let root = match std::env::var_os("ARES_PARITY_ARTIFACT_ROOT") {
        Some(dir) => builder.tempdir_in(dir),
        None => builder.tempdir(),
    }
    .unwrap()
    .keep();
    for side in ["native", "ares"] {
        fs::create_dir(root.join(side)).unwrap();
    }
    root
}

fn save_project(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let source = root.join("source");
    fs::create_dir(&source).unwrap();
    let status = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&source)
            .args(["--debug", "0", "--export-3mf", "saved.3mf"])
            .arg(repo_root().join(X1C)),
    )
    .status;
    assert!(status.success(), "Native resave failed at {root:?}");
    fs::read(source.join("saved.3mf")).unwrap()
}

fn files(dir: &Path) -> BTreeSet<String> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeSet<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, base, out);
            } else if !path.extension().is_some_and(|ext| ext == "log") {
                out.insert(
                    path.strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    let mut out = BTreeSet::new();
    walk(dir, dir, &mut out);
    out
}

fn compare_case(runner: &OrcaRunner, case: &Case) {
    let root = case_root(case.name);
    let saved = save_project(runner, &root);
    for side in ["native", "ares"] {
        let cwd = root.join(side);
        for dir in case.prepare {
            fs::create_dir_all(cwd.join(dir)).unwrap();
        }
        fs::write(cwd.join("saved.3mf"), &saved).unwrap();
    }
    let run = |bin: &Path, side: &str| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(root.join(side))
                .args(case.args),
        )
    };
    let native = run(runner.bin(), "native");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(native.status.code(), Some(case.exit), "Native: {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares: {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "stdout: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr: {root:?}");
    let native_files = files(&root.join("native"));
    assert_eq!(files(&root.join("ares")), native_files, "files: {root:?}");
    for relative in native_files {
        let read = |side: &str| fs::read(root.join(side).join(&relative)).unwrap();
        let (ares_bytes, native_bytes) = (read("ares"), read("native"));
        if relative.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&ares_bytes),
                result_comparison_bytes(&native_bytes),
                "{relative}: {root:?}"
            );
        } else if relative != "saved.3mf" && relative.ends_with(".3mf") {
            let native_members = archive_members(&root.join("native").join(&relative));
            let ares_members = archive_members(&root.join("ares").join(&relative));
            compare_archive_members(
                &native_members,
                &ares_members,
                &root.join("ares").join(&relative),
            );
        } else {
            assert_eq!(ares_bytes, native_bytes, "{relative}: {root:?}");
        }
    }
}

#[test]
fn info_with_export_3mf_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for case in [
        Case {
            name: "info-export-out",
            args: &[
                "--info",
                "--export-3mf",
                "x.3mf",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            exit: 0,
            prepare: &["out"],
        },
        Case {
            name: "export-info-out",
            args: &[
                "--export-3mf",
                "x.3mf",
                "--info",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            exit: 0,
            prepare: &["out"],
        },
        Case {
            name: "info-export-cwd",
            args: &["--info", "--export-3mf", "x.3mf", "saved.3mf"],
            exit: 0,
            prepare: &[],
        },
        Case {
            name: "info-export-missing-output",
            args: &[
                "--info",
                "--export-3mf",
                "x.3mf",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            exit: 243,
            prepare: &[],
        },
    ] {
        compare_case(&runner, &case);
    }
}

#[test]
fn info_with_export_stl_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_case(
        &runner,
        &Case {
            name: "info-export-stl",
            args: &["--info", "--export-stl", "--outputdir", "out", "saved.3mf"],
            exit: 0,
            prepare: &["out"],
        },
    );
}

#[test]
fn info_with_export_settings_file_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_case(
        &runner,
        &Case {
            name: "info-export-settings-file",
            args: &[
                "--info",
                "--export-settings",
                "settings.json",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            exit: 0,
            prepare: &["out"],
        },
    );
}

#[test]
fn info_with_export_settings_stdout_conflict_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_case(
        &runner,
        &Case {
            name: "info-export-settings-stdout-conflict",
            args: &[
                "--info",
                "--export-settings",
                "-",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            exit: 254,
            prepare: &["out"],
        },
    );
}
