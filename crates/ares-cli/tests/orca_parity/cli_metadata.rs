#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

use crate::{cli_retained_input::normalize_generator, native_wall_clock::result_comparison_bytes};

fn input() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/validation/allow-mix-temp/compatible.3mf")
}

fn case_root(case: &str) -> PathBuf {
    let prefix = format!("cli-metadata-{case}-");
    let builder = &mut tempfile::Builder::new();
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

fn run_within(bin: &Path, dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(bin)
        .current_dir(dir)
        .args(args)
        .arg(input())
        .output()
        .unwrap()
}

struct Outcome {
    root: PathBuf,
    native_status: Option<i32>,
    ares_status: Option<i32>,
    native_stdout: Vec<u8>,
    ares_stdout: Vec<u8>,
    native_stderr: Vec<u8>,
    ares_stderr: Vec<u8>,
}

impl Outcome {
    fn dir(&self, side: &str) -> PathBuf {
        self.root.join(side)
    }

    fn assert_same_outcome(&self) {
        assert_eq!(self.ares_status, self.native_status, "{:?}", self.root);
        assert_eq!(self.ares_stdout, self.native_stdout, "{:?}", self.root);
        assert_eq!(self.ares_stderr, self.native_stderr, "{:?}", self.root);
        let result = |side: &str| {
            result_comparison_bytes(&fs::read(self.dir(side).join("result.json")).unwrap())
        };
        assert_eq!(result("ares"), result("native"), "{:?}", self.root);
    }

    fn metadata_lines(&self, side: &str) -> Vec<String> {
        let bytes = fs::read(self.dir(side).join("exported.3mf")).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut model = String::new();
        archive
            .by_name("3D/3dmodel.model")
            .unwrap()
            .read_to_string(&mut model)
            .unwrap();
        model
            .lines()
            .map(str::trim)
            .filter(|line| line.starts_with("<metadata "))
            .map(ToOwned::to_owned)
            .collect()
    }
}

fn compare(runner: &crate::runner::OrcaRunner, case: &str, args: &[&str]) -> Outcome {
    let root = case_root(case);
    let native = run_within(runner.bin(), &root.join("native"), args);
    let ares = run_within(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root.join("ares"),
        args,
    );
    Outcome {
        root,
        native_status: native.status.code(),
        ares_status: ares.status.code(),
        native_stdout: native.stdout,
        ares_stdout: ares.stdout,
        native_stderr: native.stderr,
        ares_stderr: ares.stderr,
    }
}

#[test]
fn metadata_pairs_merge_into_sliced_export_model_metadata() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = compare(
            &runner,
            "merged",
            &[
                "--slice",
                "1",
                "--export-3mf",
                "exported.3mf",
                "--metadata-name",
                "Designer;Alpha",
                "--metadata-value",
                "Me;hello & <world>",
            ],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        for side in ["native", "ares"] {
            let lines = outcome.metadata_lines(side);
            assert_eq!(
                lines.first().map(String::as_str),
                Some(r#"<metadata name="Alpha">hello &amp;amp; &amp;lt;world&amp;gt;</metadata>"#),
                "{side}: {lines:?}"
            );
            assert!(
                lines
                    .iter()
                    .any(|line| line == r#"<metadata name="Designer">Me</metadata>"#),
                "{side}: {lines:?}"
            );
        }
    }
}

#[test]
fn metadata_duplicate_name_last_value_wins_in_sliced_export() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = compare(
            &runner,
            "duplicate",
            &[
                "--slice",
                "1",
                "--export-3mf",
                "exported.3mf",
                "--metadata-name",
                "Alpha;Alpha",
                "--metadata-value",
                "one;two",
            ],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        for side in ["native", "ares"] {
            let lines = outcome.metadata_lines(side);
            assert_eq!(
                lines
                    .iter()
                    .filter(|line| line.starts_with(r#"<metadata name="Alpha">"#))
                    .count(),
                1,
                "{side}: {lines:?}"
            );
            assert!(
                lines
                    .iter()
                    .any(|line| line == r#"<metadata name="Alpha">two</metadata>"#),
                "{side}: {lines:?}"
            );
        }
    }
}

#[test]
fn metadata_repeated_flags_append_in_order_in_sliced_export() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = compare(
            &runner,
            "repeated",
            &[
                "--slice",
                "1",
                "--export-3mf",
                "exported.3mf",
                "--metadata-name",
                "Alpha",
                "--metadata-name",
                "Beta",
                "--metadata-value",
                "one",
                "--metadata-value",
                "two",
            ],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        for side in ["native", "ares"] {
            let lines = outcome.metadata_lines(side);
            assert!(
                lines
                    .iter()
                    .any(|line| line == r#"<metadata name="Alpha">one</metadata>"#),
                "{side}: {lines:?}"
            );
            assert!(
                lines
                    .iter()
                    .any(|line| line == r#"<metadata name="Beta">two</metadata>"#),
                "{side}: {lines:?}"
            );
        }
    }
}

#[test]
fn metadata_size_mismatch_is_rejected_like_native() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = compare(
            &runner,
            "mismatch",
            &[
                "--slice",
                "0",
                "--outputdir",
                ".",
                "--metadata-name",
                "Alpha;Beta",
                "--metadata-value",
                "one",
            ],
        );
        assert_eq!(outcome.native_status, Some(254), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        for side in ["native", "ares"] {
            assert!(
                !outcome.dir(side).join("plate_1.gcode").exists(),
                "{}: {:?}",
                side,
                outcome.root
            );
        }
    }
}

#[test]
fn metadata_pairs_without_export_leave_sliced_gcode_unchanged() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = compare(
            &runner,
            "no-export",
            &[
                "--slice",
                "0",
                "--outputdir",
                ".",
                "--metadata-name",
                "Alpha",
                "--metadata-value",
                "one",
            ],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        let read = |side: &str, producer| {
            normalize_generator(
                &fs::read_to_string(outcome.dir(side).join("plate_1.gcode")).unwrap(),
                producer,
            )
        };
        assert_eq!(
            read("ares", "Ares"),
            read("native", "OrcaSlicer"),
            "{:?}",
            outcome.root
        );
    }
}

#[test]
fn omitted_metadata_leaves_sliced_export_model_metadata_unchanged() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = compare(
            &runner,
            "omitted",
            &["--slice", "1", "--export-3mf", "exported.3mf"],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        for side in ["native", "ares"] {
            let lines = outcome.metadata_lines(side);
            assert!(
                lines
                    .iter()
                    .any(|line| line == r#"<metadata name="Designer"></metadata>"#),
                "{side}: {lines:?}"
            );
            assert!(
                !lines
                    .iter()
                    .any(|line| line.starts_with(r#"<metadata name="Alpha">"#)),
                "{side}: {lines:?}"
            );
        }
    }
}
