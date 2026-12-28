//! Temperature-tower calibration G-code hooks against the pinned-source
//! headless probe (`Print::set_calib_params` + `Print::process` +
//! `Print::export_gcode`). The probe shares the saved 3MF with Ares; the
//! calibration parameters enter only the live slice context.

use std::path::PathBuf;
use std::process::Command;

use ares_core::{
    CalibMode, CalibParams, ConfigOverrides, GenerationMetadata, SlicerContext,
    slice_project_plate_validated,
};
use serde_json::{Value, json};

use super::{profile_entry::plater_archive::rewrite_archive, repo_root};

const CUBE: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");
const TOWER: &[u8] =
    include_bytes!("../../../../../tests/parity/arachne-disconnected-loop/tower.3mf");
const DIFFERING_HEIGHTS: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-layer-object-labels/differing-heights.3mf");
const NON_BBL: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-layer-object-labels/non-bbl.3mf");
const COPIES: &[u8] = include_bytes!("../../../../../tests/parity/belt-placement/staggered.3mf");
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
    let differing_initial = with_initial_temperature(DIFFERING_HEIGHTS, 215);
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
        ("two-colour-tower", TWO_COLOUR_TOWER, 230.0, 190.0),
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
        compare_case(&probe, label, project, start, end);
    }
}

fn compare_case(probe: &std::path::Path, label: &str, project: &[u8], start: f64, end: f64) {
    let root = tempfile::Builder::new()
        .prefix(&format!("calibration-temperature-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    std::fs::write(&input, project).unwrap();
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
    };
    let metadata = GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    let actual = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(slice_project_plate_validated(
            project,
            metadata,
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0).with_calibration_params(params),
        ))
        .unwrap_or_else(|error| panic!("{label}: Ares failed: {error:?}"));
    if let Err(diff) = crate::golden::compare_ordered_bytes_generator_only(&expected, &actual) {
        panic!("{label}: {diff}\nartifacts: {root:?}");
    }
    let probe_text = String::from_utf8_lossy(&expected);
    assert!(
        probe_text.contains("M104 S"),
        "{label}: probe output lacks a temperature command"
    );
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
