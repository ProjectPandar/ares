use std::{fs, path::Path};

use serde_json::{Value, json};

use super::{GCODE, invoke, read_members};
use crate::{OrcaRunner, golden::compare_ordered_bytes_generator_only};

const PROJECT_SETTINGS: &str = "Metadata/project_settings.config";

// DynamicPrintConfig::normalize_fdm in PrintConfig.cpp.
const FEATURE_FILAMENT_IDS: [&str; 6] = [
    "sparse_infill_filament_id",
    "outer_wall_filament_id",
    "inner_wall_filament_id",
    "internal_solid_filament_id",
    "top_surface_filament_id",
    "bottom_surface_filament_id",
];
const NORMALIZED_KEYS: [&str; 10] = [
    "extruder",
    "retract_when_changing_layer",
    "wall_loops",
    "alternate_extra_wall",
    "top_shell_layers",
    "sparse_infill_density",
    "resolution",
    "enable_prime_tower",
    "independent_support_layer_height",
    "enable_long_retraction_when_cut",
];

// filament_extruder_override_keys in PrintConfig.cpp.
const FILAMENT_OVERRIDES: [&str; 19] = [
    "filament_retraction_length",
    "filament_z_hop",
    "filament_z_hop_types",
    "filament_retract_lift_above",
    "filament_retract_lift_below",
    "filament_retract_lift_enforce",
    "filament_retraction_speed",
    "filament_deretraction_speed",
    "filament_retract_restart_extra",
    "filament_retraction_minimum_travel",
    "filament_retract_length_toolchange",
    "filament_retract_restart_extra_toolchange",
    "filament_wipe_distance",
    "filament_retract_when_changing_layer",
    "filament_wipe",
    "filament_retract_before_wipe",
    "filament_retract_after_wipe",
    "filament_long_retractions_when_cut",
    "filament_retraction_distances_when_cut",
];

#[test]
fn sliced_spiral_project_disables_layer_change_retraction() {
    compare(
        include_bytes!("../../../../../tests/parity/effective-project-settings/spiral-stock.3mf"),
        Case::Spiral,
    );
}

#[test]
fn sliced_spiral_project_normalizes_wall_infill_and_resolution() {
    compare(
        include_bytes!(
            "../../../../../tests/parity/effective-project-settings/spiral-with-wall-and-infill.3mf"
        ),
        Case::SpiralWithWallAndInfill,
    );
}

#[test]
fn legacy_extruder_fills_feature_filament_ids_in_both_exports() {
    compare(
        include_bytes!(
            "../../../../../tests/parity/effective-project-settings/legacy-extruder.3mf"
        ),
        Case::LegacyExtruder,
    );
}

#[test]
fn sliced_non_spiral_project_preserves_explicit_nil_overrides() {
    compare(
        include_bytes!("../../../../../tests/parity/effective-project-settings/non-spiral.3mf"),
        Case::NonSpiral,
    );
}

#[derive(Clone, Copy)]
enum Case {
    Spiral,
    SpiralWithWallAndInfill,
    LegacyExtruder,
    NonSpiral,
}

fn compare(input: &[u8], case: Case) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let native = runner.bin();
    let ares = Path::new(env!("CARGO_BIN_EXE_ares"));
    let outputs = [("native", native.as_path()), ("ares", ares)];
    let mut mismatches = Vec::new();
    if matches!(case, Case::LegacyExtruder) {
        let [native, ares] = outputs.map(|(side, bin)| {
            let cwd = root.join(side).join("settings").join("cwd");
            run(bin, &cwd, &["--export-settings", "settings.json"], input);
            serde_json::from_slice(&fs::read(cwd.join("settings.json")).unwrap()).unwrap()
        });
        assert_native_settings(&native, case);
        compare_settings("settings.json", &native, &ares, &mut mismatches);
    }
    let [(native, native_gcode), (ares, ares_gcode)] = outputs.map(|(side, bin)| {
        let cwd = root.join(side).join("sliced").join("cwd");
        run(
            bin,
            &cwd,
            &["--slice", "1", "--export-3mf", "output.3mf"],
            input,
        );
        let members = read_members(&cwd.join("output.3mf"));
        let payload = |name| {
            &members
                .iter()
                .find(|entry| entry.name == name)
                .unwrap()
                .bytes
        };
        (
            serde_json::from_slice(payload(PROJECT_SETTINGS)).unwrap(),
            payload(GCODE).clone(),
        )
    });
    assert_native_settings(&native, case);
    compare_settings(PROJECT_SETTINGS, &native, &ares, &mut mismatches);
    if let Err(diff) = compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode) {
        mismatches.push(format!("{GCODE}: {diff}"));
    }
    assert!(
        mismatches.is_empty(),
        "export differs in {root:?}:\n{}",
        mismatches.join("\n")
    );
}

fn run(bin: &Path, cwd: &Path, args: &[&str], input: &[u8]) {
    fs::create_dir_all(cwd).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    assert_eq!(
        invoke(bin, cwd, &[args, &["input.3mf"]].concat()),
        Some(0),
        "export failed in {cwd:?}"
    );
}

fn assert_native_settings(settings: &Value, case: Case) {
    let non_spiral = matches!(case, Case::NonSpiral);
    for key in FILAMENT_OVERRIDES {
        let slot = if key == "filament_retract_when_changing_layer" && !non_spiral {
            "0"
        } else {
            "nil"
        };
        assert_eq!(settings[key], json!([slot]), "Native {key}");
    }
    assert_eq!(settings["retract_when_changing_layer"], json!(["0"]));
    assert!(settings.get("extruder").is_none());
    if matches!(case, Case::LegacyExtruder) {
        for key in FEATURE_FILAMENT_IDS {
            assert_eq!(settings[key], "2", "Native {key}");
        }
    }
    if matches!(case, Case::SpiralWithWallAndInfill) {
        for (key, value) in [
            ("wall_loops", "1"),
            ("alternate_extra_wall", "0"),
            ("top_shell_layers", "0"),
            ("sparse_infill_density", "0%"),
            ("resolution", "0.001"),
            ("enable_prime_tower", "1"),
            ("independent_support_layer_height", "1"),
        ] {
            assert_eq!(settings[key], value, "Native {key}");
        }
    }
}

fn compare_settings(route: &str, native: &Value, ares: &Value, mismatches: &mut Vec<String>) {
    for key in NORMALIZED_KEYS
        .into_iter()
        .chain(FEATURE_FILAMENT_IDS)
        .chain(FILAMENT_OVERRIDES)
    {
        let expected = native.get(key);
        let actual = ares.get(key);
        if expected != actual {
            mismatches.push(format!(
                "{route} {key}: Native {expected:?}, Ares {actual:?}"
            ));
        }
    }
}
