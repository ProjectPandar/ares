//! Vendor `from` metadata is already case-insensitive in the manifest route.

use serde_json::json;

use super::vendor_preset_fixture::{compare_process, stage_from_template};

const TEMPLATE: &str = "ares_guarded_from_height";

#[test]
fn mixed_case_vendor_from_control_matches_native() {
    compare_process("vendor-from-mixed-case", "0.21", |vendor, leaf| {
        leaf.insert("include".to_owned(), json!([TEMPLATE]));
        vec![stage_from_template(vendor, TEMPLATE, "FrOm")]
    });
}
