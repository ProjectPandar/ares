//! `Config.cpp:886-929,1049-1052`, `Config.hpp:564-566`, `Preset.cpp:1935`,
//! `OrcaSlicer.cpp:1992,2228`: `filament_retract_lift_enforce` and
//! `filament_z_hop_types` empty-vector, user-inheritance substitution,
//! `--info` warning, and invalid JSON array parity.

use crate::runner::native_command::Command;
use std::{ffi::OsString, fs, path::Path};

use serde_json::json;

use super::support::{SETTINGS, SLICE, THREE_MF, check, check_edits, fixture_root};
use crate::{
    OrcaRunner,
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{config_chain8::support::check_project_fixture, placed_cube, repo_root},
};

const SAVED: &str = "tests/parity/orca_cli_ender3.3mf";

fn run_cli(bin: &Path, cwd: &Path, argv: &[OsString]) -> std::process::Output {
    fs::create_dir_all(cwd.join("out")).unwrap();
    Command::new(bin)
        .current_dir(cwd)
        .args(argv)
        .output()
        .unwrap()
}

#[test]
fn empty_retract_enum_filament_vectors_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("retract-enum-empty");
    let edits = [
        ("pla.json", "filament_retract_lift_enforce", json!([])),
        ("pla.json", "filament_z_hop_types", json!([""])),
    ];
    for (route_name, route) in [("settings", &SETTINGS[..]), ("3mf", &THREE_MF[..])] {
        check_edits(
            &runner,
            &root,
            &format!("empty-retract-{route_name}"),
            &edits,
            route,
        );
    }
    // Single-filament STL slice so slicing succeeds (rc=0) and compares G-code.
    let work = root.join("empty-retract-stl-slice");
    fs::create_dir_all(&work).unwrap();
    let presets =
        crate::load_settings_cli::preset_files(&work, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut filament: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[2]).unwrap()).unwrap();
    filament["filament_retract_lift_enforce"] = json!([]);
    filament["filament_z_hop_types"] = json!([""]);
    fs::write(&presets[2], serde_json::to_vec_pretty(&filament).unwrap()).unwrap();
    let input = work.join("cube.stl");
    fs::write(
        &input,
        placed_cube(&fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap()),
    )
    .unwrap();
    let argv: Vec<OsString> = [
        "--arrange".into(),
        "0".into(),
        "--load-settings".into(),
        presets[..2].join(";").into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ]
    .to_vec();
    let native_cwd = work.join("native");
    let ares_cwd = work.join("ares");
    let native = run_cli(runner.bin(), &native_cwd, &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{work:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run_cli(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd, &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{work:?}");
    assert_eq!(ares.stdout, native.stdout, "{work:?}");
    assert_eq!(ares.stderr, native.stderr, "{work:?}");
    compare_ordered_bytes_generator_only(
        &fs::read(native_cwd.join("out/plate_1.gcode")).unwrap(),
        &fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("G-code differs {work:?}: {error}"));
}

#[test]
fn inheriting_user_retract_enum_substitutes_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = fixture_root("retract-enum-user-inherit");
    let data = work.join("data");
    let system = data.join("system");
    fs::create_dir_all(&system).unwrap();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    for vendor in ["Creality", "OrcaFilamentLibrary"] {
        for name in [vendor.to_string(), format!("{vendor}.json")] {
            std::os::unix::fs::symlink(profiles.join(&name), system.join(&name)).unwrap();
        }
    }
    let child = data.join("user/default/filament/My Bogus PLA.json");
    fs::create_dir_all(child.parent().unwrap()).unwrap();
    fs::write(
        &child,
        json!({
            "from": "User",
            "name": "My Bogus PLA",
            "inherits": "Generic PLA @Creality",
            "version": "2.5.0.0",
            "filament_settings_id": ["My Bogus PLA"],
            "type": "filament",
            "filament_retract_lift_enforce": ["bogus"],
            "filament_z_hop_types": ["bogus"]
        })
        .to_string(),
    )
    .unwrap();
    for (label, action) in [
        ("export-settings", vec!["--export-settings", "out/s.json"]),
        ("slice", vec!["--slice", "0", "--outputdir", "out"]),
    ] {
        let case_dir = work.join(label);
        let native_cwd = case_dir.join("native");
        let ares_cwd = case_dir.join("ares");
        let mut argv: Vec<OsString> = vec![
            "--datadir".into(),
            data.clone().into_os_string(),
            "--load-filaments".into(),
            child.clone().into_os_string(),
        ];
        argv.extend(action.into_iter().map(OsString::from));
        argv.push(repo_root().join(SAVED).into_os_string());
        let native = run_cli(runner.bin(), &native_cwd, &argv);
        assert_eq!(
            native.status.code(),
            Some(0),
            "{label}: {}",
            String::from_utf8_lossy(&native.stderr)
        );
        let ares = run_cli(Path::new(env!("CARGO_BIN_EXE_ares")), &ares_cwd, &argv);
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "{label}: {case_dir:?}"
        );
        assert_eq!(ares.stdout, native.stdout, "{label}: {case_dir:?}");
        assert_eq!(ares.stderr, native.stderr, "{label}: {case_dir:?}");
        let read_report = |cwd: &Path| {
            result_comparison_bytes(
                &fs::read(cwd.join("out/result.json"))
                    .or_else(|_| fs::read(cwd.join("result.json")))
                    .unwrap_or_default(),
            )
        };
        assert_eq!(
            read_report(&ares_cwd),
            read_report(&native_cwd),
            "{label}: {case_dir:?}"
        );
        if label == "slice" {
            compare_ordered_bytes_generator_only(
                &fs::read(native_cwd.join("out/plate_1.gcode")).unwrap(),
                &fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap(),
            )
            .unwrap_or_else(|error| panic!("G-code differs {case_dir:?}: {error}"));
        } else {
            assert_eq!(
                fs::read(ares_cwd.join("out/s.json")).unwrap(),
                fs::read(native_cwd.join("out/s.json")).unwrap(),
                "settings.json differs: {case_dir:?}"
            );
        }
    }
}

#[test]
fn info_reports_embedded_retract_enum_substitutions_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("retract-enum-info");
    check_project_fixture(
        &runner,
        &root,
        "info-embedded-bogus",
        (
            SAVED,
            &[
                ("filament_retract_lift_enforce", json!(["bogus"])),
                ("filament_z_hop_types", json!(["bogus"])),
            ],
        ),
        &["--info"],
    );
}

#[test]
fn non_string_retract_enum_array_breaks_json_load_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("retract-enum-bad-array");
    for (name, key, value) in [
        ("enforce-int", "filament_retract_lift_enforce", json!([1])),
        ("zhop-null", "filament_z_hop_types", json!([null])),
    ] {
        for (route_name, route) in [
            ("settings", &SETTINGS[..]),
            ("3mf", &THREE_MF[..]),
            ("slice", &SLICE[..]),
        ] {
            check(
                &runner,
                &root,
                &format!("{name}-{route_name}"),
                Some(("pla.json", key, value.clone())),
                route,
            );
        }
    }
}
