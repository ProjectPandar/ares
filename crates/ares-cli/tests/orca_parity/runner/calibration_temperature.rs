//! Temperature-tower calibration G-code hooks against the pinned-source
//! headless probe (`Print::set_calib_params` + `Print::process` +
//! `Print::export_gcode`). The probe shares the saved 3MF with Ares; the
//! calibration parameters enter only the live slice context.

use std::path::PathBuf;
use std::process::Command;

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, GuiProfileSliceRequest, Placement,
    PlaterSession, ProfileSliceRequest, SlicerContext,
};
use serde_json::{Value, json};

use super::{
    calibration_temperature_prepare::probe_project, profile_entry::plater_archive::rewrite_archive,
    repo_root,
};

const CUBE: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");
const TOWER: &[u8] =
    include_bytes!("../../../../../tests/parity/arachne-disconnected-loop/tower.3mf");
const DIFFERING_HEIGHTS: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-layer-object-labels/differing-heights.3mf");
const NON_BBL: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-layer-object-labels/non-bbl.3mf");
const COPIES: &[u8] =
    include_bytes!("../../../../../tests/parity/per-object-skirt-min-length/copies-0.3mf");
const BY_OBJECT: &[u8] = include_bytes!(
    "../../../../../tests/parity/by-object-filament-header/ordinary-by-object-tower.3mf"
);
const SPIRAL: &[u8] =
    include_bytes!("../../../../../tests/parity/arachne-alternate-extra-wall/spiral-on.3mf");
const TWO_COLOUR_TOWER: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/whole-cubes-on.3mf");

#[test]
fn temperature_tower_gcode_matches_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_CALIBRATION_BIN") else {
        return;
    };
    let Some(supply) = crate::runner::application::project_supply().unwrap() else {
        return;
    };
    let differing_initial = with_initial_temperature(DIFFERING_HEIGHTS, 215);
    let two_colour = without_prime_tower(TWO_COLOUR_TOWER);
    for (label, project, start, end) in [
        ("plain-cube", CUBE, 230.0, 190.0),
        ("upright-tower", TOWER, 230.0, 190.0),
        (
            "two-object-different-heights-bambu",
            DIFFERING_HEIGHTS,
            230.0,
            190.0,
        ),
        ("two-copies", COPIES, 220.0, 200.0),
        ("by-object", BY_OBJECT, 230.0, 190.0),
        ("spiral-vase", SPIRAL, 230.0, 190.0),
        ("two-colour-tower", two_colour.as_slice(), 230.0, 190.0),
        ("non-bambu", NON_BBL, 230.0, 190.0),
        ("start-equals-end", CUBE, 215.0, 215.0),
        ("start-below-end", CUBE, 190.0, 230.0),
        (
            "initial-layer-temperature-differs",
            differing_initial.as_slice(),
            230.0,
            190.0,
        ),
    ] {
        compare_case(&probe, &supply.catalog, (label, project, start, end));
    }
}

