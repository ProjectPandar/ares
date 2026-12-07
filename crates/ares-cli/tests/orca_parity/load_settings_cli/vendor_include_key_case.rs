//! Vendor subfiles enable the guarded `include` arm (PresetBundle.cpp:8434).

use serde_json::json;

use super::vendor_preset_fixture::{compare_process, stage_height_template};

const TEMPLATE: &str = "ares_guarded_include_height";

#[test]
fn mixed_case_vendor_include_matches_native() {
    compare_case("mixed-case", Some("InClUdE"), "0.21");
}

#[test]
fn lowercase_vendor_include_control_matches_native() {
    compare_case("lowercase", Some("include"), "0.21");
}

#[test]
fn absent_vendor_include_control_matches_native() {
    compare_case("absent", None, "0.2");
}

fn compare_case(label: &str, include_key: Option<&str>, expected_height: &str) {
    compare_process(
        &format!("vendor-include-{label}"),
        expected_height,
        |vendor, leaf| {
            if let Some(key) = include_key {
                leaf.insert(key.to_owned(), json!([TEMPLATE]));
            }
            vec![stage_height_template(vendor, TEMPLATE)]
        },
    );
}
