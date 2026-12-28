//! Top-level unknown CLI options fail during setup with Native's `read_cli`
//! diagnostic, print help to stdout, and write no report or log files.
#![cfg(target_os = "linux")]

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use crate::runner::{OrcaRunner, repo_root};

const FIXTURE: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";

struct Case<'a> {
    name: &'a str,
    args: &'a [&'a str],
    token: &'a str,
}

fn case_root(name: &str) -> PathBuf {
    let prefix = format!("cli-unknown-option-{name}-");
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

fn files(dir: &Path) -> BTreeSet<String> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeSet<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, base, out);
            } else {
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
    let fixture = repo_root().join(FIXTURE);
    for side in ["native", "ares"] {
        fs::copy(&fixture, root.join(side).join("saved.3mf")).unwrap();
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
    fs::write(root.join("native.stdout"), &native.stdout).unwrap();
    fs::write(root.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(root.join("native.stderr"), &native.stderr).unwrap();
    fs::write(root.join("ares.stderr"), &ares.stderr).unwrap();
    assert_eq!(native.status.code(), Some(254), "Native: {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares: {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    let expected_stderr = format!("Invalid option --{}\n\nsetup params error\n", case.token);
    assert_eq!(
        native.stderr,
        expected_stderr.as_bytes(),
        "Native stderr: {root:?}"
    );
    assert_eq!(ares.stderr, native.stderr, "stderr: {root:?}");
    assert!(!native.stdout.is_empty(), "Native stdout: {root:?}");
    assert!(!ares.stdout.is_empty(), "Ares stdout: {root:?}");
    let native_files = files(&root.join("native"));
    assert_eq!(files(&root.join("ares")), native_files, "files: {root:?}");
    for relative in native_files {
        let read = |side: &str| fs::read(root.join(side).join(&relative)).unwrap();
        assert_eq!(read("ares"), read("native"), "{relative}: {root:?}");
    }
}

#[test]
fn unknown_long_options_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for case in [
        Case {
            name: "help-fff",
            args: &["--help-fff"],
            token: "help-fff",
        },
        Case {
            name: "help-sla",
            args: &["--help-sla"],
            token: "help-sla",
        },
        Case {
            name: "long-before-input",
            args: &["--not-a-real-option", "saved.3mf"],
            token: "not-a-real-option",
        },
        Case {
            name: "long-after-input",
            args: &["saved.3mf", "--not-a-real-option"],
            token: "not-a-real-option",
        },
        Case {
            name: "long-equals",
            args: &["--not-a-real-option=1", "saved.3mf"],
            token: "not-a-real-option",
        },
    ] {
        compare_case(&runner, &case);
    }
}

#[test]
fn native_transform_flags_are_unknown_options() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for case in [
        Case {
            name: "cut",
            args: &["--cut", "5", "saved.3mf"],
            token: "cut",
        },
        Case {
            name: "cut-x",
            args: &["--cut-x", "5", "saved.3mf"],
            token: "cut-x",
        },
        Case {
            name: "cut-y",
            args: &["--cut-y", "5", "saved.3mf"],
            token: "cut-y",
        },
        Case {
            name: "cut-grid",
            args: &["--cut-grid", "20", "saved.3mf"],
            token: "cut-grid",
        },
        Case {
            name: "align-xy",
            args: &["--align-xy", "100,100", "saved.3mf"],
            token: "align-xy",
        },
        Case {
            name: "copy",
            args: &["--copy", "2", "saved.3mf"],
            token: "copy",
        },
        Case {
            name: "scale-to-fit",
            args: &["--scale-to-fit", "100", "100", "100", "saved.3mf"],
            token: "scale-to-fit",
        },
        Case {
            name: "export-obj",
            args: &["--export-obj", "saved.3mf"],
            token: "export-obj",
        },
        Case {
            name: "export-amf",
            args: &["--export-amf", "saved.3mf"],
            token: "export-amf",
        },
    ] {
        compare_case(&runner, &case);
    }
}

#[test]
fn unknown_short_options_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for case in [
        Case {
            name: "short-before-input",
            args: &["-Z", "saved.3mf"],
            token: "Z",
        },
        Case {
            name: "short-after-input",
            args: &["saved.3mf", "-Z"],
            token: "Z",
        },
    ] {
        compare_case(&runner, &case);
    }
}