fn compare_case(
    probe: &std::path::Path,
    catalog: &str,
    (label, project, start, end): (&str, &[u8], f64, f64),
) {
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-temperature-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    std::fs::write(&input, refreshed_project(project, catalog)).unwrap();
    let data = root.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let resources = std::env::var_os("ARES_ORCA_RESOURCES_DIR")
        .map(PathBuf::from)
        .filter(|path| path.is_dir())
        .unwrap_or_else(|| repo_root().join("OrcaSlicer/resources"));
    let gcode = root.join("probe.gcode");
    let receipt = root.join("probe.json");
    let output = Command::new(probe)
        .current_dir(&root)
        .env("LC_ALL", "C")
        .env("TZ", "UTC")
        .env("ORCA_REPLAY_SEED", "0")
        .arg("temp_tower")
        .arg(start.to_string())
        .arg(end.to_string())
        .arg(&input)
        .arg(&resources)
        .arg(&data)
        .arg(&gcode)
        .arg(&receipt)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{label}: probe failed: {}\n{}",
        String::from_utf8_lossy(&output.stderr),
        std::fs::read_to_string(&receipt).unwrap_or_default()
    );
    let expected = std::fs::read(&gcode).unwrap();
    let params = CalibParams {
        mode: CalibMode::TempTower,
        start,
        end,
        ..CalibParams::default()
    };
    let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let actual = runtime
        .block_on(crate::runner::application::slice_project_plate_validated(
            project,
            metadata,
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0).with_calibration_params(params),
        ))
        .unwrap_or_else(|error| panic!("{label}: Ares failed: {error:?}"));
    if let Err(diff) = compare_generator_body(&expected, &actual) {
        panic!("{label}: {diff}\nartifacts: {root:?}");
    }
    let baseline = runtime
        .block_on(crate::runner::application::slice_project_plate_validated(
            project,
            metadata,
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap_or_else(|error| panic!("{label}: Ares baseline failed: {error:?}"));
    assert_eq!(
        config_block(&actual),
        config_block(&baseline),
        "{label}: calibration parameters leaked into the config block"
    );
    let probe_text = String::from_utf8_lossy(&expected);
    assert!(
        probe_text.contains("M104 S"),
        "{label}: probe output lacks a temperature command"
    );
}

/// Compare G-code outside the config block; the headless probe omits CLI preset
/// metadata and plater-derived layouts, which are not calibration hooks.
fn compare_generator_body(expected: &[u8], actual: &[u8]) -> Result<(), String> {
    crate::golden::compare_ordered_bytes_generator_only(
        &without_config_block(expected),
        &without_config_block(actual),
    )
}

fn without_config_block(gcode: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(gcode.len());
    let mut in_config = false;
    for line in gcode.split_inclusive(|byte| *byte == b'\n') {
        if line.starts_with(b"; CONFIG_BLOCK_START") {
            in_config = true;
        } else if line.starts_with(b"; CONFIG_BLOCK_END") {
            in_config = false;
        } else if !in_config {
            out.extend_from_slice(line);
        }
    }
    out
}

fn config_block(gcode: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut in_config = false;
    for line in gcode.split_inclusive(|byte| *byte == b'\n') {
        if line.starts_with(b"; CONFIG_BLOCK_START") {
            in_config = true;
        } else if line.starts_with(b"; CONFIG_BLOCK_END") {
            in_config = false;
        } else if in_config {
            out.extend_from_slice(line);
        }
    }
    out
}

/// The probe reads a project saved the way the CLI saves one: the project preset
/// refresh fills the missing defaults/metadata that the probe does not compose.
fn refreshed_project(project: &[u8], catalog: &str) -> Vec<u8> {
    let overrides = ConfigOverrides::default();
    let request = GuiProfileSliceRequest(ProfileSliceRequest {
        filename: "input.3mf",
        catalog_json: catalog,
        selection_json: r#"{"from_project":true,"uptodate":false}"#,
        plate: None,
        overrides: &overrides,
        placement: Placement::None,
    });
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let session = runtime
        .block_on(PlaterSession::load_with_profiles(project.to_vec(), request))
        .unwrap();
    probe_project(session.save_project_with_profiles(request).unwrap())
}

fn without_prime_tower(project: &[u8]) -> Vec<u8> {
    rewrite_archive(project, |member, text| match member {
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            settings["enable_prime_tower"] = json!("0");
            Some(settings.to_string())
        }
        _ => None,
    })
}

fn with_initial_temperature(project: &[u8], temperature: i64) -> Vec<u8> {
    rewrite_archive(project, |member, text| match member {
        "Metadata/project_settings.config" => {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            let values = settings["nozzle_temperature_initial_layer"]
                .as_array()
                .unwrap();
            let updated = values
                .iter()
                .map(|_| json!(temperature.to_string()))
                .collect::<Vec<_>>();
            settings["nozzle_temperature_initial_layer"] = Value::Array(updated);
            Some(settings.to_string())
        }
        _ => None,
    })
}
