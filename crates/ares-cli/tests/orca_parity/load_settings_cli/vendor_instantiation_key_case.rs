//! Vendor subfiles enable the guarded `instantiation` arm (Config.cpp:971).

use serde_json::json;

use super::vendor_preset_fixture::{
    compare_process, read_json, stage_instantiation_template, write_json,
};

const TEMPLATE: &str = "ares_guarded_instantiation_height";

#[test]
fn mixed_case_vendor_instantiation_matches_native() {
    compare_case("mixed-case", "InStAnTiAtIoN", "0.21");
}

#[test]
fn lowercase_vendor_instantiation_control_matches_native() {
    compare_case("lowercase", "instantiation", "0.21");
}

#[test]
fn absent_vendor_instantiation_control_matches_native() {
    compare_process("vendor-instantiation-absent", "0.2", |_vendor, leaf| {
        leaf.remove("include");
        Vec::new()
    });
}

#[test]
fn colliding_vendor_instantiation_matches_native() {
    compare_process("vendor-instantiation-collision", "0.21", |vendor, leaf| {
        leaf.insert("include".to_owned(), json!([TEMPLATE]));
        let row = stage_instantiation_template(vendor, TEMPLATE, "InStAnTiAtIoN");
        let file = vendor.join(row["sub_path"].as_str().unwrap());
        let mut template = read_json(&file);
        template["instantiation"] = json!("true");
        write_json(&file, &template);
        vec![row]
    });
}

fn compare_case(label: &str, key: &str, expected_height: &str) {
    compare_process(
        &format!("vendor-instantiation-{label}"),
        expected_height,
        |vendor, leaf| {
            leaf.insert("include".to_owned(), json!([TEMPLATE]));
            vec![stage_instantiation_template(vendor, TEMPLATE, key)]
        },
    );
}
