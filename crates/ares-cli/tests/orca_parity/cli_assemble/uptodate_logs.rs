use std::{fs, path::Path};

use super::route_harness::{
    assert_equal_outputs, parity_fixture, preset_paths, run_ares, run_native,
};
use crate::runner::OrcaRunner;

const VARIANT_PRINTER_LOG: &str =
    "operator():3100, can not get printer_extruder_variant or printer_extruder_id from new config";
const VARIANT_PRINT_LOG: &str =
    "operator():3100, can not get print_extruder_variant or print_extruder_id from new config";

fn pair_dirs(name: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-uptodate-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn write_pair(n: &Path, a: &Path, rel: &str, bytes: &[u8]) {
    for root in [n, a] {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }
}

fn assert_case(
    runner: &OrcaRunner,
    label: &str,
    inputs: &[(&str, &[u8])],
    args: &[&str],
    expect_variant_logs: bool,
) {
    let (_tmp, n, a) = pair_dirs(label);
    for &(rel, bytes) in inputs {
        write_pair(&n, &a, rel, bytes);
    }
    let native = run_native(runner, &n, args);
    let ares = run_ares(&a, None, args);
    assert_equal_outputs(label, &native, &ares);
    assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log");
    assert_eq!(
        native.log_lines.iter().any(|l| l == VARIANT_PRINTER_LOG),
        expect_variant_logs,
        "{label}: expected printer :3100 log={expect_variant_logs}, got {:?}",
        native.log_lines
    );
    assert_eq!(
        native.log_lines.iter().any(|l| l == VARIANT_PRINT_LOG),
        expect_variant_logs,
        "{label}: expected print :3100 log={expect_variant_logs}, got {:?}",
        native.log_lines
    );
}

#[test]
fn assemble_uptodate_variant_logs_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved1p = fs::read(parity_fixture("export-stl-saved-project/saved.3mf")).unwrap();
    let saved2p = fs::read(parity_fixture("custom-gcode-overview/two-plates.3mf")).unwrap();
    let plain = fs::read(parity_fixture("export-stl-plain-raw/plain.3mf")).unwrap();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();
    let (settings, filament) = preset_paths();

    for (tag, bytes) in [("saved1p", &saved1p), ("saved2p", &saved2p)] {
        for (act, flags) in [
            ("s0", &["--assemble", "--uptodate", "--slice", "0"][..]),
            ("info", &["--assemble", "--uptodate", "--info"][..]),
        ] {
            let mut args = flags.to_vec();
            args.push("in/project.3mf");
            assert_case(
                &runner,
                &format!("{tag}-{act}"),
                &[("in/project.3mf", bytes)],
                &args,
                true,
            );
        }
    }

    for (tag, rel, bytes) in [
        ("1stl", "in/cube.stl", &cube),
        ("plain3mf", "in/plain.3mf", &plain),
    ] {
        for (act, flags) in [
            ("s0", &["--assemble", "--uptodate", "--slice", "0"][..]),
            ("s1", &["--assemble", "--uptodate", "--slice", "1"][..]),
            ("info", &["--assemble", "--uptodate", "--info"][..]),
        ] {
            let mut args = flags.to_vec();
            args.push(rel);
            assert_case(
                &runner,
                &format!("{tag}-{act}"),
                &[(rel, bytes)],
                &args,
                true,
            );
        }
    }

    assert_case(
        &runner,
        "1stl-with-presets-s0",
        &[("in/cube.stl", &cube)],
        &[
            "--assemble",
            "--uptodate",
            "--slice",
            "0",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "in/cube.stl",
        ],
        false,
    );
}

#[test]
fn assemble_uptodate_saved_plus_stl_refreshes_and_logs_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved1p = fs::read(parity_fixture("export-stl-saved-project/saved.3mf")).unwrap();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();

    for slice_arg in ["0", "1"] {
        assert_case(
            &runner,
            &format!("saved1p-plus-stl-s{slice_arg}"),
            &[("in/saved.3mf", &saved1p), ("in/a.stl", &cube)],
            &[
                "--assemble",
                "--uptodate",
                "--slice",
                slice_arg,
                "in/saved.3mf",
                "in/a.stl",
            ],
            true,
        );
    }
}

#[test]
fn assemble_bed_reduction_and_clone_conflict_logs_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved1p = fs::read(parity_fixture("export-stl-saved-project/saved.3mf")).unwrap();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();
    let (settings, filament) = preset_paths();
    let expected_bed_log = "old printable size {220, 220, 250} is larger than new printable size {180, 180, 180}, the object size should be limited";

    for (act, extra) in [
        ("s0", &["--slice", "0"][..]),
        ("s1", &["--slice", "1"][..]),
        ("info", &["--info"][..]),
    ] {
        let label = format!("bed-reduction-{act}");
        let (_tmp, n, a) = pair_dirs(&label);
        write_pair(&n, &a, "in/saved.3mf", &saved1p);
        let mut args = vec![
            "--assemble",
            "--uptodate",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        args.extend_from_slice(extra);
        args.push("in/saved.3mf");
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_equal_outputs(&label, &native, &ares);
        assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log");
        assert!(
            ares.log_lines.iter().any(|l| l == expected_bed_log),
            "{label}: missing bed reduction log in {:?}",
            ares.log_lines
        );
    }

    let label = "clone-objects-conflict";
    let (_tmp, n, a) = pair_dirs(label);
    write_pair(&n, &a, "in/a.stl", &cube);
    let args = [
        "--assemble",
        "--clone-objects",
        "2",
        "--load-filaments",
        filament.as_str(),
        "--slice",
        "0",
        "in/a.stl",
    ];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(254));
    assert_equal_outputs(label, &native, &ares);
    assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log");
    assert_eq!(
        ares.log_lines,
        vec!["Invalid params: can not set assemble and clone_objects together."],
        "{label}: expected clone conflict log"
    );
}

#[test]
fn assemble_uptodate_keeps_ard0123_loaded_filament_refusal() {
    let (_tmp, _n, a) = pair_dirs("ard0123-loaded-filaments");
    let project = fs::read(parity_fixture("bbl-layer-object-labels/two-object.3mf")).unwrap();
    let (_, filament) = preset_paths();
    let four_filaments = format!("{filament};{filament};{filament};{filament}");
    let path = a.join("in/two-object.3mf");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, &project).unwrap();

    let ares = run_ares(
        &a,
        None,
        &[
            "--assemble",
            "--uptodate",
            "--slice",
            "1",
            "--load-filaments",
            four_filaments.as_str(),
            "in/two-object.3mf",
        ],
    );
    assert_eq!(ares.code, Some(1), "ARD-0123 typed refusal exit code");
    assert!(
        ares.stderr.contains("4 slots") && ares.stderr.contains("embeds 2"),
        "ARD-0123 typed refusal stderr: {}",
        ares.stderr
    );
    assert!(!ares.files.contains_key("plate_1.gcode"));
}
