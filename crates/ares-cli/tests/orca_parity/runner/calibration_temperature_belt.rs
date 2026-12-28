//! Belt temperature calibration preparation (Standard sectioned tower and
//! Overhang provini row) against the pinned-source probe: prepared settings,
//! object configs/geometry, plate custom G-code and complete slice output.

use std::path::Path;

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement,
    PlaterSession, ProfileSliceRequest, SlicerContext, gcode_processor::CustomGCodeType,
};
use serde_json::Value;

use super::calibration_temperature_prepare::{
    Presets, base_project, check_object_config, check_settings, close, compare_geometry, presets,
    probe_project, resources, run_probe,
};

fn presets_for_belt() -> Presets {
    presets("IdeaFormer", "IdeaFormer IR3 V2 0.4 nozzle")
}

fn request<'a>(
    presets: &'a Presets,
    filename: &'a str,
    overrides: &'a ConfigOverrides,
) -> GuiProfileSliceRequest<'a> {
    GuiProfileSliceRequest(ProfileSliceRequest {
        filename,
        catalog_json: &presets.catalog,
        selection_json: &presets.selection,
        plate: None,
        overrides,
        placement: Placement::None,
    })
}

fn check_configs(session: &PlaterSession, expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        session.project().objects().len(),
        expected.len(),
        "{label}: object count"
    );
    for (index, expected) in expected.iter().enumerate() {
        let actual = session.project().object_options(index);
        for (key, value) in expected.as_object().unwrap() {
            assert_eq!(
                actual.get(key).map(String::as_str),
                Some(value.as_str().unwrap()),
                "{label}: object {index} option {key}"
            );
        }
    }
}

fn check_custom_gcodes(session: &PlaterSession, expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    let info = session
        .project()
        .plates_custom_gcodes()
        .get(&0)
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        info.gcodes.len(),
        expected.len(),
        "{label}: custom gcode count"
    );
    for (item, expected) in info.gcodes.iter().zip(expected) {
        assert_eq!(item.kind, CustomGCodeType::Custom, "{label}: kind");
        assert_eq!(item.extruder, expected["extruder"].as_i64().unwrap() as i32);
        assert_eq!(item.color, expected["color"].as_str().unwrap());
        assert_eq!(item.extra, expected["extra"].as_str().unwrap());
        assert!(
            close(item.print_z, expected["print_z"].as_f64().unwrap(), 1e-9),
            "{label}: print_z {} vs {}",
            item.print_z,
            expected["print_z"]
        );
    }
    if expected.is_empty() {
        assert!(info.gcodes.is_empty(), "{label}: expected no custom gcodes");
    }
}

struct SliceCase<'a> {
    probe: &'a Path,
    presets: &'a Presets,
    filename: &'a str,
    probe_mode: &'a str,
    probe_args: &'a [&'a str],
    label: &'a str,
    root: &'a Path,
}

fn compare_slice(session: &PlaterSession, case: &SliceCase<'_>) {
    let SliceCase {
        probe,
        presets,
        filename,
        probe_mode,
        probe_args,
        label,
        root,
    } = *case;
    let overrides = ConfigOverrides::default();
    let saved = session
        .save_project_with_profiles(request(presets, filename, &overrides))
        .unwrap();
    let saved_path = root.join("prepared.3mf");
    std::fs::write(&saved_path, probe_project(saved)).unwrap();
    let args = [probe_args[0], probe_args[1], saved_path.to_str().unwrap()];
    let (_, expected) = run_probe(probe, probe_mode, &args, None, &root.join("slice"));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let actual = runtime
        .block_on(ares_core::slice_plater_with_profiles(
            session,
            request(presets, filename, &overrides),
            true,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            SlicerContext::new(0),
        ))
        .unwrap();
    if let Err(diff) = crate::golden::compare_ordered_bytes_generator_only(&expected, &actual.gcode)
    {
        panic!("{label}: G-code diff: {diff}\nartifacts: {root:?}");
    }
}

#[test]
fn belt_temperature_preparation_matches_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let drc_path = resources().join("calib/temperature_tower/temperature_tower.drc");
    let overhang_path = resources().join("calib/temperature_tower/belt_temp_tower_230_190.stl");
    if !drc_path.is_file() || !overhang_path.is_file() {
        return;
    }
    let drc = std::fs::read(&drc_path).unwrap();
    let overhang = std::fs::read(&overhang_path).unwrap();
    let presets = presets_for_belt();
    let overrides = ConfigOverrides::default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for (label, model, filename, probe_mode, probe_slice_mode, test_model) in [
        (
            "belt-standard",
            drc.as_slice(),
            "temperature_tower.drc",
            "belt_standard",
            "temp_tower",
            0,
        ),
        (
            "belt-overhang",
            overhang.as_slice(),
            "belt_temp_tower_230_190.stl",
            "belt_overhang",
            "none",
            1,
        ),
    ] {
        let root = tempfile::Builder::new()
            .prefix(&format!("calibration-belt-{label}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap()
            .keep();
        let base = root.join("base.3mf");
        std::fs::write(&base, base_project(&presets)).unwrap();
        let args = [
            "230".to_owned(),
            "190".to_owned(),
            base.to_str().unwrap().to_owned(),
        ];
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (probe_result, _) = run_probe(&probe, probe_mode, &args, None, &root);
        let expected = &probe_result["prepare"];
        let params = CalibParams {
            mode: CalibMode::TempTower,
            start: 230.0,
            end: 190.0,
            test_model,
            ..CalibParams::default()
        };
        let session = runtime
            .block_on(PlaterSession::calibrate_temperature(
                model.to_vec(),
                request(&presets, filename, &overrides),
                params,
            ))
            .unwrap();
        check_settings(&session, &expected["settings"], label);
        if test_model == 1 {
            check_object_config(&session, &expected["object_config"], label);
        } else {
            check_configs(&session, &expected["object_configs"], label);
        }
        compare_geometry(&session, &expected["geometry"], label);
        check_custom_gcodes(&session, &expected["custom_gcodes"], label);
        compare_slice(
            &session,
            &SliceCase {
                probe: &probe,
                presets: &presets,
                filename,
                probe_mode: probe_slice_mode,
                probe_args: &["230", "190", ""],
                label,
                root: &root,
            },
        );
    }
}
