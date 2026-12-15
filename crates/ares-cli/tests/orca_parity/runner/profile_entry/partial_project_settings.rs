use std::{fs, path::Path, process::Command};

use serde_json::{Value, json};

use super::plater_archive::rewrite_archive;
use crate::runner::{OrcaRunner, native_api_cli::NativeCase, repo_root, stages};

#[test]
fn export_stops_at_nil_resolution() {
    compare_export("resolution", json!("nil"));
}

#[test]
fn export_stops_at_nonnumeric_resolution() {
    compare_export("resolution", json!("abc"));
}

#[test]
fn export_stops_at_empty_resolution() {
    compare_export("resolution", json!(""));
}

#[test]
fn export_stops_at_unreadable_skirt_count() {
    compare_export("skirt_loops", json!("abc"));
}

#[test]
fn export_keeps_the_cleared_vector_on_nonnullable_nil() {
    compare_export("slow_down_layer_time", json!(["nil"]));
}

#[test]
fn export_keeps_later_elements_and_settings_after_a_nonnumeric_float_element() {
    check_export("slow_down_layer_time", json!(["1", "abc", "3"]), |native| {
        assert_eq!(native["slow_down_layer_time"], json!(["1", "0", "3"]));
        assert_eq!(native["travel_acceleration"], json!(["0"]));
    });
}

#[test]
fn slice_keeps_earlier_settings_and_defaults_the_tail_after_nil_resolution() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = edited_resave(&runner, &directory(), "resolution", json!("nil"));
    let case = NativeCase::slice_live(&runner, &project, "partial-settings-slice-");
    for line in [
        "; bottom_shell_layers = 5",
        "; resolution = 0.01",
        "; travel_acceleration = 500",
    ] {
        assert!(case.native.lines().any(|entry| entry == line), "{line}");
    }
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

fn directory() -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix("partial-settings-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn edited_resave(runner: &OrcaRunner, root: &Path, key: &str, value: Value) -> Vec<u8> {
    let source = repo_root().join("tests/parity/orca_cli_ender3.3mf");
    stages::run_live(
        runner.bin(),
        [
            "--export-3mf".to_owned(),
            "saved.3mf".to_owned(),
            source.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Export,
        root,
    )
    .unwrap();
    let saved = fs::read(root.join("saved.3mf")).unwrap();
    rewrite_archive(&saved, |name, text| {
        (name == "Metadata/project_settings.config").then(|| {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            assert_eq!(settings["travel_acceleration"], json!(["0"]));
            *settings.get_mut(key).unwrap() = value.clone();
            settings.to_string()
        })
    })
}

fn compare_export(key: &str, value: Value) {
    check_export(key, value, |native| {
        assert_eq!(native["travel_acceleration"], json!(["500"]));
    });
}

fn check_export(key: &str, value: Value, check_native: impl FnOnce(&Value)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = directory();
    let input = edited_resave(&runner, &root, key, value);
    fs::write(root.join("edited.3mf"), input).unwrap();
    stages::run_live(
        runner.bin(),
        ["--export-settings", "native.json", "edited.3mf"].map(str::to_owned),
        stages::Stage::Export,
        &root,
    )
    .unwrap();
    let expected = fs::read(root.join("native.json")).unwrap();
    let native: Value = serde_json::from_slice(&expected).unwrap();
    check_native(&native);
    let actual = Command::new(env!("CARGO_BIN_EXE_ares"))
        .current_dir(&root)
        .args(["--export-settings", "ares.json", "edited.3mf"])
        .output()
        .unwrap();
    assert!(
        actual.status.success(),
        "{root:?}: {}",
        String::from_utf8_lossy(&actual.stderr)
    );
    assert!(
        fs::read(root.join("ares.json")).unwrap() == expected,
        "{key} export at {root:?}"
    );
}
