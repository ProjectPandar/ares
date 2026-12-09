use std::fs;

use serde_json::{Map, Value, json};

use super::Witness;
use crate::object_emission_cases::belt_print::{
    self, ARGS, OrcaRunner, rejects_project, rewrite_project, run_ares, stages,
};

const STANDARD: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-heads-standard.3mf");
const STOCK: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-placement/independent-heads-stock.3mf");
const MATRIX_ERROR: &str = "Flush volumes matrix do not match to the correct size!";

#[test]
fn prints_with_both_independent_belt_heads() {
    compare("belt-independent-heads", STANDARD);
}

#[test]
fn prints_with_both_independent_heads_on_stock_belt_settings() {
    compare("belt-independent-heads-stock", STOCK);
}

#[test]
fn independent_heads_reject_a_wrong_size_matrix_without_a_rebuild_trigger() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt matrix rejection requires Native OrcaSlicer");
        return;
    };
    let input = edited(&[
        ("flush_volumes_matrix", json!(["0", "280", "280", "0"])),
        ("flush_multiplier", json!(["0.3", "1"])),
    ]);
    let work = runner.work_dir();
    let out = work.join("out");
    fs::create_dir(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap_err()
    .captured
    .unwrap();
    assert!(!out.join("plate_1.gcode").exists(), "{work:?}");
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -100, "{work:?}");
    assert!(
        [&native.stdout, &native.stderr]
            .iter()
            .any(|log| String::from_utf8_lossy(log).contains(MATRIX_ERROR)),
        "Native did not reject the flush matrix in {work:?}"
    );
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let actual = run_ares(work);
    assert!(!actual.status.success(), "{work:?}");
    assert!(!out.join("plate_1.gcode").exists(), "{work:?}");
    assert_eq!(
        String::from_utf8_lossy(&actual.stderr).trim(),
        format!("Error: {MATRIX_ERROR}"),
        "{work:?}"
    );
}

#[test]
fn rejects_clustered_or_incomplete_belt_head_columns() {
    for (key, value) in [
        ("extruder_max_nozzle_count", json!(["2"])),
        ("nozzle_volume_type", json!(["Standard"])),
    ] {
        rejects_project(Some("materials"), edited(&[(key, value)]));
    }
}

#[test]
fn independent_heads_reject_nonstatic_filament_assignments() {
    rejects_project(
        Some("materials"),
        edited(&[("enable_filament_dynamic_map", json!("1"))]),
    );

    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("plate Manual mode requires Native OrcaSlicer");
        return;
    };
    let input = rewrite_project(
        &edited(&[("filament_map", json!(["1", "2"]))]),
        |member, bytes| {
            if member != "Metadata/model_settings.config" {
                return bytes;
            }
            let xml = std::str::from_utf8(&bytes).unwrap();
            let saved_mode = r#"key="filament_map_mode" value="Auto For Flush""#;
            assert!(xml.contains(saved_mode));
            xml.replacen(saved_mode, r#"key="filament_map_mode" value="Manual""#, 1)
                .into_bytes()
        },
    );
    let work = runner.work_dir();
    let out = work.join("out");
    fs::create_dir(&out).unwrap();
    fs::write(work.join("input.3mf"), &input).unwrap();
    stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        work,
    )
    .unwrap();
    let native = fs::read_to_string(out.join("plate_1.gcode")).unwrap();
    assert!(
        native
            .lines()
            .any(|line| line == "; filament_map_mode = Manual"),
        "Native did not select the plate's Manual mode in {work:?}"
    );
    rejects_project(Some("materials"), input);
}

#[test]
fn independent_heads_reject_support_or_brim() {
    for edits in [
        &[("enable_support", json!("1"))][..],
        &[("enforce_support_layers", json!("2"))],
        &[
            ("brim_type", json!("outer_only")),
            ("brim_width", json!("4")),
        ],
    ] {
        rejects_project(Some("materials"), edited(edits));
    }
}

#[test]
fn independent_heads_reject_mixed_filaments() {
    let input = rewrite_project(STANDARD, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        add_mixed_slot(&mut config);
        serde_json::to_vec(&config).unwrap()
    });
    rejects_project(Some("materials"), input);
}

#[test]
fn independent_heads_reject_active_belt_purge() {
    let input = rewrite_project(
        &edited(&[("enable_belt_purge_tower", json!("1"))]),
        |member, bytes| {
            if member != "Metadata/model_settings.config" {
                return bytes;
            }
            let xml = std::str::from_utf8(&bytes).unwrap();
            xml.replacen(
                "<object id=\"4\">",
                "<object id=\"4\"><metadata key=\"belt_purge_tower_object\" value=\"1\"/>",
                1,
            )
            .into_bytes()
        },
    );
    rejects_project(Some("materials"), input);
}

