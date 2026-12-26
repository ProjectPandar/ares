use serde_json::json;

use crate::artifacts;

use super::{compare_cli_run, patch_project_settings};

#[test]
fn invalid_shared_bed_exclude_volumes_rejected_like_native() {
    let dir = tempfile::Builder::new()
        .prefix("cfg-bad-shared-vol-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let project = dir.path().join("project.3mf");
    patch_project_settings(
        "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf",
        &project,
        |cfg| {
            cfg.insert(
                "bed_exclude_volumes".to_owned(),
                json!("0:0,0,0,250,250,50"),
            );
        },
    );
    let input = project.to_str().unwrap();
    compare_cli_run(
        "cfg-bad-shared-vol-run-",
        &["--slice", "0", "--outputdir", "out", input],
        238,
        true,
    );
}

#[test]
fn invalid_per_extruder_bed_exclude_volumes_rejected_like_native() {
    let dir = tempfile::Builder::new()
        .prefix("cfg-bad-per-ext-vol-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let project = dir.path().join("project.3mf");
    patch_project_settings(
        "tests/parity/belt-placement/independent-heads-standard.3mf",
        &project,
        |cfg| {
            cfg.insert("bed_exclude_volume_mode".to_owned(), json!("per_extruder"));
            cfg.insert(
                "extruder_bed_exclude_volumes".to_owned(),
                json!(["not-a-volume", ""]),
            );
        },
    );
    let input = project.to_str().unwrap();
    compare_cli_run(
        "cfg-bad-per-ext-vol-run-",
        &["--slice", "0", "--outputdir", "out", input],
        238,
        true,
    );
}

#[test]
fn toolhead_offset_missing_extruder_offset_rejected_like_native() {
    let dir = tempfile::Builder::new()
        .prefix("cfg-offset-short-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap();
    let project = dir.path().join("project.3mf");
    patch_project_settings(
        "tests/parity/belt-placement/independent-heads-standard.3mf",
        &project,
        |cfg| {
            cfg.insert(
                "bed_exclude_volume_mode".to_owned(),
                json!("toolhead_offset"),
            );
            cfg.insert(
                "bed_exclude_volumes".to_owned(),
                json!("0..50;0x0,10x0,10x10,0x10"),
            );
            cfg.insert("extruder_offset".to_owned(), json!(["0x0"]));
        },
    );
    let input = project.to_str().unwrap();
    compare_cli_run(
        "cfg-offset-short-run-",
        &["--slice", "0", "--outputdir", "out", input],
        238,
        true,
    );
}
