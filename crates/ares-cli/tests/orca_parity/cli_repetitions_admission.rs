//! Parity coverage for unconditional `--repetitions` parsing, `--export-settings -`
//! conflict precedence, positional-order (`252`) precedence, and runtime refusal
//! (`254` / `-2`) across direct CLI actions (`OrcaSlicer.cpp:1453-1467,1762-1766,4938-4960`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use crate::{OrcaRunner, artifacts, native_wall_clock::result_comparison_bytes, runner::repo_root};

const SAVED_3MF: &str = "tests/parity/export-stl-saved-project/saved.3mf";
const STL_BYTES: &[u8] = include_bytes!("../../../../tests/parity/irregular-tetrahedron.stl");

fn run_side(base: &Path, side: &str, bin: &Path, args: &[&str]) -> (Output, PathBuf) {
    let cwd = base.join(side);
    let tmp = cwd.join("tmp");
    let appdir = base.join(format!("{side}-app"));
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(cwd.join("out")).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&cwd)
            .env("TMPDIR", &tmp)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .arg("--debug")
            .arg("0")
            .arg("--outputdir")
            .arg("out")
            .args(args),
    );
    (output, cwd)
}

fn normalize(bytes: &[u8], cwd: &Path, base: &Path) -> String {
    String::from_utf8_lossy(bytes)
        .replace(&cwd.display().to_string(), "<cwd>")
        .replace(&base.display().to_string(), "<base>")
}

fn compare_case(
    case: &str,
    expected_code: i32,
    args: &[&str],
    prepare_cwd: impl Fn(&Path),
    extra_check: impl Fn(&Path, &Path),
) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let dir = tempfile::Builder::new()
        .prefix(&format!("cli-rep-admit-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let base = dir.path();
    let native_cwd = base.join("native");
    let ares_cwd = base.join("ares");
    fs::create_dir_all(&native_cwd).unwrap();
    fs::create_dir_all(&ares_cwd).unwrap();
    prepare_cwd(&native_cwd);
    prepare_cwd(&ares_cwd);

    let (native, native_dir) = run_side(base, "native", runner.bin(), args);
    assert_eq!(
        native.status.code(),
        Some(expected_code),
        "Native {case} stderr: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = run_side(base, "ares", Path::new(env!("CARGO_BIN_EXE_ares")), args);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares {case} exit code differed; stderr: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        normalize(&ares.stdout, &ares_dir, base),
        normalize(&native.stdout, &native_dir, base),
        "{case}: stdout mismatch"
    );
    assert_eq!(
        normalize(&ares.stderr, &ares_dir, base),
        normalize(&native.stderr, &native_dir, base),
        "{case}: stderr mismatch"
    );
    let native_rj = native_dir.join("out/result.json");
    let ares_rj = ares_dir.join("out/result.json");
    assert_eq!(
        ares_rj.exists(),
        native_rj.exists(),
        "{case}: result.json existence mismatch"
    );
    if native_rj.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(&ares_rj).unwrap()),
            result_comparison_bytes(&fs::read(&native_rj).unwrap()),
            "{case}: result.json mismatch"
        );
    }
    extra_check(&native_dir, &ares_dir);
}

fn write_saved(cwd: &Path) {
    fs::copy(repo_root().join(SAVED_3MF), cwd.join("saved.3mf")).unwrap();
}

fn write_stl(cwd: &Path) {
    fs::write(cwd.join("part.stl"), STL_BYTES).unwrap();
}

fn write_stl_and_saved(cwd: &Path) {
    write_stl(cwd);
    write_saved(cwd);
}

#[test]
fn info_repetitions_refuses_gt_one_and_skips_le_one() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    for (label, count, code) in [
        ("saved-rep2", "2", 254),
        ("saved-rep1", "1", 0),
        ("saved-rep0", "0", 0),
        ("saved-repneg", "-1", 0),
    ] {
        compare_case(
            &format!("info-{label}"),
            code,
            &["--info", "--repetitions", count, "saved.3mf"],
            write_saved,
            |_, _| {},
        );
    }
    for (label, count, code) in [("noinput-rep2", "2", 254), ("noinput-rep1", "1", 0)] {
        compare_case(
            &format!("info-{label}"),
            code,
            &["--info", "--repetitions", count],
            |_| {},
            |_, _| {},
        );
    }
}

