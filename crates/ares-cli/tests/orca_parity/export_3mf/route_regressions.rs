//! Saved multi-plate `--slice 0` precheck, selected empty plate, OBJ source
//! offsets and OBJ sliced-export refusal regressions.
use std::fs;
use std::path::Path;

use super::super::{OrcaRunner, archive_members, compare_archive_members};
use super::plain_multi_support::{export, presets};
use crate::case_support::export_3mf_sliced::compare_sliced_archives;
use crate::native_wall_clock::result_comparison_bytes;
use crate::runner::repo_root;

pub(super) const OBJ: &str = "v 0 0 0\nv 10 0 0\nv 10 10 0\nv 0 10 0\nv 0 0 10\nv 10 0 10\nv 10 10 10\nv 0 10 10\nf 1 3 2\nf 1 4 3\nf 5 6 7\nf 5 7 8\nf 1 2 6\nf 1 6 5\nf 2 3 7\nf 2 7 6\nf 3 4 8\nf 3 8 7\nf 4 1 5\nf 4 5 8\n";

fn two() -> Vec<u8> {
    fs::read(repo_root().join("tests/parity/aligned-seam-rotated-object/rotated-two-cubes.3mf"))
        .unwrap()
}

fn compat_presets() -> (String, String) {
    let dir = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let settings = format!(
        "{};{}",
        dir.join("machine.json").display(),
        dir.join("process.json").display()
    );
    let filament = dir.join("filament.json").display().to_string();
    (settings, filament)
}

fn run(
    runner: &OrcaRunner,
    case: &str,
    args: &[&str],
    files: &[(&str, &[u8])],
) -> (
    std::process::Output,
    std::path::PathBuf,
    std::process::Output,
    std::path::PathBuf,
) {
    let root = runner.work_dir().join("route-regressions");
    let base = root.join(case);
    let argv: Vec<&str> = args
        .iter()
        .copied()
        .chain(["--export-3mf", "out.3mf"])
        .chain(files.iter().map(|(name, _)| *name))
        .collect();
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        files,
    );
    (native, native_dir, ares, ares_dir)
}

#[test]
fn saved_two_slice_zero_precheck_failures_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = compat_presets();
    let input = two();
    let files: &[(&str, &[u8])] = &[("two.3mf", &input)];
    let preset_args = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];
    let mut cases: Vec<(&str, Vec<&str>)> = vec![
        ("none", vec!["--slice", "0"]),
        ("outputdir", vec!["--slice", "0", "--outputdir", "od"]),
        ("minsave", vec!["--slice", "0", "--min-save"]),
        (
            "od-minsave",
            vec!["--slice", "0", "--outputdir", "od", "--min-save"],
        ),
    ];
    let mut preset = vec!["--slice", "0"];
    preset.extend(preset_args);
    cases.push(("preset", preset));
    for (label, args) in cases {
        let (native, native_dir, ares, ares_dir) =
            run(&runner, &format!("two-{label}"), &args, files);
        assert_eq!(
            native.status.code(),
            Some(206),
            "Native {label}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "Ares {label}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert!(!native_dir.join("out.3mf").exists());
        assert!(!ares_dir.join("out.3mf").exists());
        let native_result = native_dir.join("result.json");
        let ares_result = ares_dir.join("result.json");
        assert_eq!(
            ares_result.exists(),
            native_result.exists(),
            "result presence differs for {label}"
        );
        if native_result.exists() {
            assert_eq!(
                result_comparison_bytes(&fs::read(&ares_result).unwrap()),
                result_comparison_bytes(&fs::read(&native_result).unwrap()),
                "result.json differs for {label}"
            );
        }
    }
}

#[test]
fn saved_selected_empty_plate_maps_model_read_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = compat_presets();
    let input = two();
    let files: &[(&str, &[u8])] = &[("two.3mf", &input)];
    for (label, args) in [
        ("none", vec!["--slice", "2"]),
        ("minsave", vec!["--slice", "2", "--min-save"]),
        ("outputdir", vec!["--slice", "2", "--outputdir", "od"]),
        (
            "preset",
            vec![
                "--slice",
                "2",
                "--load-settings",
                settings.as_str(),
                "--load-filaments",
                filament.as_str(),
            ],
        ),
    ] {
        let (native, native_dir, ares, ares_dir) =
            run(&runner, &format!("two-slice2-{label}"), &args, files);
        assert_eq!(
            native.status.code(),
            Some(250),
            "Native {label}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "Ares {label}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert!(!native_dir.join("out.3mf").exists());
        assert!(!ares_dir.join("out.3mf").exists());
        let native_result = native_dir.join("result.json");
        let ares_result = ares_dir.join("result.json");
        assert_eq!(
            ares_result.exists(),
            native_result.exists(),
            "result presence differs for {label}"
        );
        if native_result.exists() {
            assert_eq!(
                result_comparison_bytes(&fs::read(&ares_result).unwrap()),
                result_comparison_bytes(&fs::read(&native_result).unwrap()),
                "result.json differs for {label}"
            );
        }
    }
}

#[test]
fn saved_multi_plate_single_selection_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (settings, filament) = compat_presets();
    let input = two();
    let files: &[(&str, &[u8])] = &[("two.3mf", &input)];
    for (label, args) in [
        ("minsave", vec!["--slice", "1", "--min-save"]),
        (
            "preset",
            vec![
                "--slice",
                "1",
                "--load-settings",
                settings.as_str(),
                "--load-filaments",
                filament.as_str(),
            ],
        ),
    ] {
        let (native, native_dir, ares, ares_dir) =
            run(&runner, &format!("two-slice1-{label}"), &args, files);
        assert!(
            native.status.success(),
            "Native {label}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert!(
            ares.status.success(),
            "Ares {label}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "result.json differs for {label}"
        );
        compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
    }
}

#[test]
fn obj_orientation_keeps_source_offset_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament) = presets(root);
    let obj = OBJ.as_bytes();
    let files: &[(&str, &[u8])] = &[("c.obj", obj)];
    for (label, args) in [
        (
            "orient",
            vec![
                "--load-settings",
                settings.as_str(),
                "--load-filaments",
                filament.as_str(),
                "--orient",
                "1",
            ],
        ),
        (
            "orient-arrange",
            vec![
                "--load-settings",
                settings.as_str(),
                "--load-filaments",
                filament.as_str(),
                "--orient",
                "1",
                "--arrange",
                "1",
            ],
        ),
    ] {
        let (native, native_dir, ares, ares_dir) =
            run(&runner, &format!("obj-{label}"), &args, files);
        assert!(
            native.status.success(),
            "Native {label}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        assert!(
            ares.status.success(),
            "Ares {label}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        compare_archive_members(
            &archive_members(&native_dir.join("out.3mf")),
            &archive_members(&ares_dir.join("out.3mf")),
            &ares_dir.join("out.3mf"),
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "result.json differs for {label}"
        );
    }
}

#[test]
fn obj_sliced_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let (settings, filament) = presets(root);
    let obj = OBJ.as_bytes();
    let files: &[(&str, &[u8])] = &[("c.obj", obj)];
    let args = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--slice",
        "1",
    ];
    let (native, native_dir, ares, ares_dir) = run(&runner, "obj-slice1", &args, files);
    assert!(
        native.status.success(),
        "Native OBJ slice: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert!(
        ares.status.success(),
        "Ares OBJ slice: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_sliced_archives(&native_dir.join("out.3mf"), &ares_dir.join("out.3mf"));
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for obj-slice1"
    );
}
