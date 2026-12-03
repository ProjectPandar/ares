use serde_json::{Value, json};

use super::{
    CARTESIAN, assert_loaded_slice_succeeds, check_loaded_slice, compare_loaded_rejection,
    edit_settings,
};

const DIAGNOSTIC: &str =
    "filament_is_mixed: must be set when mixed filament parameters are specified\n";

#[test]
fn rejects_components_without_a_mixed_slot() {
    compare_loaded_rejection(
        "cartesian-components-without-mixed-slot",
        &unmixed_project(&[("filament_mixed_components", json!(["", "", "1,2"]))]),
        DIAGNOSTIC,
    );
}

#[test]
fn rejects_ratios_without_a_mixed_slot() {
    compare_loaded_rejection(
        "cartesian-ratios-without-mixed-slot",
        &unmixed_project(&[("filament_mixed_sublayer_ratios", json!(["", "", "1"]))]),
        DIAGNOSTIC,
    );
}

#[test]
fn rejects_an_enabled_gradient_without_a_mixed_slot() {
    compare_loaded_rejection(
        "cartesian-gradient-without-mixed-slot",
        &unmixed_project(&[("filament_mixed_gradient", json!(["0", "0", "1"]))]),
        DIAGNOSTIC,
    );
}

#[test]
fn prints_unmixed_slots_with_empty_mixed_parameters() {
    assert_loaded_slice_succeeds("cartesian-unmixed-empty", &unmixed_project(&[]));
}

#[test]
fn retains_range_curve_and_per_part_values_without_a_mixed_slot() {
    let input = unmixed_project(&[
        ("filament_mixed_gradient_range", json!(["", "", "0.20,1"])),
        (
            "filament_mixed_gradient_curve",
            json!(["", "", "0,0.2|1,0.8"]),
        ),
        ("filament_mixed_gradient_per_part", json!(["0", "0", "1"])),
    ]);
    check_loaded_slice("cartesian-unmixed-range-and-curve", &input, None, |gcode| {
        for line in [
            "; filament_mixed_gradient_range = ;;0.20,1",
            "; filament_mixed_gradient_curve = ;;0,0.2|1,0.8",
            "; filament_mixed_gradient_per_part = 0,0,1",
        ] {
            assert!(gcode.lines().any(|actual| actual == line), "missing {line}");
        }
    });
}

fn unmixed_project(edits: &[(&str, Value)]) -> Vec<u8> {
    edit_settings(CARTESIAN, |settings| {
        for key in [
            "filament_is_mixed",
            "filament_mixed_gradient",
            "filament_mixed_gradient_per_part",
        ] {
            settings.insert(key.to_owned(), json!(["0", "0", "0"]));
        }
        for key in [
            "filament_mixed_components",
            "filament_mixed_sublayer_ratios",
            "filament_mixed_gradient_range",
            "filament_mixed_gradient_curve",
        ] {
            settings.insert(key.to_owned(), json!(["", "", ""]));
        }
        for (key, value) in edits {
            settings.insert((*key).to_owned(), value.clone());
        }
    })
}
