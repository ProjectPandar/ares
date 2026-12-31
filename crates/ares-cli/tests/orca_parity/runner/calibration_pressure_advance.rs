//! `Plater::calib_pa` PA Tower preparation compared with the pinned-source
//! probe: prepared object options, geometry and complete G-code.

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement,
    PlaterSession, ProfileSliceRequest, SlicerContext,
};
use serde_json::json;

use super::{
    calibration_temperature_prepare::{
        Presets, base_project, check_object_config, colour_overrides, compare_geometry, presets,
        resources, run_probe,
    },
    repo_root,
};

fn request<'a>(
    presets: &'a super::calibration_temperature_prepare::Presets,
    overrides: &'a ConfigOverrides,
) -> GuiProfileSliceRequest<'a> {
    GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "tower_with_seam.drc",
        catalog_json: &presets.catalog,
        selection_json: &presets.selection,
        plate: None,
        overrides,
        placement: Placement::None,
    })
}

#[test]
fn pressure_advance_tower_preparation_matches_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let drc_path = resources().join("calib/pressure_advance/tower_with_seam.drc");
    assert!(
        drc_path.is_file(),
        "missing calibration model: {}",
        drc_path.display()
    );
    let drc = std::fs::read(&drc_path).unwrap();
    let overrides = ConfigOverrides::default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let cases = [
        (
            "ender-cut",
            "Creality",
            "Creality Ender-3 0.4 nozzle",
            0.0,
            0.05,
            0.002,
        ),
        (
            "ender-full",
            "Creality",
            "Creality Ender-3 0.4 nozzle",
            0.0,
            0.1,
            0.002,
        ),
        (
            "x1c-cut",
            "BBL",
            "Bambu Lab X1 Carbon 0.4 nozzle",
            0.0,
            0.05,
            0.002,
        ),
        (
            "belt-tower",
            "IdeaFormer",
            "IdeaFormer IR3 V2 0.4 nozzle",
            0.0,
            0.05,
            0.002,
        ),
    ];
    for (label, vendor_name, machine, start, end, step) in cases {
        let presets = presets(vendor_name, machine);
        let root = tempfile::Builder::new()
            .prefix(&format!("calibration-pa-{label}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let base = root.join("base.3mf");
        std::fs::write(&base, base_project(&presets)).unwrap();
        let args = [
            start.to_string(),
            end.to_string(),
            base.to_str().unwrap().to_owned(),
        ];
        let args_ref: Vec<&str> = args.iter().map(String::as_str).collect();
        let step_text = step.to_string();
        let (probe_result, expected_gcode) =
            run_probe(&probe, "pa_prepare", &args_ref, Some(&step_text), &root);
        let expected = &probe_result["prepare"];
        let params = CalibParams {
            mode: CalibMode::PaTower,
            start,
            end,
            step,
            ..CalibParams::default()
        };
        let (mut session, edits) = runtime
            .block_on(PlaterSession::calibrate_pressure_advance(
                drc.clone(),
                request(&presets, &overrides),
                params,
            ))
            .unwrap();
        check_object_config(&session, &expected["object_config"], label);
        compare_geometry(&session, &expected["geometry"], label);
        let overrides = edits.with_overrides(colour_overrides(&session)).unwrap();
        let actual = runtime
            .block_on(ares_core::slice_plater_with_profiles(
                &mut session,
                request(&presets, &overrides),
                true,
                GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
                SlicerContext::new(0),
            ))
            .unwrap();
        if let Err(diff) =
            crate::golden::compare_ordered_bytes_generator_only(&expected_gcode, &actual.gcode)
        {
            let _ = std::fs::write(root.join("actual.gcode"), &actual.gcode);
            panic!("{label}: G-code diff: {diff}\nartifacts: {root:?}");
        }
    }
}

fn with_filaments(presets: &Presets, filaments: &[&str]) -> Presets {
    let mut selection: serde_json::Value = serde_json::from_str(&presets.selection).unwrap();
    selection["filaments"] = json!(filaments);
    Presets {
        catalog: presets.catalog.clone(),
        selection: selection.to_string(),
    }
}

fn numeric_tokens(parts: &[&str]) -> bool {
    parts
        .iter()
        .all(|part| *part == "nil" || part.parse::<f64>().is_ok())
}

fn same_token(left: &str, right: &str) -> bool {
    match (left.parse::<f64>(), right.parse::<f64>()) {
        (Ok(left), Ok(right)) => (left - right).abs() <= 1e-3,
        _ => left == right,
    }
}

fn assert_numeric_tokens(actual: &str, expected: &str, label: &str, key: &str) {
    let actual_parts: Vec<&str> = actual.split(',').map(str::trim).collect();
    let expected_parts: Vec<&str> = expected.split(',').map(str::trim).collect();
    if actual_parts.len() != expected_parts.len() {
        // Raw profile settings keep every nozzle variant; the probe's full config
        // carries only the active variant per extruder.
        for right in &expected_parts {
            assert!(
                actual_parts.iter().any(|left| same_token(left, right)),
                "{label}: {key} {actual} misses {right} from {expected}"
            );
        }
        return;
    }
    for (at, (left, right)) in actual_parts.iter().zip(&expected_parts).enumerate() {
        assert!(
            same_token(left, right),
            "{label}: {key}[{at}] {left} vs {right}"
        );
    }
}

pub(super) fn check_pa_settings(
    session: &PlaterSession,
    edits: &ares_core::CalibrationPresetEdits,
    expected: &serde_json::Value,
    presets: &Presets,
    label: &str,
) {
    let overrides = edits.with_overrides(ConfigOverrides::default()).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let profile = runtime
        .block_on(
            session.profile_settings(GuiProfileSliceRequest(ProfileSliceRequest {
                filename: "tower_with_seam.drc",
                catalog_json: &presets.catalog,
                selection_json: &presets.selection,
                plate: None,
                overrides: &overrides,
                placement: Placement::None,
            })),
        )
        .unwrap();
    let actual = serde_json::to_value(&profile).unwrap();
    let token = |value: &serde_json::Value| -> String {
        match value {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Array(items) => items
                .iter()
                .map(|item| item.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
                .join(","),
            other => other.to_string(),
        }
    };
    for (key, expected) in expected.as_object().unwrap() {
        let expected = expected.as_str().unwrap();
        let actual = token(&actual[key]);
        let expected_parts: Vec<&str> = expected.split(',').map(str::trim).collect();
        let actual_parts: Vec<&str> = actual.split(',').map(str::trim).collect();
        if numeric_tokens(&expected_parts) && numeric_tokens(&actual_parts) {
            assert_numeric_tokens(&actual, expected, label, key);
        } else {
            assert_eq!(actual, expected, "{label}: {key}");
        }
    }
}

fn probe_pa_settings(
    presets: &Presets,
    label: &str,
) -> (
    PlaterSession,
    ares_core::CalibrationPresetEdits,
    serde_json::Value,
) {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        panic!("{label}: calibration probe is required");
    };
    let drc_path = resources().join("calib/pressure_advance/tower_with_seam.drc");
    let drc = std::fs::read(&drc_path).unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-pa-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let base = root.join("base.3mf");
    std::fs::write(&base, base_project(presets)).unwrap();
    let args = ["0", "0.05", base.to_str().unwrap()];
    let (probe_result, _) = run_probe(&probe, "pa_prepare", &args, Some("0.002"), &root);
    let expected = probe_result["prepare"]["config"].clone();
    let base_overrides = ConfigOverrides::default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let (session, edits) = runtime
        .block_on(PlaterSession::calibrate_pressure_advance(
            drc,
            GuiProfileSliceRequest(ProfileSliceRequest {
                filename: "tower_with_seam.drc",
                catalog_json: &presets.catalog,
                selection_json: &presets.selection,
                plate: None,
                overrides: &base_overrides,
                placement: Placement::None,
            }),
            CalibParams {
                mode: CalibMode::PaTower,
                start: 0.0,
                end: 0.05,
                step: 0.002,
                ..CalibParams::default()
            },
        ))
        .unwrap();
    (session, edits, expected)
}

#[test]
fn pressure_advance_two_slots_with_the_same_preset_match_probe() {
    let base = presets("Creality", "Creality Ender-3 0.4 nozzle");
    let presets = with_filaments(&base, &["Generic PLA @Creality", "Generic PLA @Creality"]);
    let (session, edits, expected) = probe_pa_settings(&presets, "same-preset");
    check_pa_settings(&session, &edits, &expected, &presets, "same-preset");
}

#[test]
fn pressure_advance_two_presets_match_probe() {
    let base = presets("Creality", "Creality Ender-3 0.4 nozzle");
    let presets = with_filaments(&base, &["eSUN PLA-CF @K2 Plus-all", "CR-PLA @CR-M4 SE-all"]);
    let (session, edits, expected) = probe_pa_settings(&presets, "two-presets");
    check_pa_settings(&session, &edits, &expected, &presets, "two-presets");
}

fn slice_pa(
    session: &mut PlaterSession,
    presets: &Presets,
    edits: &ares_core::CalibrationPresetEdits,
) -> String {
    let overrides = edits.with_overrides(ConfigOverrides::default()).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let gcode = runtime
        .block_on(ares_core::slice_plater_with_profiles(
            session,
            request(presets, &overrides),
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap()
        .gcode;
    String::from_utf8(gcode).unwrap()
}

#[test]
fn add_model_ends_calibration_mode_but_clone_keeps_it() {
    let drc_path = resources().join("calib/pressure_advance/tower_with_seam.drc");
    assert!(
        drc_path.is_file(),
        "missing calibration model: {}",
        drc_path.display()
    );
    let drc = std::fs::read(&drc_path).unwrap();
    let cube = std::fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    let presets = presets("Creality", "Creality Ender-3 0.4 nozzle");
    let base_overrides = ConfigOverrides::default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let calibrate = || {
        runtime
            .block_on(PlaterSession::calibrate_pressure_advance(
                drc.clone(),
                request(&presets, &base_overrides),
                CalibParams {
                    mode: CalibMode::PaTower,
                    start: 0.0,
                    end: 0.05,
                    step: 0.002,
                    ..CalibParams::default()
                },
            ))
            .unwrap()
    };
    let (mut session, edits) = calibrate();
    assert!(slice_pa(&mut session, &presets, &edits).contains("Override pressure advance value"));

    let (mut added, added_edits) = calibrate();
    let loaded = ares_core::read_model_file("cube10.stl", &cube).unwrap();
    added
        .add_model_file(loaded, ares_core::ModelFileDecisions::default(), false)
        .unwrap();
    assert!(
        !slice_pa(&mut added, &presets, &added_edits).contains("Override pressure advance value")
    );

    let (mut cloned, cloned_edits) = calibrate();
    let mut clipboard = ares_core::Clipboard::default();
    cloned
        .clone_objects(&[(0, 0)], 1, None, &mut clipboard)
        .unwrap();
    assert!(
        slice_pa(&mut cloned, &presets, &cloned_edits).contains("Override pressure advance value")
    );
}
