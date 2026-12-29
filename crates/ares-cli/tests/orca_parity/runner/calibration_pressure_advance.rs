//! `Plater::calib_pa` PA Tower preparation compared with the pinned-source
//! probe: prepared object options, geometry and complete G-code.

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Nullable,
    Placement, PlaterSession, ProfileSliceRequest, SlicerContext,
};
use serde_json::json;

use super::{
    calibration_temperature_prepare::{
        Presets, base_project, check_object_config, compare_geometry, presets, resources, run_probe,
    },
    profile_entry::vendor,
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
    if !drc_path.is_file() {
        return;
    }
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
        let session = runtime
            .block_on(PlaterSession::calibrate_pressure_advance(
                drc.clone(),
                request(&presets, &overrides),
                params,
            ))
            .unwrap();
        check_object_config(&session, &expected["object_config"], label);
        compare_geometry(&session, &expected["geometry"], label);
        let actual = runtime
            .block_on(ares_core::slice_plater_with_profiles(
                &session,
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

fn custom_presets(
    machine: &str,
    process: &str,
    filaments: &[&str],
    imports: serde_json::Value,
) -> Presets {
    let root = repo_root().join("OrcaSlicer/resources/profiles");
    Presets {
        catalog: json!({
            "vendors": [vendor(&root, "OrcaFilamentLibrary"), vendor(&root, "Creality")],
            "imports": [{"profiles": imports}],
        })
        .to_string(),
        selection: json!({"machine": machine, "process": process, "filaments": filaments})
            .to_string(),
    }
}

fn drc_bytes() -> Option<Vec<u8>> {
    let path = resources().join("calib/pressure_advance/tower_with_seam.drc");
    path.is_file().then(|| std::fs::read(path).unwrap())
}

#[test]
fn pressure_advance_edits_every_slot_with_the_same_filament_preset() {
    let Some(drc) = drc_bytes() else {
        return;
    };
    let presets = custom_presets(
        "Creality Ender-3 0.4 nozzle",
        "0.20mm Standard @Creality Ender3 0.4",
        &["Generic PLA @Creality", "Generic PLA @Creality"],
        json!([]),
    );
    let overrides = ConfigOverrides::default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let session = runtime
        .block_on(PlaterSession::calibrate_pressure_advance(
            drc,
            GuiProfileSliceRequest(ProfileSliceRequest {
                filename: "tower_with_seam.drc",
                catalog_json: &presets.catalog,
                selection_json: &presets.selection,
                plate: None,
                overrides: &overrides,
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
    let slow_down = &session
        .project()
        .settings()
        .filament
        .print
        .slow_down_layer_time
        .0;
    assert_eq!(slow_down.len(), 2);
    assert!(slow_down.iter().all(|value| value.0 == 1.0));
}

#[test]
fn pressure_advance_speed_reads_only_the_first_filament_preset() {
    let Some(drc) = drc_bytes() else {
        return;
    };
    let presets = custom_presets(
        "Creality Ender-3 0.4 nozzle",
        "0.20mm Standard @Creality Ender3 0.4",
        &["Slot One", "Slot Two"],
        json!([
            {
                "type": "filament",
                "name": "Slot One",
                "inherits": "Generic PLA @Creality",
                "from": "user",
                "instantiation": "true",
                "filament_settings_id": ["Slot One"],
                "filament_id": "P709",
                "filament_extruder_variant": ["Bowden Standard"],
                "filament_max_volumetric_speed": ["11"]
            },
            {
                "type": "filament",
                "name": "Slot Two",
                "inherits": "Generic PLA @Creality",
                "from": "user",
                "instantiation": "true",
                "filament_settings_id": ["Slot Two"],
                "filament_id": "P710",
                "filament_extruder_variant": ["Direct Drive Standard"],
                "filament_max_volumetric_speed": ["20"]
            }
        ]),
    );
    let overrides = ConfigOverrides::default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let session = runtime
        .block_on(PlaterSession::calibrate_pressure_advance(
            drc,
            GuiProfileSliceRequest(ProfileSliceRequest {
                filename: "tower_with_seam.drc",
                catalog_json: &presets.catalog,
                selection_json: &presets.selection,
                plate: None,
                overrides: &overrides,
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
    let speed = match session
        .project()
        .settings()
        .process
        .region
        .outer_wall_speed
        .0[0]
    {
        Nullable::Value(value) => value.0,
        Nullable::Nil => panic!("outer_wall_speed is nil"),
    };
    assert!((100.0..200.0).contains(&speed), "speed was {speed}");
}
