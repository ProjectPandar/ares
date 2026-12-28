//! Top-level CLI flags for slicedata, mix-temperature allowance, assembly and
//! `--export-stl` with `--slice`, plus the mapped `slice` subcommand route.
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::{
    cli_retained_input::normalize_generator,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

pub(super) const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
pub(super) const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";

pub(super) struct Case<'a> {
    pub(super) name: &'a str,
    pub(super) fixture: &'a str,
    pub(super) args: &'a [&'a str],
    pub(super) ares_prefix: &'a [&'a str],
    pub(super) exit: i32,
    pub(super) stderr: bool,
    pub(super) prepare: &'a [&'a str],
}

fn case_root(name: &str) -> PathBuf {
    let prefix = format!("cli-top-level-slice-actions-{name}-");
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

fn save_project(runner: &OrcaRunner, root: &Path, fixture: &str) -> Vec<u8> {
    let source = root.join("source");
    fs::create_dir(&source).unwrap();
    let status = crate::runner::native_command::output(
        Command::new(runner.bin())
            .current_dir(&source)
            .args(["--debug", "0", "--export-3mf", "saved.3mf"])
            .arg(repo_root().join(fixture)),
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

pub(super) fn compare_case(runner: &OrcaRunner, case: &Case) {
    let root = case_root(case.name);
    let saved = save_project(runner, &root, case.fixture);
    run_compare(runner, case, root, Some(&saved));
}

pub(super) fn compare_saved_case(runner: &OrcaRunner, case: &Case, saved: &[u8]) {
    let root = case_root(case.name);
    run_compare(runner, case, root, Some(saved));
}

pub(super) fn compare_direct_case(runner: &OrcaRunner, case: &Case) {
    let root = case_root(case.name);
    run_compare(runner, case, root, None);
}

fn run_compare(runner: &OrcaRunner, case: &Case, root: PathBuf, saved: Option<&[u8]>) {
    for side in ["native", "ares"] {
        let cwd = root.join(side);
        for dir in case.prepare {
            fs::create_dir_all(cwd.join(dir)).unwrap();
        }
        match saved {
            Some(bytes) => fs::write(cwd.join("saved.3mf"), bytes).unwrap(),
            None => {
                fs::copy(repo_root().join(case.fixture), cwd.join("saved.3mf")).unwrap();
            }
        }
    }
    let run = |bin: &Path, side: &str, prefix: &[&str]| {
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(root.join(side))
                .args(prefix)
                .args(case.args),
        );
        fs::write(root.join(format!("{side}.stdout")), &output.stdout).unwrap();
        fs::write(root.join(format!("{side}.stderr")), &output.stderr).unwrap();
        output
    };
    let native = run(runner.bin(), "native", &[]);
    let ares = run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        "ares",
        case.ares_prefix,
    );
    assert_eq!(native.status.code(), Some(case.exit), "Native: {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares: {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    if case.stderr {
        assert_eq!(ares.stderr, native.stderr, "stderr: {root:?}");
    }
    let native_files = files(&root.join("native"));
    assert_eq!(files(&root.join("ares")), native_files, "files: {root:?}");
    for relative in native_files {
        let read = |side: &str| fs::read(root.join(side).join(&relative)).unwrap();
        let (ares_bytes, native_bytes) = (read("ares"), read("native"));
        if relative.ends_with(".gcode") {
            let normalize = |bytes: &[u8], producer: &str| {
                normalize_generator(&String::from_utf8_lossy(bytes), producer)
            };
            assert_eq!(
                normalize(&ares_bytes, "Ares"),
                normalize(&native_bytes, "OrcaSlicer"),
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
fn top_level_slicedata_flags_and_mix_temperature_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for case in [
        Case {
            name: "export-slicedata-failure",
            fixture: MK4,
            args: &[
                "--export-slicedata",
                "out/cache",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            ares_prefix: &[],
            exit: 203,
            stderr: true,
            prepare: &[],
        },
        Case {
            name: "allow-mix-temp",
            fixture: MK4,
            args: &[
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--allow-mix-temp",
                "saved.3mf",
            ],
            ares_prefix: &[],
            exit: 0,
            stderr: true,
            prepare: &[],
        },
        Case {
            name: "load-slicedata-missing",
            fixture: X1C,
            args: &[
                "--load-slicedata",
                "census-cache",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ],
            ares_prefix: &[],
            exit: 0,
            stderr: true,
            prepare: &[],
        },
    ] {
        compare_case(&runner, &case);
    }
}

#[test]
fn saved_project_assembly_flags_admit_and_report_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let assemble = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--assemble",
        "saved.3mf",
    ];
    let list = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--load-assemble-list",
        "census.json",
        "saved.3mf",
    ];
    for (name, args, exit, prepare) in [
        ("assemble", &assemble[..], 206, &[][..]),
        ("assemble-out", &assemble[..], 206, &["out"][..]),
        ("load-assemble-list", &list[..], 254, &[][..]),
        ("load-assemble-list-out", &list[..], 254, &["out"][..]),
    ] {
        compare_case(
            &runner,
            &Case {
                name,
                fixture: MK4,
                args,
                ares_prefix: &[],
                exit,
                stderr: false,
                prepare,
            },
        );
    }
}

#[test]
fn export_stl_with_slice_runs_both_actions_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for mapped in [false, true] {
        let prefix: &[&str] = if mapped { &["slice"] } else { &[] };
        let suffix = if mapped { "-subcommand" } else { "" };
        let name = format!("export-slicedata-stl{suffix}");
        compare_case(
            &runner,
            &Case {
                name: &name,
                fixture: MK4,
                args: &[
                    "--export-slicedata",
                    "out/cache",
                    "--slice",
                    "1",
                    "--outputdir",
                    "out",
                    "--export-stl",
                    "saved.3mf",
                ],
                ares_prefix: prefix,
                exit: 203,
                stderr: true,
                prepare: &[],
            },
        );
        let name = format!("load-slicedata-stl{suffix}");
        compare_case(
            &runner,
            &Case {
                name: &name,
                fixture: X1C,
                args: &[
                    "--load-slicedata",
                    "census-cache",
                    "--slice",
                    "1",
                    "--outputdir",
                    "out",
                    "--export-stl",
                    "saved.3mf",
                ],
                ares_prefix: prefix,
                exit: 0,
                stderr: true,
                prepare: &[],
            },
        );
    }
}

#[test]
fn export_stl_and_slice_ordering_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (name, args, prefix) in [
        (
            "export-before-slice-top",
            &[
                "--export-stl",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
            &[][..],
        ),
        (
            "slice-before-export-top",
            &[
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-stl",
                "saved.3mf",
            ][..],
            &[][..],
        ),
        (
            "export-before-slice-subcommand",
            &[
                "--export-stl",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "saved.3mf",
            ][..],
            &["slice"][..],
        ),
        (
            "slice-before-export-subcommand",
            &[
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-stl",
                "saved.3mf",
            ][..],
            &["slice"][..],
        ),
    ] {
        compare_case(
            &runner,
            &Case {
                name,
                fixture: X1C,
                args,
                ares_prefix: prefix,
                exit: 0,
                stderr: true,
                prepare: &[],
            },
        );
    }
}
