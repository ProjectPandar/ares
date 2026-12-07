use serde_json::json;

use super::vendor_preset_fixture::{compare_process, write_json};

const TEMPLATE_NAME: &str = "ares_vendor_height_template";
const MANIFEST_NAME: &str = "ares_vendor_height_template_manifest_label";

#[test]
fn mixed_case_vendor_template_name_matches_native() {
    compare_case("vendor-name-mixed-case", "NaMe");
}

#[test]
fn lowercase_vendor_template_name_matches_native() {
    compare_case("vendor-name-lowercase", "name");
}

fn compare_case(label: &str, key: &str) {
    compare_process(label, "0.21", |vendor, leaf| {
        let path = format!("process/{TEMPLATE_NAME}.json");
        let mut template = json!({
            "type": "process",
            "from": "system",
            "version": "2.5.0",
            "instantiation": "false",
            "layer_height": "0.21",
        });
        template[key] = json!(TEMPLATE_NAME);
        write_json(&vendor.join(&path), &template);
        leaf.insert("include".to_owned(), json!([TEMPLATE_NAME]));
        vec![json!({"name": MANIFEST_NAME, "sub_path": path})]
    });
}