#[test]
fn export_settings_repetitions_refuses_gt_one_and_skips_le_one() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    compare_case(
        "expset-saved-rep2",
        254,
        &[
            "--export-settings",
            "out/s.json",
            "--repetitions",
            "2",
            "saved.3mf",
        ],
        write_saved,
        |_, _| {},
    );
    compare_case(
        "expset-saved-rep1",
        0,
        &[
            "--export-settings",
            "out/s.json",
            "--repetitions",
            "1",
            "saved.3mf",
        ],
        write_saved,
        |native, ares| {
            assert_eq!(
                fs::read(ares.join("out/s.json")).unwrap(),
                fs::read(native.join("out/s.json")).unwrap(),
                "settings.json mismatch"
            );
        },
    );
    compare_case(
        "expset-stl-rep2",
        254,
        &[
            "--export-settings",
            "out/s.json",
            "--repetitions",
            "2",
            "part.stl",
        ],
        write_stl,
        |_, _| {},
    );
    compare_case(
        "expset-stl-rep1",
        0,
        &[
            "--export-settings",
            "out/s.json",
            "--repetitions",
            "1",
            "part.stl",
        ],
        write_stl,
        |native, ares| {
            assert_eq!(
                fs::read(ares.join("out/s.json")).unwrap(),
                fs::read(native.join("out/s.json")).unwrap(),
                "stl settings.json mismatch"
            );
        },
    );
}

#[test]
fn export_settings_stdout_rejects_any_repetitions_before_input_order() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    for (label, count) in [("rep2", "2"), ("rep1", "1")] {
        compare_case(
            &format!("expset-dash-{label}"),
            254,
            &[
                "--export-settings",
                "-",
                "--repetitions",
                count,
                "saved.3mf",
            ],
            write_saved,
            |_, _| {},
        );
    }
    compare_case(
        "expset-dash-order-rep2",
        254,
        &[
            "--export-settings",
            "-",
            "--repetitions",
            "2",
            "part.stl",
            "saved.3mf",
        ],
        write_stl_and_saved,
        |_, _| {},
    );
}

#[test]
fn export_stl_and_stls_repetitions_refuse_gt_one_and_skip_le_one() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    for (label, args, code) in [
        (
            "stl-rep2",
            &["--export-stl", "--repetitions", "2", "saved.3mf"][..],
            254,
        ),
        (
            "stl-rep1",
            &["--export-stl", "--repetitions", "1", "saved.3mf"][..],
            0,
        ),
        (
            "stls-rep2",
            &[
                "--export-stls",
                "out/stls",
                "--repetitions",
                "2",
                "saved.3mf",
            ][..],
            254,
        ),
        (
            "stls-rep1",
            &[
                "--export-stls",
                "out/stls",
                "--repetitions",
                "1",
                "saved.3mf",
            ][..],
            0,
        ),
    ] {
        compare_case(label, code, args, write_saved, |_, _| {});
    }
}

#[test]
fn inspect_strict_and_help_repetitions_match_native() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    for (label, args, code) in [
        (
            "mesh-rep2",
            &["--inspect-mesh", "--repetitions", "2", "saved.3mf"][..],
            254,
        ),
        (
            "mesh-rep1",
            &["--inspect-mesh", "--repetitions", "1", "saved.3mf"][..],
            0,
        ),
        (
            "strict-rep2",
            &["--strict", "--repetitions", "2", "saved.3mf"][..],
            254,
        ),
        (
            "strict-rep1",
            &["--strict", "--repetitions", "1", "saved.3mf"][..],
            0,
        ),
        ("help-rep2", &["--help", "--repetitions", "2"][..], 254),
    ] {
        compare_case(label, code, args, write_saved, |_, _| {});
    }
}

#[test]
fn positional_order_refusal_precedes_repetitions_across_actions() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    for (label, args) in [
        (
            "order-info",
            &["--info", "--repetitions", "2", "part.stl", "saved.3mf"][..],
        ),
        (
            "order-expstl",
            &[
                "--export-stl",
                "--repetitions",
                "2",
                "part.stl",
                "saved.3mf",
            ][..],
        ),
        (
            "order-expset",
            &[
                "--export-settings",
                "out/s.json",
                "--repetitions",
                "2",
                "part.stl",
                "saved.3mf",
            ][..],
        ),
        (
            "order-slice1",
            &[
                "--slice",
                "1",
                "--repetitions",
                "2",
                "part.stl",
                "saved.3mf",
            ][..],
        ),
    ] {
        compare_case(label, 252, args, write_stl_and_saved, |_, _| {});
    }
}
