use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::archive_members;
use crate::{OrcaRunner, runner::repo_root};

const SETTINGS: &str = "Metadata/project_settings.config";
const ONE_OBJECT: &str = "tests/parity/bbl-layer-object-labels/one-object.3mf";
const SYSTEM_KEYS: [(&str, &str); 5] = [
    ("bottom_color_penetration_layers", "3"),
    ("top_color_penetration_layers", "5"),
    ("extruder_clearance_dist_to_rod", "33"),
    ("fan_direction", "left"),
    ("farthest_point_timelapse", "1"),
];

#[test]
fn absent_machine_process_keys_take_system_values_on_saved_export() {
    let input = fs::read(repo_root().join(ONE_OBJECT)).unwrap();
    let Some((native, ares)) = export_pair("absent-system", &input) else {
        return;
    };
    for (key, expected) in SYSTEM_KEYS {
        assert_eq!(native.get(key), Some(&json!(expected)), "Native {key}");
        assert_eq!(ares.get(key), Some(&json!(expected)), "Ares {key}");
    }
}

#[test]
fn dirty_listed_value_keeps_project_value_on_saved_export() {
    let edited = edit_one_object(|config| {
        config["bottom_color_penetration_layers"] = json!("7");
        config["different_settings_to_system"] =
            json!(["bottom_color_penetration_layers", "", "", ""]);
    });
    let Some((native, ares)) = export_pair("dirty-keeps", &edited) else {
        return;
    };
    assert_eq!(native["bottom_color_penetration_layers"], json!("7"));
    assert_eq!(ares["bottom_color_penetration_layers"], json!("7"));
    assert_eq!(native["extruder_clearance_dist_to_rod"], json!("33"));
    assert_eq!(ares["extruder_clearance_dist_to_rod"], json!("33"));
}

#[test]
fn unlisted_value_is_refreshed_from_system_on_saved_export() {
    let edited = edit_one_object(|config| {
        config["bottom_color_penetration_layers"] = json!("7");
        config["different_settings_to_system"] = json!(["layer_height", "", "", ""]);
    });
    let Some((native, ares)) = export_pair("unlisted-refresh", &edited) else {
        return;
    };
    assert_eq!(native["bottom_color_penetration_layers"], json!("3"));
    assert_eq!(ares["bottom_color_penetration_layers"], json!("3"));
}

fn edit_one_object(edit: impl Fn(&mut Value)) -> Vec<u8> {
    let input = fs::read(repo_root().join(ONE_OBJECT)).unwrap();
    rewrite_project(&input, |name, text| {
        if name != SETTINGS {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        assert_eq!(
            config["different_settings_to_system"],
            json!(["", "", "", ""])
        );
        assert_eq!(config.get("bottom_color_penetration_layers"), None);
        edit(&mut config);
        serde_json::to_string(&config).unwrap()
    })
}

fn export_pair(tag: &str, input: &[u8]) -> Option<(Value, Value)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = runner.work_dir().join(format!("system-fill/{tag}"));
    let native = export_settings(&runner, &root, "native", input);
    let ares = export_settings(&runner, &root, "ares", input);
    Some((native, ares))
}

fn export_settings(runner: &OrcaRunner, root: &Path, label: &str, input: &[u8]) -> Value {
    let cwd = root.join(label);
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
