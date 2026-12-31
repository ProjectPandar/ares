//! VFA saved-project text and reopen parity: `vfa_layer_height` stays
//! session-only, the resolved layer height saves as six significant digits,
//! and slicing the reopened project matches Native slicing that saved file.

use std::collections::BTreeMap;
use std::io::Read;

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, PlaterSession, SlicerContext,
};
use serde_json::json;

use super::calibration_pa_helpers::{
    ProbeCase, adapt_reference_label_ids, base_edits, compare_pa_gcode, merge_edits, request,
    run_probe, slice_overrides,
};
use super::calibration_temperature_prepare::{base_project, presets, resources};

fn saved_objects(xml: &str) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut objects = BTreeMap::new();
    let mut current: Option<(String, BTreeMap<String, String>)> = None;
    for line in xml.lines() {
        let line = line.trim();
        if line.starts_with("<object ") {
            current = Some((String::new(), BTreeMap::new()));
        } else if line == "</object>" {
            if let Some((name, metadata)) = current.take() {
                objects.insert(name, metadata);
            }
        } else if let Some((name, metadata)) = current.as_mut()
            && let Some(rest) = line.strip_prefix("<metadata key=\"")
            && let Some((key, rest)) = rest.split_once("\" value=\"")
            && let Some((value, _)) = rest.split_once('"')
        {
            if key == "name" {
                *name = value.to_owned();
            } else {
                metadata.insert(key.to_owned(), value.to_owned());
            }
        }
    }
    objects
}

#[test]
fn vfa_saved_project_texts_and_reopen_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let presets = presets("Creality", "Creality Ender-3 0.4 nozzle");
    let model_path = resources().join("calib/vfa/vfa.drc");
    assert!(
        model_path.is_file(),
        "missing calibration model: {}",
        model_path.display()
    );
    let model = std::fs::read(&model_path).unwrap();
    let root = tempfile::Builder::new()
        .prefix("calibration-vfa-saved-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let base_text = base.to_str().unwrap();
    let (probe_result, _) = run_probe(
        &probe,
        ProbeCase {
            mode: "vfa_prepare",
            args: &["40", "200", base_text],
            extra: &["10", "0.12", "1"],
            overrides: &json!({}),
        },
        &root,
    );
    let base_edits = base_edits(&presets, &json!({}), &json!({}), &json!({}));
    let base_overrides = base_edits
        .with_overrides(ConfigOverrides::default())
        .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (session, edits) = runtime
        .block_on(PlaterSession::calibrate_vfa(
            model,
            request(&presets, &base_overrides, "vfa.drc"),
            CalibParams {
                mode: CalibMode::VfaTower,
                start: 40.0,
                end: 200.0,
                step: 10.0,
                vfa_layer_height: 0.12,
                nozzle_based_resize: true,
                ..CalibParams::default()
            },
        ))
        .unwrap();
    let combined = merge_edits(&base_edits, &edits);
    let overrides = slice_overrides(&session, &combined, &json!({}));
    let saved = session
        .save_project_with_profiles(request(&presets, &overrides, "vfa.drc"))
        .unwrap();
    std::fs::write(root.join("prepared.3mf"), &saved).unwrap();

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(saved.clone())).unwrap();
    let mut model_settings = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut model_settings)
        .unwrap();
    let mut project_settings = String::new();
    archive
        .by_name("Metadata/project_settings.config")
        .unwrap()
        .read_to_string(&mut project_settings)
        .unwrap();
    assert!(!model_settings.contains("vfa_layer_height"));
    assert!(!project_settings.contains("vfa_layer_height"));
    let settings: serde_json::Value = serde_json::from_str(&project_settings).unwrap();
    assert_eq!(settings["initial_layer_print_height"], "0.12");
    let objects = saved_objects(&model_settings);
    let expected = &probe_result["prepare"]["object_config"];
    let metadata = objects
        .get("vfa.drc")
        .unwrap_or_else(|| panic!("saved object vfa.drc"));
    for key in ["layer_height", "brim_type", "brim_width", "brim_object_gap"] {
        let expected_text = expected[key].as_str().unwrap();
        let actual = metadata
            .get(key)
            .unwrap_or_else(|| panic!("saved object missing {key}"));
        assert_eq!(actual, expected_text, "saved text of {key}");
    }

    let actual = runtime
        .block_on(crate::runner::application::slice_project_plate_validated(
            &saved,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap();
    let Some(runner) = crate::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native =
        super::native_api_cli::NativeCase::slice(&runner, &saved, "calibration-vfa-saved-");
    let reference = adapt_reference_label_ids(native.native.as_bytes(), &actual);
    compare_pa_gcode(&reference, &actual, &root, "saved-vfa", false);
}
