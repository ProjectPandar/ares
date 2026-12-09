use std::fs;

use serde_json::json;

use super::vendor_preset_fixture::{compare_process, write_json};

const TEMPLATE_NAME: &str = "ares_vendor_height_template";
const MANIFEST_NAME: &str = "ares_vendor_height_template_manifest_label";

#[test]
fn mixed_case_vendor_template_name_matches_native() {
    compare_case("vendor-name-mixed-case", "NaMe", None);
}

#[test]
fn lowercase_vendor_template_name_matches_native() {
    compare_case("vendor-name-lowercase", "name", None);
}

#[test]
fn mixed_case_vendor_template_name_wins_over_lowercase() {
    compare_case("vendor-name-collision-with-lowercase", "NaMe", Some("name"));
}

#[test]
fn first_vendor_template_name_wins_without_lowercase() {
    compare_case(
        "vendor-name-collision-without-lowercase",
        "NAME",
        Some("NaMe"),
    );
}

fn compare_case(label: &str, key: &str, losing_key: Option<&str>) {
    compare_process(label, "0.21", |vendor, leaf| {
        let path = format!("process/{TEMPLATE_NAME}.json");
        let mut template = json!({
            "type": "process",
            "from": "system",
            "version": "2.5.0",
            "instantiation": "false",
            "layer_height": "0.21",
        });
        let file = vendor.join(&path);
        if let Some(losing_key) = losing_key {
            template[losing_key] = json!("ares_vendor_height_template_losing_name");
            let mut input = serde_json::to_string(&template).unwrap();
            assert_eq!(input.pop(), Some('}'));
            // Write the bytewise-first spelling last in the file.
            fs::write(
                file,
                format!("{input},{}:{}}}", json!(key), json!(TEMPLATE_NAME)),
            )
            .unwrap();
        } else {
            template[key] = json!(TEMPLATE_NAME);
            write_json(&file, &template);
        }
        leaf.insert("include".to_owned(), json!([TEMPLATE_NAME]));
        vec![json!({"name": MANIFEST_NAME, "sub_path": path})]
    });
}
