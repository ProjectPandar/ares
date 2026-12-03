use serde_json::{Map, Value, json};

use super::{
    CARTESIAN, assert_loaded_slice_succeeds, check_loaded_slice, compare_rejection, edit_settings,
};

#[test]
fn rejects_an_empty_mixed_component_list() {
    compare_rejection(
        "cartesian-empty-component-list",
        &mixed_components(""),
        "slot 3: empty component list",
    );
}

#[test]
fn rejects_a_single_mixed_component() {
    compare_rejection(
        "cartesian-single-component",
        &mixed_components("1"),
        "slot 3: at least 2 components required (got 1)",
    );
}

#[test]
fn rejects_the_first_repeated_mixed_component() {
    compare_rejection(
        "cartesian-first-repeated-component",
        &mixed_components("2,1,2,1"),
        "slot 3: duplicate component index 2",
    );
}

#[test]
fn duplicate_component_precedes_reference_ratio_and_gradient_errors() {
    let input = component_project("1,3,1", |settings| {
        settings["filament_mixed_sublayer_ratios"][2] = json!("0");
        settings["filament_mixed_gradient"][2] = json!("1");
        settings["filament_mixed_gradient_range"][2] = json!("0.20,1");
    });
    compare_rejection(
        "cartesian-duplicate-before-other-errors",
        &input,
        "slot 3: duplicate component index 1",
    );
}

#[test]
fn prints_with_two_distinct_mixed_components() {
    assert_loaded_slice_succeeds(
        "cartesian-two-distinct-components",
        &mixed_components("1,2"),
    );
}

#[test]
fn retains_a_duplicate_component_list_in_an_unmixed_slot() {
    let input = component_project("1,2", |settings| {
        settings["filament_mixed_components"][1] = json!("1,1");
    });
    check_loaded_slice(
        "cartesian-dormant-duplicate-component",
        &input,
        None,
        |gcode| {
            assert!(
                gcode
                    .lines()
                    .any(|line| line == "; filament_mixed_components = ;1,1;1,2")
            );
        },
    );
}

fn mixed_components(components: &str) -> Vec<u8> {
    component_project(components, |_| {})
}

pub(super) fn component_project(
    components: &str,
    edit: impl Fn(&mut Map<String, Value>),
) -> Vec<u8> {
    edit_settings(CARTESIAN, |settings| {
        settings.insert("filament_is_mixed".into(), json!(["0", "0", "1"]));
        settings.insert(
            "filament_mixed_components".into(),
            json!(["", "", components]),
        );
        for key in [
            "filament_mixed_sublayer_ratios",
            "filament_mixed_gradient_range",
            "filament_mixed_gradient_curve",
        ] {
            settings.insert(key.into(), json!(["", "", ""]));
        }
        for key in [
            "filament_mixed_gradient",
            "filament_mixed_gradient_per_part",
        ] {
            settings.insert(key.into(), json!(["0", "0", "0"]));
        }
        edit(settings);
    })
}
