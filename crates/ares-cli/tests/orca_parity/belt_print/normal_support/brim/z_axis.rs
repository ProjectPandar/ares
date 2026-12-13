use super::super::super::rewrite_project;
use super::super::{Axis, fixture, fixture_on};
use super::{ACROSS, OUTER_BRIM, positive_extrusions_for_role};
use crate::object_emission_cases::belt_print;

#[test]
fn grid_support_with_outer_brim_on_the_z_axis_prints_no_brim() {
    belt_print::compare_project_with_native(
        "belt-z-grid-support-with-outer-brim",
        z_axis(OUTER_BRIM),
        assert_no_brim,
    );
}

#[test]
fn grid_support_with_outer_brim_on_the_z_axis_prints_no_brim_on_both_copies() {
    belt_print::compare_project_with_native(
        "belt-z-grid-support-with-outer-brim-copies",
        z_axis_copies(OUTER_BRIM),
        assert_no_brim,
    );
}

fn assert_no_brim(gcode: &str) {
    assert_eq!(
        positive_extrusions_for_role(gcode, "Brim"),
        0,
        "Native generates no brim on the z axis"
    );
}

fn z_axis(settings: &[(&str, &str)]) -> Vec<u8> {
    let x_axis = fixture(Axis::X, "0", settings);
    rewrite_project(&x_axis, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&bytes).unwrap();
        config.insert("belt_slice_rotation".to_owned(), serde_json::json!("z"));
        serde_json::to_vec(&config).unwrap()
    })
}

fn z_axis_copies(settings: &[(&str, &str)]) -> Vec<u8> {
    let x_axis = fixture_on(ACROSS, Axis::X, "0", settings);
    rewrite_project(&x_axis, |name, bytes| {
        if name != "Metadata/project_settings.config" {
            return bytes;
        }
        let mut config: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&bytes).unwrap();
        config.insert("belt_slice_rotation".to_owned(), serde_json::json!("z"));
        serde_json::to_vec(&config).unwrap()
    })
}
