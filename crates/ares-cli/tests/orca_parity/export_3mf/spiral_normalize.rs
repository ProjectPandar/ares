use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::archive_members;
use crate::{OrcaRunner, runner::repo_root};

const SETTINGS: &str = "Metadata/project_settings.config";
const FOUR_PARTS: &str = "tests/parity/sliced-part-source-offsets/four-independent-parts.3mf";
const OWNER_REUSE: &str = "tests/parity/sliced-shared-mesh/owner-reuse.3mf";
const ONE_OBJECT: &str = "tests/parity/bbl-layer-object-labels/one-object.3mf";
fn spiral_keys() -> [(&'static str, Value); 6] {
    [
        ("retract_when_changing_layer", json!(["0"])),
        ("filament_retract_when_changing_layer", json!(["0"])),
        ("wall_loops", json!("1")),
        ("alternate_extra_wall", json!("0")),
        ("top_shell_layers", json!("0")),
        ("sparse_infill_density", json!("0%")),
    ]
}

#[test]
fn spiral_saved_export_forces_retract_keys_on_four_parts() {
    check_spiral_keys(
        "four-parts",
        &fs::read(repo_root().join(FOUR_PARTS)).unwrap(),
    );
}

#[test]
fn spiral_saved_export_forces_retract_keys_on_owner_reuse() {
    check_spiral_keys(
        "owner-reuse",
        &fs::read(repo_root().join(OWNER_REUSE)).unwrap(),
    );
}

#[test]
fn spiral_saved_export_creates_absent_keys() {
    let input = fs::read(repo_root().join(FOUR_PARTS)).unwrap();
    let edited = rewrite_project(&input, |name, text| {
        if name != SETTINGS {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        let map = config.as_object_mut().unwrap();
        assert_eq!(map["spiral_mode"], json!("1"));
        for (key, _) in spiral_keys() {
            map.remove(key);
        }
        serde_json::to_string(&config).unwrap()
    });
    check_spiral_keys("four-parts-absent", &edited);
}

#[test]
fn spiral_normalize_wins_over_dirty_listed_retract_key() {
    let input = fs::read(repo_root().join(FOUR_PARTS)).unwrap();
    let edited = rewrite_project(&input, |name, text| {
        if name != SETTINGS {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        assert_eq!(config["different_settings_to_system"], json!(["", "", ""]));
        config["different_settings_to_system"] =
            json!(["spiral_mode", "", "retract_when_changing_layer"]);
        serde_json::to_string(&config).unwrap()
    });
    check_spiral_keys("four-parts-dirty", &edited);
}

#[test]
fn extruder_key_propagates_to_filament_ids_on_saved_export() {
    let input = fs::read(repo_root().join(FOUR_PARTS)).unwrap();
    let edited = rewrite_project(&input, |name, text| {
        if name != SETTINGS {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        config
            .as_object_mut()
            .unwrap()
            .insert("extruder".into(), json!("2"));
        serde_json::to_string(&config).unwrap()
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("spiral-normalize/extruder");
    let native = export_settings(&runner, &root, "native", &edited);
    let ares = export_settings(&runner, &root, "ares", &edited);
    assert_eq!(native.get("extruder"), None, "Native extruder in {root:?}");
    assert_eq!(ares.get("extruder"), None, "Ares extruder in {root:?}");
    for key in [
        "sparse_infill_filament_id",
        "outer_wall_filament_id",
        "inner_wall_filament_id",
        "internal_solid_filament_id",
        "top_surface_filament_id",
        "bottom_surface_filament_id",
    ] {
        assert_eq!(
            native.get(key),
            Some(&json!("2")),
            "Native {key} in {root:?}"
        );
        assert_eq!(ares.get(key), Some(&json!("2")), "Ares {key} in {root:?}");
    }
    assert_eq!(native.get("support_filament"), Some(&json!("0")));
    assert_eq!(ares.get("support_filament"), Some(&json!("0")));
}

#[test]
fn resolution_is_clamped_on_saved_export() {
    let input = fs::read(repo_root().join(FOUR_PARTS)).unwrap();
    let edited = rewrite_project(&input, |name, text| {
        if name != SETTINGS {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        config["resolution"] = json!("0.0001");
        serde_json::to_string(&config).unwrap()
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("spiral-normalize/resolution");
    let native = export_settings(&runner, &root, "native", &edited);
    let ares = export_settings(&runner, &root, "ares", &edited);
    assert_eq!(native.get("resolution"), Some(&json!("0.001")));
    assert_eq!(ares.get("resolution"), Some(&json!("0.001")));
}

#[test]
fn prime_tower_stays_enabled_without_slice_time_count() {
    let input = fs::read(repo_root().join(FOUR_PARTS)).unwrap();
    let edited = rewrite_project(&input, |name, text| {
        if name != SETTINGS {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        config["enable_prime_tower"] = json!("1");
        serde_json::to_string(&config).unwrap()
    });
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("spiral-normalize/prime-tower");
    let native = export_settings(&runner, &root, "native", &edited);
    let ares = export_settings(&runner, &root, "ares", &edited);
    assert_eq!(native.get("enable_prime_tower"), Some(&json!("1")));
    assert_eq!(ares.get("enable_prime_tower"), Some(&json!("1")));
}

#[test]
fn non_spiral_saved_export_passes_retract_keys_through() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = fs::read(repo_root().join(ONE_OBJECT)).unwrap();
    let root = runner.work_dir().join("spiral-normalize/non-spiral");
    let native = export_settings(&runner, &root, "native", &input);
    let ares = export_settings(&runner, &root, "ares", &input);
    for key in [
        "retract_when_changing_layer",
        "filament_retract_when_changing_layer",
    ] {
        assert_eq!(ares.get(key), native.get(key), "{key} in {root:?}");
    }
    assert_eq!(native["retract_when_changing_layer"], json!(["1", "1"]));
}

fn check_spiral_keys(tag: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(format!("spiral-normalize/{tag}"));
    let native = export_settings(&runner, &root, "native", input);
    let ares = export_settings(&runner, &root, "ares", input);
    for (key, expected) in spiral_keys() {
        assert_eq!(native.get(key), Some(&expected), "Native {key} in {root:?}");
        assert_eq!(ares.get(key), Some(&expected), "Ares {key} in {root:?}");
    }
}

fn export_settings(runner: &OrcaRunner, root: &Path, label: &str, input: &[u8]) -> Value {
    let cwd: PathBuf = root.join(label);
    fs::create_dir_all(&cwd).unwrap();
    fs::write(cwd.join("saved.3mf"), input).unwrap();
    let bin = if label == "native" {
        runner.bin().to_path_buf()
    } else {
        Path::new(env!("CARGO_BIN_EXE_ares")).to_path_buf()
    };
    let result = crate::runner::native_command::output(
        std::process::Command::new(&bin)
            .current_dir(&cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--export-3mf", "export.3mf", "saved.3mf"]),
    );
    assert!(
        result.status.success(),
        "{bin:?} failed in {cwd:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let members = archive_members(&cwd.join("export.3mf"));
    let (_, settings) = members.iter().find(|(name, _)| name == SETTINGS).unwrap();
    serde_json::from_slice(settings).unwrap()
}
