#![cfg(target_os = "linux")]

//! `Print.cpp:5643-5644` + `PrintConfig.cpp:14347-14363`: generated prime tower
//! footprint is checked against `get_bed_excluded_area` (legacy `bed_exclude_area`
//! plus bed-touching 3D collision volumes).
#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner, artifacts,
    case_support::cli_no_check::run,
    native_wall_clock::result_comparison_bytes,
    runner::{native_api_cli::NativeCase, repo_root},
};

const EXPECTED_MESSAGE: &str =
    "Prime tower is too close to an exclusion area, and collisions will be caused.";

fn edit_tower_project(edit: impl Fn(&mut serde_json::Map<String, Value>)) -> Vec<u8> {
    let source =
        fs::read(repo_root().join("tests/parity/mixed-filament-runtime/parts-control-tower.3mf"))
            .unwrap();
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/project_settings.config" {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let mut cfg: Value = serde_json::from_slice(&bytes).unwrap();
            let map = cfg.as_object_mut().unwrap();
            // Clear legacy 2D exclusion so only 3D collision volumes apply.
            map.insert("bed_exclude_area".into(), json!(["0x0"]));
            edit(map);
            writer.start_file(&name, options).unwrap();
            writer
                .write_all(&serde_json::to_vec_pretty(&cfg).unwrap())
                .unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

fn verify_refused(label: &str, project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap_or_else(|error| panic!("{error}")) else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("wipe-tower-excl-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input_path = root.join("project.3mf");
    fs::write(&input_path, project).unwrap();

    let argv = [
        OsString::from("--slice"),
        OsString::from("1"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        input_path.into_os_string(),
    ];
    let native = run(runner.bin(), &root, "native", &argv);
    let native_diag = format!(
        "{}{}",
        String::from_utf8_lossy(&native.stdout),
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        native.status.code(),
        Some(156),
        "Native ({root:?}): {native_diag}"
    );
    assert!(
        native_diag.contains(EXPECTED_MESSAGE),
        "Native ({root:?}) missing expected message: {native_diag}"
    );

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_diag = format!(
        "{}{}",
        String::from_utf8_lossy(&ares.stdout),
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares CLI exit mismatch ({root:?}): {ares_diag}"
    );
    assert!(
        ares_diag.contains(EXPECTED_MESSAGE),
        "Ares CLI ({root:?}) missing expected message: {ares_diag}"
    );
    let native_result = root.join("native/cwd/out/result.json");
    let ares_result = root.join("ares/cwd/out/result.json");
    if native_result.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(&native_result).unwrap()),
            result_comparison_bytes(&fs::read(&ares_result).unwrap()),
            "result.json mismatch ({root:?})"
        );
    }

    let api_error = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(ares_core::slice_project_plate_validated(
            project.to_vec(),
            ares_core::GenerationMetadata::deterministic(2026, 12, 26, 0, 0, 0),
            None,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ))
        .expect_err("API must refuse prime tower intersecting bed-level collision volume");
    assert!(
        api_error.to_string().contains(EXPECTED_MESSAGE),
        "unexpected API error: {api_error}"
    );
}

#[test]
fn shared_collision_volume_refuses_prime_tower() {
    let project = edit_tower_project(|map| {
        map.insert("bed_exclude_volume_mode".into(), json!("shared"));
        map.insert(
            "bed_exclude_volumes".into(),
            json!("0..25;10x210,70x210,70x250,10x250"),
        );
    });
    verify_refused("shared", &project);
}

#[test]
fn per_extruder_collision_volume_refuses_prime_tower() {
    let project = edit_tower_project(|map| {
        map.insert("bed_exclude_volume_mode".into(), json!("per_extruder"));
        map.insert(
            "extruder_bed_exclude_volumes".into(),
            json!(["0..25;10x210,70x210,70x250,10x250", "", ""]),
        );
    });
    verify_refused("per-extruder", &project);
}

#[test]
fn elevated_collision_volume_allows_prime_tower() {
    let Some(runner) = OrcaRunner::from_env().unwrap_or_else(|error| panic!("{error}")) else {
        return;
    };
    let project = edit_tower_project(|map| {
        map.insert("bed_exclude_volume_mode".into(), json!("shared"));
        map.insert(
            "bed_exclude_volumes".into(),
            json!("20..30;10x210,70x210,70x250,10x250"),
        );
    });
    let case = NativeCase::slice(&runner, &project, "wipe-tower-excl-elevated-");
    assert!(case.native.contains("Prime tower\n"));
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 26, 0, 0, 0,
    ));
}
