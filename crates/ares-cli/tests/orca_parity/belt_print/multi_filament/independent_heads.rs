use std::fs;

use serde_json::{Map, Value, json};

use super::Witness;
use crate::object_emission_cases::belt_print::{
    self, ARGS, OrcaRunner, rewrite_project, run_ares, stages,
};

pub(super) const STANDARD: &[u8] =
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
    assert_eq!(actual.status.code(), Some(156), "{work:?}");
    assert!(!out.join("plate_1.gcode").exists(), "{work:?}");
    assert_eq!(
        String::from_utf8_lossy(&actual.stdout).trim(),
        "run found error, return -100, exit...",
        "{work:?}"
    );
    assert_eq!(
        String::from_utf8_lossy(&actual.stderr).trim(),
        MATRIX_ERROR,
        "{work:?}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -100, "{work:?}");
}

#[test]
fn clustered_or_incomplete_belt_head_columns_match_native() {
    for (name, key, value) in [
        (
            "belt-heads-max-nozzle-two",
            "extruder_max_nozzle_count",
            json!(["2"]),
        ),
        (
            "belt-heads-volume-standard",
            "nozzle_volume_type",
            json!(["Standard"]),
        ),
    ] {
        belt_print::compare_project_with_native(name, edited(&[(key, value)]), |_| {});
    }
}

#[test]
fn independent_heads_slice_a_saved_dynamic_map_assignment_like_native() {
    // Plater.cpp:8905 sync_loaded_project_filament_config clears the saved
    // Filament Track Switch flags on load (Plater.cpp:8952-8958): a loaded
    // project must not carry stale enable_filament_dynamic_map state, so the
    // saved "1" slices as a static independent-heads assignment.
    belt_print::compare_project_with_native(
        "belt-independent-heads-dynamic-map",
        edited(&[("enable_filament_dynamic_map", json!("1"))]),
        |native| {
            for entry in [
                "; enable_filament_dynamic_map = 0",
                "; filament_map_mode = Auto For Flush",
            ] {
                assert!(native.lines().any(|line| line == entry), "missing {entry}");
            }
        },
    );
}

#[test]
fn independent_heads_slice_outer_brim_like_native() {
    belt_print::compare_project_with_native(
        "belt-independent-heads-outer-brim",
        edited(&[
            ("brim_type", json!("outer_only")),
            ("brim_width", json!("4")),
        ]),
        |native| {
            assert!(native.contains(";TYPE:Brim"));
            assert!(native.lines().any(|line| line.starts_with("T1")));
        },
    );
}

#[test]
fn independent_heads_slice_normal_support_like_native() {
    belt_print::compare_project_with_native(
        "belt-independent-heads-normal-support",
        edited(&[
            ("enable_support", json!("1")),
            ("support_type", json!("normal(auto)")),
            ("support_style", json!("grid")),
        ]),
        |native| {
            assert!(native.lines().any(|line| line.starts_with(";TYPE:Support")));
            assert!(native.lines().any(|line| line.starts_with("T1")));
        },
    );
}

#[test]
fn independent_heads_slice_enforced_support_layers_like_native() {
    belt_print::compare_project_with_native(
        "belt-independent-heads-enforced-support",
        edited(&[("enforce_support_layers", json!("2"))]),
        |_| {},
    );
}

#[test]
fn independent_heads_slice_mixed_filaments_like_native() {
    let input = rewrite_project(STANDARD, |member, bytes| {
        if member != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
        add_mixed_slot(&mut config);
        serde_json::to_vec(&config).unwrap()
    });
    belt_print::compare_project_with_native("belt-independent-heads-mixed", input, |_| {});
}

#[test]
fn independent_heads_slice_active_belt_purge_like_native() {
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
    belt_print::compare_project_with_native("belt-independent-heads-active-purge", input, |_| {});
}

#[test]
fn by_object_head_change_origin_travel_matches_native() {
    fn base(config: &mut Map<String, Value>) {
        config.insert("enable_belt_purge_tower".into(), json!("1"));
        config.insert("print_sequence".into(), json!("by object"));
    }
    type ProjectEdit = Box<dyn Fn(&mut Map<String, Value>)>;
    type ModelEdit = Box<dyn Fn(&str) -> String>;
    let variants: Vec<(&str, ProjectEdit, Option<ModelEdit>)> = vec![
        ("belt-head-travel-by-object", Box::new(base), None),
        (
            "belt-head-travel-by-layer",
            Box::new(|config| {
                config.insert("enable_belt_purge_tower".into(), json!("1"));
                config.insert("print_sequence".into(), json!("by layer"));
            }),
            None,
        ),
        (
            "belt-head-travel-tower-off",
            Box::new(|config| {
                base(config);
                config.insert("enable_belt_purge_tower".into(), json!("0"));
            }),
            None,
        ),
        (
            "belt-head-travel-other-head-first",
            Box::new(base),
            Some(Box::new(|xml| {
                let swapped = xml
                    .replacen(
                        "<metadata key=\"extruder\" value=\"1\"/>",
                        "<metadata key=\"extruder\" value=\"swap\"/>",
                        1,
                    )
                    .replacen(
                        "<metadata key=\"extruder\" value=\"2\"/>",
                        "<metadata key=\"extruder\" value=\"1\"/>",
                        1,
                    )
                    .replacen(
                        "<metadata key=\"extruder\" value=\"swap\"/>",
                        "<metadata key=\"extruder\" value=\"2\"/>",
                        1,
                    );
                assert_ne!(
                    swapped, xml,
                    "other-head-first must swap the extruder assignments"
                );
                swapped
            })),
        ),
        (
            "belt-head-travel-retract-zero",
            Box::new(|config| {
                base(config);
                config.insert("retraction_length".into(), json!(["0", "0"]));
            }),
            None,
        ),
        (
            "belt-head-travel-toolchange-retract-zero",
            Box::new(|config| {
                base(config);
                config.insert("retract_length_toolchange".into(), json!(["0"]));
            }),
            None,
        ),
    ];
    for (label, project_edit, model_edit) in variants {
        let input = rewrite_project(STANDARD, |member, bytes| match member {
            "Metadata/project_settings.config" => {
                let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
                project_edit(&mut config);
                serde_json::to_vec(&config).unwrap()
            }
            "Metadata/model_settings.config" => match &model_edit {
                Some(edit) => edit(std::str::from_utf8(&bytes).unwrap()).into_bytes(),
                None => bytes,
            },
            _ => bytes,
        });
        belt_print::compare_project_with_native(label, input, |_| {});
    }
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

pub(super) fn add_mixed_slot(config: &mut Map<String, Value>) {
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
            "flush_volumes_matrix",
            json!([
                "0", "280", "280", "280", "0", "280", "280", "280", "0", "0", "280", "280", "280",
                "0", "280", "280", "280", "0"
            ]),
        ),
        ("flush_multiplier", json!(["0.3", "0.3"])),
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
