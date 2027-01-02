//! `Plater::calib_temp` preparation compared with the pinned-source probe:
//! settings, per-object options, world geometry, saved project and complete
//! G-code. The base 3MF for the probe is the same selected-profile
//! composition loaded into the calibration session.

use std::path::{Path, PathBuf};
use std::process::Command;

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement,
    PlaterSession, ProfileSliceRequest,
};
use serde_json::{Value, json};

use super::{profile_entry::plater_archive::rewrite_archive, profile_entry::vendor, repo_root};
use crate::presets::VendorProfiles;

#[path = "calibration_temperature_prepare/checks.rs"]
mod checks;
pub(crate) use checks::{check_object_config, check_settings, close, compare_geometry};

const CUBE_STL: &[u8] = include_bytes!("../../../../../tests/parity/cube10.stl");

pub(super) struct Presets {
    pub(super) catalog: String,
    pub(super) selection: String,
}

pub(super) fn presets(vendor_name: &str, machine: &str) -> Presets {
    let root = repo_root().join("OrcaSlicer/resources/profiles");
    let profiles = VendorProfiles::load(&root, vendor_name).unwrap();
    let process = profiles.compatible_process(machine).unwrap();
    let filament = profiles.compatible_filament(machine).unwrap();
    Presets {
        catalog: json!({
            "vendors": [vendor(&root, "OrcaFilamentLibrary"), vendor(&root, vendor_name)],
            "imports": [],
        })
        .to_string(),
        selection: json!({"machine": machine, "process": process, "filaments": [filament]})
            .to_string(),
    }
}

pub(super) fn base_project(presets: &Presets) -> Vec<u8> {
    let overrides = ConfigOverrides::default();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "cube10.stl",
        catalog_json: &presets.catalog,
        selection_json: &presets.selection,
        plate: Some(1),
        overrides: &overrides,
        placement: Placement::Center,
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let session = runtime
        .block_on(PlaterSession::load_with_profiles(
            CUBE_STL.to_vec(),
            request,
        ))
        .unwrap();
    session.save_project_with_profiles(request).unwrap()
}

/// The probe builds its config from `DynamicPrintConfig::full_print_config()` plus the
/// saved project; the preset metadata key `plugins` is only added by a preset bundle, so
/// keep the probe's copy in the project as the CLI-loaded project carries it.
pub(super) fn probe_project(project: Vec<u8>) -> Vec<u8> {
    rewrite_archive(&project, |member, text| match member {
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            if settings.get("plugins").is_none() {
                settings["plugins"] = json!([]);
                return Some(settings.to_string());
            }
            None
        }
        _ => None,
    })
}

pub(super) fn colour_overrides(session: &PlaterSession) -> ConfigOverrides {
    let settings = session.project().settings();
    let value = json!({
        "filament_colour": settings.filament.gcode.filament_colour.0,
        "filament_multi_colour": settings.project.preset.filament_multi_colour.0,
    });
    ConfigOverrides::from_json(value.to_string().as_bytes()).unwrap()
}

pub(super) fn resources() -> PathBuf {
    repo_root().join("OrcaSlicer/resources")
}

pub(super) fn run_probe(
    probe: &Path,
    mode: &str,
    args: &[&str],
    extra: Option<&str>,
    root: &Path,
) -> (Value, Vec<u8>) {
    let gcode = root.join("probe.gcode");
    let receipt = root.join("probe.json");
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let output = Command::new(probe)
        .current_dir(root)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .env("ORCA_REPLAY_SEED", "0")
        .arg(mode)
        .args(args)
        .arg(resources())
        .arg(&data)
        .arg(&gcode)
        .arg(&receipt)
        .args(extra)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "probe {mode} failed: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        std::fs::read_to_string(&receipt).unwrap_or_default()
    );
    let value: Value = serde_json::from_slice(&std::fs::read(&receipt).unwrap()).unwrap();
    let bytes = std::fs::read(&gcode).unwrap();
    (value, bytes)
}

#[test]
fn temperature_tower_preparation_matches_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let drc = resources().join("calib/temperature_tower/temperature_tower.drc");
    if !drc.is_file() {
        return;
    }
    let drc_bytes = std::fs::read(&drc).unwrap();
    let cases = [
        (
            "ender-3-0.4-range",
            "Creality",
            "Creality Ender-3 0.4 nozzle",
            230.0,
            190.0,
            true,
        ),
        (
            "ender-3-0.6-scale",
            "Creality",
            "Creality Ender-3 0.6 nozzle",
            230.0,
            190.0,
            true,
        ),
        (
            "ender-3-0.6-no-resize",
            "Creality",
            "Creality Ender-3 0.6 nozzle",
            230.0,
            190.0,
            false,
        ),
        (
            "upper-no-cut",
            "Creality",
            "Creality Ender-3 0.4 nozzle",
            230.0,
            150.0,
            true,
        ),
        (
            "lower-no-cut",
            "Creality",
            "Creality Ender-3 0.4 nozzle",
            500.0,
            395.0,
            true,
        ),
        (
            "top-block-cut",
            "Creality",
            "Creality Ender-3 0.4 nozzle",
            155.0,
            155.0,
            true,
        ),
    ];
    for (label, vendor_name, machine, start, end, resize) in cases {
        let presets = presets(vendor_name, machine);
        let root = tempfile::Builder::new()
            .prefix(&format!("calibration-prepare-{label}-"))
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
        let resize_flag = if resize { "1" } else { "0" };
        let (probe_result, _) =
            run_probe(&probe, "temp_prepare", &args_ref, Some(resize_flag), &root);
        let expected = &probe_result["prepare"];

        let params = CalibParams {
            mode: CalibMode::TempTower,
            start,
            end,
            nozzle_based_resize: resize,
            ..CalibParams::default()
        };
        let base_overrides = ConfigOverrides::default();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (session, edits) = runtime
            .block_on(PlaterSession::calibrate_temperature(
                drc_bytes.clone(),
                GuiProfileSliceRequest(ProfileSliceRequest {
                    filename: "temperature_tower.drc",
                    catalog_json: &presets.catalog,
                    selection_json: &presets.selection,
                    plate: None,
                    overrides: &base_overrides,
                    placement: Placement::None,
                }),
                params,
            ))
            .unwrap();
        check_settings(&session, &edits, &expected["settings"], label);
        check_object_config(&session, &expected["object_config"], label);
        compare_geometry(&session, &expected["geometry"], label);

        let overrides = edits.with_overrides(colour_overrides(&session)).unwrap();
        let save_request = GuiProfileSliceRequest(ProfileSliceRequest {
            filename: "temperature_tower.drc",
            catalog_json: &presets.catalog,
            selection_json: &presets.selection,
            plate: None,
            overrides: &overrides,
            placement: Placement::None,
        });
        let prepared = session.save_project_with_profiles(save_request).unwrap();
        std::fs::write(root.join("prepared.3mf"), &prepared).unwrap();
        let runner = crate::OrcaRunner::from_env()
            .unwrap()
            .expect("official OrcaSlicer binary is required for prepared G-code parity");
        let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
        crate::runner::native_api_cli::NativeCase::slice(
            &runner,
            &prepared,
            &format!("calibration-prepare-{label}-"),
        )
        .compare(metadata);
    }
}
