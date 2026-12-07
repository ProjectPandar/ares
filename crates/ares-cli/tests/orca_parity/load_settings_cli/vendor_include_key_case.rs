//! Vendor subfiles enable the guarded `include` arm (PresetBundle.cpp:8434).

use serde_json::json;

use super::vendor_preset_fixture::{compare_process, read_json, stage_height_template, write_json};

const TEMPLATE: &str = "ares_guarded_include_height";
const ALTERNATE: &str = "ares_guarded_include_alternate";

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

#[test]
fn colliding_vendor_include_matches_native() {
    compare_with_alternate("collision", true, "0.21");
}

#[test]
fn alternate_vendor_include_control_matches_native() {
    compare_with_alternate("alternate", false, "0.22");
}

fn compare_with_alternate(label: &str, collision: bool, expected_height: &str) {
    compare_process(
        &format!("vendor-include-{label}"),
        expected_height,
        |vendor, leaf| {
            leaf.insert("include".to_owned(), json!([ALTERNATE]));
            if collision {
                leaf.insert("InClUdE".to_owned(), json!([TEMPLATE]));
            }
            let row = stage_height_template(vendor, ALTERNATE);
            let file = vendor.join(row["sub_path"].as_str().unwrap());
            let mut alternate = read_json(&file);
            alternate["layer_height"] = json!("0.22");
            write_json(&file, &alternate);
            vec![stage_height_template(vendor, TEMPLATE), row]
        },
    );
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
