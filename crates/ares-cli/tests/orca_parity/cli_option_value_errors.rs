//! Top-level CLI option value errors match Native's `read_cli` diagnostic,
//! print help to stdout, and create no artifacts.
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
    kind: &'a str,
    token: &'a str,
}

fn case_root(name: &str) -> PathBuf {
    let prefix = format!("cli-option-value-error-{name}-");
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
    let expected_stderr = format!(
        "{} for option --{}\n\nsetup params error\n",
        case.kind, case.token
    );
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
fn missing_and_invalid_option_values_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for case in [
        Case {
            name: "missing-slice",
            args: &["--slice"],
            kind: "Need values",
            token: "slice",
        },
        Case {
            name: "missing-layer-height",
            args: &["--layer-height"],
            kind: "Need values",
            token: "layer-height",
        },
        Case {
            name: "missing-nozzle-temperature",
            args: &["--slice", "0", "saved.3mf", "--nozzle-temperature"],
            kind: "Need values",
            token: "nozzle-temperature",
        },
        Case {
            name: "invalid-slice",
            args: &["--slice", "abc", "saved.3mf"],
            kind: "Invalid value",
            token: "slice",
        },
        Case {
            name: "invalid-layer-height",
            args: &["--layer-height", "bad", "--slice", "0", "saved.3mf"],
            kind: "Invalid value",
            token: "layer-height",
        },
        Case {
            name: "invalid-orient",
            args: &["--orient", "nonsense", "saved.3mf"],
            kind: "Invalid value",
            token: "orient",
        },
        Case {
            name: "invalid-boolean",
            args: &[
                "--enable-pressure-advance=treu",
                "--slice",
                "0",
                "saved.3mf",
            ],
            kind: "Invalid value",
            token: "enable-pressure-advance",
        },
        Case {
            name: "invalid-string",
            args: &[
                "--slice",
                "0",
                "--outputdir",
                "out",
                "--filament-type=\"PETG",
                "saved.3mf",
            ],
            kind: "Invalid value",
            token: "filament-type",
        },
        Case {
            name: "hyphen-after-slice",
            args: &["--slice", "--not-a-real-option", "saved.3mf"],
            kind: "Invalid value",
            token: "slice",
        },
        Case {
            name: "hyphen-after-layer-height",
            args: &[
                "--layer-height",
                "--not-a-real-option",
                "--slice",
                "0",
                "saved.3mf",
            ],
            kind: "Invalid value",
            token: "layer-height",
        },
        Case {
            name: "hyphen-after-orient",
            args: &["--orient", "--not-a-real-option", "saved.3mf"],
            kind: "Invalid value",
            token: "orient",
        },
    ] {
        compare_case(&runner, &case);
    }
}