fn compare(label: &str, input: &[u8]) {
    belt_print::compare_project_with_native(label, input.to_vec(), |native| {
        let witness = Witness::of(native);
        assert_eq!(witness.selections(), [1, 0]);
        assert_eq!(witness.tools("Outer wall"), [0, 1]);
        for entry in [
            "; filament_map = 1,2",
            "; filament_nozzle_map = 0,1",
            "; flush_multiplier = 0.3,1",
            "; flush_volumes_matrix = 0,71,118,0,0,237,393,0",
        ] {
            assert!(native.lines().any(|line| line == entry), "missing {entry}");
        }
    });
}

fn add_mixed_slot(config: &mut Map<String, Value>) {
    // Preset.cpp's filament options that use other prefixes. Leave printer vectors alone.
    const FILAMENT_COLUMNS: &[&str] = &[
        "activate_air_filtration",
        "activate_air_filtration_during_print",
        "activate_air_filtration_on_completion",
        "activate_chamber_temp_control",
        "adaptive_pressure_advance",
        "adaptive_pressure_advance_bridges",
        "adaptive_pressure_advance_model",
        "adaptive_pressure_advance_overhangs",
        "additional_cooling_fan_speed",
        "additional_fan_full_speed_layer",
        "chamber_minimal_temperature",
        "chamber_temperature",
        "close_additional_fan_first_x_layers",
        "close_fan_the_first_x_layers",
        "complete_print_exhaust_fan_speed",
        "cool_plate_temp",
        "cool_plate_temp_initial_layer",
        "default_filament_colour",
        "dont_slow_down_outer_wall",
        "during_print_exhaust_fan_speed",
        "enable_overhang_bridge_fan",
        "enable_pressure_advance",
        "eng_plate_temp",
        "eng_plate_temp_initial_layer",
        "fan_cooling_layer_time",
        "fan_max_speed",
        "fan_min_speed",
        "first_x_layer_fan_speed",
        "full_fan_speed_layer",
        "hot_plate_temp",
        "hot_plate_temp_initial_layer",
        "idle_temperature",
        "internal_bridge_fan_speed",
        "ironing_fan_speed",
        "long_retractions_when_ec",
        "nozzle_temperature",
        "nozzle_temperature_initial_layer",
        "nozzle_temperature_range_high",
        "nozzle_temperature_range_low",
        "overhang_fan_speed",
        "overhang_fan_threshold",
        "pressure_advance",
        "reduce_fan_stop_start_freq",
        "required_nozzle_HRC",
        "retraction_distances_when_ec",
        "slow_down_for_layer_cooling",
        "slow_down_layer_time",
        "slow_down_min_speed",
        "supertack_plate_temp",
        "supertack_plate_temp_initial_layer",
        "support_material_interface_fan_speed",
        "temperature_vitrification",
        "textured_cool_plate_temp",
        "textured_cool_plate_temp_initial_layer",
        "textured_plate_temp",
        "textured_plate_temp_initial_layer",
        "volumetric_speed_coefficients",
    ];
    // The CLI counts configured slots from filament_settings_id, not from the mix flags.
    for (key, value) in &mut *config {
        if (key.starts_with("filament_") || FILAMENT_COLUMNS.contains(&key.as_str()))
            && let Some(values) = value.as_array_mut()
            && let Some(first) = values.first()
        {
            values.resize(3, first.clone());
        }
    }
    // FilamentMixer.cpp:834–864 bounds components by the physical slot count.
    for (key, value) in [
        ("filament_colour", json!(["#ff0000", "#0000ff", "#800080"])),
        ("filament_is_mixed", json!(["0", "0", "1"])),
        ("filament_mixed_components", json!(["", "", "1,2"])),
        ("filament_mixed_sublayer_ratios", json!(["", "", "1,1"])),
        (
            "flush_volumes_vector",
            json!(["140", "140", "140", "140", "140", "140"]),
        ),
        ("different_settings_to_system", json!(["", "", "", "", ""])),
        ("inherits_group", json!(["", "", "", "", ""])),
    ] {
        config.insert(key.to_owned(), value);
    }
}

fn edited(edits: &[(&str, Value)]) -> Vec<u8> {
    rewrite_project(STANDARD, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        for (key, value) in edits {
            config[*key] = value.clone();
        }
        serde_json::to_vec(&config).unwrap()
    })
}
