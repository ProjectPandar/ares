#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
};

use super::export_3mf_sliced::compare_sliced_archives;
use crate::{cli_retained_input::normalize_generator, native_wall_clock::result_comparison_bytes};

fn input() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/custom-gcode-overview/two-plates.3mf")
}

fn case_root(case: &str) -> PathBuf {
    let prefix = format!("cli-makerlab-{case}-");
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

    fn assert_same_archive(&self) {
        compare_sliced_archives(
            &self.dir("native").join("exported.3mf"),
            &self.dir("ares").join("exported.3mf"),
        );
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

    fn assert_makerlab_lines(&self, expected: &[&str]) {
        for side in ["native", "ares"] {
            let lines = self.metadata_lines(side);
            let makerlab: Vec<&str> = lines
                .iter()
                .map(String::as_str)
                .filter(|line| {
                    line.starts_with(r#"<metadata name="MakerLab"#)
                        || line.starts_with(r#"<metadata name="MakerLabVersion"#)
                })
                .collect();
            assert_eq!(makerlab, expected, "{side}: {lines:?}");
        }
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

fn export_case(runner: &crate::runner::OrcaRunner, case: &str, extra: &[&str]) -> Outcome {
    let mut args = vec![
        "--debug",
        "0",
        "--slice",
        "1",
        "--export-3mf",
        "exported.3mf",
    ];
    args.extend_from_slice(extra);
    compare(runner, case, &args)
}

#[test]
fn makerlab_omission_matches_native_archive() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = export_case(&runner, "omitted", &[]);
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        outcome.assert_same_archive();
        outcome.assert_makerlab_lines(&[]);
    }
}

#[test]
fn makerlab_name_only_matches_native_archive() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = export_case(&runner, "name-only", &["--makerlab-name=ProbeMaker"]);
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        outcome.assert_same_archive();
        outcome.assert_makerlab_lines(&[r#"<metadata name="MakerLab">ProbeMaker</metadata>"#]);
    }
}

#[test]
fn makerlab_name_and_version_match_native_archive() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = export_case(
            &runner,
            "both",
            &["--makerlab-name=ProbeMaker", "--makerlab-version=1.2.3"],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        outcome.assert_same_archive();
        outcome.assert_makerlab_lines(&[
            r#"<metadata name="MakerLab">ProbeMaker</metadata>"#,
            r#"<metadata name="MakerLabVersion">1.2.3</metadata>"#,
        ]);
    }
}

#[test]
fn makerlab_detached_operands_match_native_archive() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = export_case(
            &runner,
            "detached",
            &[
                "--makerlab-name",
                "ProbeMaker",
                "--makerlab-version",
                "1.2.3",
            ],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        outcome.assert_same_archive();
        outcome.assert_makerlab_lines(&[
            r#"<metadata name="MakerLab">ProbeMaker</metadata>"#,
            r#"<metadata name="MakerLabVersion">1.2.3</metadata>"#,
        ]);
    }
}

#[test]
fn makerlab_version_only_assigns_nothing_like_native() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = export_case(&runner, "version-only", &["--makerlab-version=1.2.3"]);
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        outcome.assert_same_archive();
        outcome.assert_makerlab_lines(&[]);
    }
}

#[test]
fn makerlab_escaping_is_two_stage_like_native() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = export_case(
            &runner,
            "escape",
            &["--makerlab-name=A & B", "--makerlab-version=<v1>"],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        outcome.assert_same_archive();
        outcome.assert_makerlab_lines(&[
            r#"<metadata name="MakerLab">A &amp;amp; B</metadata>"#,
            r#"<metadata name="MakerLabVersion">&amp;lt;v1&amp;gt;</metadata>"#,
        ]);
    }
}

#[test]
fn makerlab_repeated_name_last_wins_like_native() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = export_case(
            &runner,
            "repeated",
            &[
                "--makerlab-name=First",
                "--makerlab-name=Second",
                "--makerlab-version=1",
            ],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        outcome.assert_same_outcome();
        outcome.assert_same_archive();
        outcome.assert_makerlab_lines(&[
            r#"<metadata name="MakerLab">Second</metadata>"#,
            r#"<metadata name="MakerLabVersion">1</metadata>"#,
        ]);
    }
}

#[test]
fn makerlab_without_export_leaves_sliced_gcode_unchanged() {
    if let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() {
        let outcome = compare(
            &runner,
            "no-export",
            &[
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--makerlab-name=ProbeMaker",
                "--makerlab-version=1.2.3",
            ],
        );
        assert_eq!(outcome.native_status, Some(0), "{:?}", outcome.root);
        assert_eq!(
            outcome.ares_status, outcome.native_status,
            "{:?}",
            outcome.root
        );
        let read = |side: &str, producer| {
            normalize_generator(
                &fs::read_to_string(outcome.dir(side).join("out/plate_1.gcode")).unwrap(),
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
