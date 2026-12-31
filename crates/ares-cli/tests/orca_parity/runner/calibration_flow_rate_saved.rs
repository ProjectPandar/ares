//! Flow-rate saved-project text and reopen parity: the three full-double
//! object options serialize with six significant digits, and slicing the
//! reopened project matches Native slicing that saved file.

use std::collections::BTreeMap;
use std::io::Read;

use ares_core::{
    ConfigOverrides, FlowRateParams, GenerationMetadata, PlaterSession, ProcessInfillPattern,
    SlicerContext,
};
use serde_json::json;

use super::calibration_flow_rate::{FlowProbe, model_file, run_probe, token};
use super::calibration_pa_helpers::{
    adapt_reference_label_ids, base_edits, compare_pa_gcode, merge_edits, request, slice_overrides,
};
use super::calibration_temperature_prepare::{base_project, presets, resources};

const FLOW_FILES: &str = "calib/filament_flow";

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
fn flow_rate_saved_project_texts_and_reopen_match_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let presets = presets("Creality", "Creality Ender-3 0.4 nozzle");
    let filename = model_file(true, 1);
    let model_path = resources().join(FLOW_FILES).join(filename);
    assert!(
        model_path.is_file(),
        "missing calibration model: {}",
        model_path.display()
    );
    let model = std::fs::read(&model_path).unwrap();
    let root = tempfile::Builder::new()
        .prefix("calibration-flow-saved-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(&presets)).unwrap();
    let (probe_result, _) = run_probe(FlowProbe {
        probe: &probe,
        linear: true,
        pass: 1,
        pattern: "archimedean",
        base: &base,
        root: &root,
        overrides: &json!({}),
        no_gcode: false,
    });
    let base_edits = base_edits(&presets, &json!({}), &json!({}), &json!({}));
    let base_overrides = base_edits
        .with_overrides(ConfigOverrides::default())
        .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (session, edits) = runtime
        .block_on(PlaterSession::calibrate_flow_rate(
            model,
            request(&presets, &base_overrides, filename),
            FlowRateParams {
                linear: true,
                pass: 1,
                pattern: ProcessInfillPattern::ArchimedeanChords,
            },
        ))
        .unwrap();
    let combined = merge_edits(&base_edits, &edits);
    let overrides = slice_overrides(&session, &combined, &json!({}));
    let saved = session
        .save_project_with_profiles(request(&presets, &overrides, filename))
        .unwrap();
    let saved_path = root.join("prepared.3mf");
    std::fs::write(&saved_path, &saved).unwrap();

    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(saved.clone())).unwrap();
    let mut model_settings = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut model_settings)
        .unwrap();
    let objects = saved_objects(&model_settings);
    let expected_objects = probe_result["flow"]["objects"].as_array().unwrap();
    assert_eq!(objects.len(), expected_objects.len(), "saved object count");
    for expected in expected_objects {
        let name = expected["name"].as_str().unwrap();
        let metadata = objects
            .get(name)
            .unwrap_or_else(|| panic!("saved object {name}"));
        for key in [
            "top_surface_line_width",
            "internal_solid_infill_line_width",
            "print_flow_ratio",
        ] {
            let expected_text = token(&expected["config"][key]);
            let actual = metadata
                .get(key)
                .unwrap_or_else(|| panic!("saved object {name} missing {key}"));
            assert_eq!(actual, &expected_text, "{name}: saved text of {key}");
        }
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
        super::native_api_cli::NativeCase::slice(&runner, &saved, "calibration-flow-saved-");
    let reference = adapt_reference_label_ids(native.native.as_bytes(), &actual);
    compare_pa_gcode(&reference, &actual, &root, "saved-yolo-pass1", false);
}
