use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::archive_members;
use crate::{OrcaRunner, runner::repo_root};

const SETTINGS: &str = "Metadata/project_settings.config";
const MODEL: &str = "3D/3dmodel.model";
const ONE_OBJECT: &str = "tests/parity/bbl-layer-object-labels/one-object.3mf";
const IR3: &str = "tests/parity/belt-placement/ir3-v2-single-part-four-slots-slot1.3mf";

#[test]
fn filament_layout_matches_native_on_saved_export() {
    let input = fs::read(repo_root().join(ONE_OBJECT)).unwrap();
    let Some((native, ares)) = export_pair("one-object-layout", &input) else {
        return;
    };
    for (key, expected) in [
        ("filament_self_index", json!(["1", "1", "2", "2", "1"])),
        (
            "filament_retract_length_nc",
            json!(["14", "14", "14", "14"]),
        ),
        ("hotend_cooling_rate", json!(["2", "2"])),
        ("hotend_heating_rate", json!(["2", "2"])),
        ("retract_after_wipe", json!(["0%", "0%"])),
    ] {
        assert_eq!(native.get(key), Some(&expected), "Native {key}");
        assert_eq!(ares.get(key), Some(&expected), "Ares {key}");
    }
    assert_eq!(
        ares["filament_extruder_variant"],
        native["filament_extruder_variant"]
    );
}

#[test]
fn untagged_saved_export_skips_filament_refresh() {
    let input = fs::read(repo_root().join(ONE_OBJECT)).unwrap();
    let edited = rewrite_project(&input, |name, text| {
        if name != MODEL {
            return text.to_owned();
        }
        remove_tag_metadata(text.to_owned())
    });
    let Some((native, ares)) = export_pair("tag-removed", &edited) else {
        return;
    };
    for (key, expected) in [
        ("filament_self_index", json!(["1", "2"])),
        ("filament_retract_length_nc", json!(["10"])),
        ("hotend_cooling_rate", json!(["2"])),
        ("extruder_clearance_dist_to_rod", json!("40")),
        ("bottom_color_penetration_layers", json!("0")),
    ] {
        assert_eq!(native.get(key), Some(&expected), "Native {key}");
        assert_eq!(ares.get(key), Some(&expected), "Ares {key}");
    }
}

#[test]
fn absent_override_keys_take_bundle_nils_on_saved_export() {
    let input = fs::read(repo_root().join(IR3)).unwrap();
    let Some((native, ares)) = export_pair("ir3-nils", &input) else {
        return;
    };
    for (key, expected) in [
        ("filament_self_index", json!(["1", "2", "3", "4"])),
        (
            "filament_retract_length_nc",
            json!(["nil", "nil", "nil", "nil"]),
        ),
    ] {
        assert_eq!(native.get(key), Some(&expected), "Native {key}");
        assert_eq!(ares.get(key), Some(&expected), "Ares {key}");
    }
}

#[test]
fn dirty_listed_filament_key_keeps_project_values_on_saved_export() {
    let input = fs::read(repo_root().join(ONE_OBJECT)).unwrap();
    let edited = rewrite_project(&input, |name, text| {
        if name != SETTINGS {
            return text.to_owned();
        }
        let mut config: Value = serde_json::from_str(text).unwrap();
        config["filament_retract_length_nc"] = json!(["9"]);
        config["different_settings_to_system"] = json!(["", "filament_retract_length_nc", "", ""]);
        serde_json::to_string(&config).unwrap()
    });
    let Some((native, ares)) = export_pair("dirty-filament", &edited) else {
        return;
    };
    assert_eq!(
        ares["filament_retract_length_nc"],
        native["filament_retract_length_nc"]
    );
    assert_eq!(ares["filament_self_index"], native["filament_self_index"]);
}

#[test]
fn submodel_tag_only_skips_filament_refresh() {
    let input = fs::read(repo_root().join(ONE_OBJECT)).unwrap();
    let edited = rewrite_project(&input, |name, text| {
        if name == MODEL {
            return remove_tag_metadata(text.to_owned());
        }
        if name == "3D/Objects/cube0.stl_1.model" {
            let anchor = r#"<metadata name="BambuStudio:3mfVersion">1</metadata>"#;
            assert!(text.contains(anchor), "{name}");
            return text.replacen(
                anchor,
                "<metadata name=\"Application\">BambuStudio-02.06.00.51</metadata>",
                1,
            );
        }
        text.to_owned()
    });
    let Some((native, ares)) = export_pair("submodel-tag", &edited) else {
        return;
    };
    for (key, expected) in [
        ("filament_self_index", json!(["1", "2"])),
        ("filament_retract_length_nc", json!(["10"])),
        ("extruder_clearance_dist_to_rod", json!("40")),
    ] {
        assert_eq!(native.get(key), Some(&expected), "Native {key}");
        assert_eq!(ares.get(key), Some(&expected), "Ares {key}");
    }
}

#[test]
fn stale_self_index_tail_entry_belongs_to_last_filament_on_saved_export() {
    for path in [
        "tests/parity/bbl-type1-tower/support-short.3mf",
        "tests/parity/bbl-type1-tower/whole-cubes-on.3mf",
        "tests/parity/type1-generated-footprint/fillet-off.3mf",
    ] {
        let input = fs::read(repo_root().join(path)).unwrap();
        let Some((native, ares)) = export_pair("type1-self-index", &input) else {
            return;
        };
        for (key, expected) in [
            ("filament_self_index", json!(["1", "1", "2", "2"])),
            (
                "filament_extruder_variant",
                json!([
                    "Direct Drive Standard",
                    "Direct Drive High Flow",
                    "Direct Drive Standard",
                    "Direct Drive High Flow"
                ]),
            ),
            ("nozzle_temperature", json!(["220", "220", "210", "220"])),
        ] {
            assert_eq!(native.get(key), Some(&expected), "Native {key} {path}");
            assert_eq!(ares.get(key), Some(&expected), "Ares {key} {path}");
        }
        assert_eq!(ares, native, "whole settings {path}");
    }
}

fn remove_tag_metadata(mut text: String) -> String {
    for tag in ["Application", "OrcaSlicer"] {
        while let Some(start) = text.find(&format!(r#"<metadata name="{tag}""#)) {
            let Some(end) = text[start..].find("</metadata>") else {
                break;
            };
            text.replace_range(start..start + end + "</metadata>".len(), "");
        }
    }
    text
}

fn export_pair(tag: &str, input: &[u8]) -> Option<(Value, Value)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = runner.work_dir().join(format!("filament-layout/{tag}"));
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
