//! Foreign non-BBL `Metadata/project_settings.config` with sliced 3MF export.
use std::{fs, path::Path};

use md5::{Digest, Md5};

use super::super::{OrcaRunner, archive_members, compare_archive_members};
use super::plain_multi_support::export;
use crate::{
    load_settings_cli::banner_normalized, native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const FIXTURES: [&str; 6] = [
    "other-empty.3mf",
    "other-nonempty.3mf",
    "other-unknown-project-config.3mf",
    "prusa-empty.3mf",
    "prusa-nonempty.3mf",
    "malformed-project-config.3mf",
];

#[test]
fn foreign_project_settings_sliced_export_matches_native() {
    run_cases(&[]);
}

#[test]
fn foreign_project_settings_sliced_export_arrange_min_save_matches_native() {
    run_cases(&["--arrange", "1", "--min-save"]);
}

#[test]
fn foreign_project_settings_with_stl_sliced_export_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for extra in [&[][..], &["--arrange", "1", "--min-save"][..]] {
        check(
            &runner,
            "other-empty.3mf",
            Some("stl-export-orient/fresh.stl"),
            extra,
        );
    }
}

fn run_cases(extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for fixture in FIXTURES {
        check(&runner, fixture, None, extra);
    }
}

fn check(runner: &OrcaRunner, fixture: &str, stl: Option<&str>, extra: &[&str]) {
    let root = runner.work_dir().join("plain-slice-foreign");
    let fixture_dir = repo_root().join("tests/parity/three-mf-geometry-import");
    let presets = repo_root().join("tests/parity/arachne");
    let settings = format!(
        "{};{}",
        presets.join("machine.json").display(),
        presets.join("process.json").display()
    );
    let filament = presets.join("filament.json").display().to_string();
    let input = fs::read(fixture_dir.join(fixture)).unwrap();
    let stl_bytes = stl.map(|path| fs::read(repo_root().join("tests/parity").join(path)).unwrap());
    let mut argv = vec![
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
        "--slice",
        "0",
    ];
    argv.extend(extra);
    argv.push("--export-3mf");
    argv.push("out.3mf");
    argv.push("input.3mf");
    if stl_bytes.is_some() {
        argv.push("input.stl");
    }
    let mut files: Vec<(&str, &[u8])> = vec![("input.3mf", input.as_slice())];
    if let Some(bytes) = stl_bytes.as_deref() {
        files.push(("input.stl", bytes));
    }
    let label = format!(
        "{fixture}-{}-{}",
        if stl.is_some() { "stl" } else { "3mf" },
        if extra.is_empty() {
            "auto"
        } else {
            "arrange-min"
        }
    );
    let base = root.join(label);
    let (native, native_dir) = export(&base, "native", runner.bin(), &argv, &files);
    assert!(
        native.status.success(),
        "Native {fixture}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let (ares, ares_dir) = export(
        &base,
        "ares",
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &argv,
        &files,
    );
    assert_eq!(
        ares.status.code(),
        Some(0),
        "Ares {fixture}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
        "result.json differs for {fixture}"
    );
    let native_archive = native_dir.join("out.3mf");
    let ares_archive = ares_dir.join("out.3mf");
    compare_archive_members(
        &normalized_archive(&native_archive),
        &normalized_archive(&ares_archive),
        &ares_archive,
    );
}

fn normalized_archive(path: &Path) -> Vec<(String, Vec<u8>)> {
    let mut members = archive_members(path);
    let gcode = members
        .iter()
        .find(|(name, _)| name.ends_with(".gcode"))
        .map(|(_, bytes)| banner_normalized(bytes))
        .unwrap();
    let digest = format!("{:X}", Md5::digest(&gcode)).into_bytes();
    for (name, bytes) in &mut members {
        if name.ends_with(".gcode") {
            *bytes = gcode.clone();
        } else if name.ends_with(".gcode.md5") {
            *bytes = digest.clone();
        }
    }
    members
}

#[test]
fn foreign_project_settings_unsliced_export_matches_native() {
    run_unsliced_cases(&[]);
}

#[test]
fn foreign_project_settings_unsliced_export_arrange_min_save_matches_native() {
    run_unsliced_cases(&["--arrange", "1", "--min-save"]);
}

fn run_unsliced_cases(extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("plain-unsliced-foreign");
    let fixture_dir = repo_root().join("tests/parity/three-mf-geometry-import");
    let presets = repo_root().join("tests/parity/cli-explicit-machine-limits");
    let settings = format!(
        "{};{}",
        presets.join("machine.json").display(),
        presets.join("process.json").display()
    );
    let filament = presets.join("filament.json").display().to_string();
    for fixture in FIXTURES {
        let input = fs::read(fixture_dir.join(fixture)).unwrap();
        let mut argv = vec![
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        argv.extend(extra);
        argv.extend(["--export-3mf", "out.3mf", "input.3mf"]);
        let label = format!(
            "{fixture}-{}",
            if extra.is_empty() {
                "auto"
            } else {
                "arrange-min"
            }
        );
        let base = root.join(label);
        let files: &[(&str, &[u8])] = &[("input.3mf", input.as_slice())];
        let (native, native_dir) = export(&base, "native", runner.bin(), &argv, files);
        assert!(
            native.status.success(),
            "Native {fixture}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        let (ares, ares_dir) = export(
            &base,
            "ares",
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &argv,
            files,
        );
        assert_eq!(
            ares.status.code(),
            Some(0),
            "Ares {fixture}: {}",
            String::from_utf8_lossy(&ares.stderr)
        );
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_dir.join("result.json")).unwrap()),
            result_comparison_bytes(&fs::read(native_dir.join("result.json")).unwrap()),
            "result.json differs for {fixture}"
        );
        compare_archive_members(
            &archive_members(&native_dir.join("out.3mf")),
            &archive_members(&ares_dir.join("out.3mf")),
            &ares_dir.join("out.3mf"),
        );
    }
}
