use std::fs;

use serde_json::json;

use super::vendor_preset_fixture::{compare_process, read_json, stage_height_template, write_json};

const FIRST: &str = "ares_duplicate_first";
const LAST: &str = "ares_duplicate_last";
const MIDDLE: &str = "ares_duplicate_middle";

#[test]
fn repeated_include_matches_native() {
    compare_members("include", "repeated", &[FIRST, LAST], "0.21");
}

#[test]
fn first_include_control_matches_native() {
    compare_members("include", "first-only", &[FIRST], "0.22");
}

#[test]
fn last_include_control_matches_native() {
    compare_members("include", "last-only", &[LAST], "0.21");
}

#[test]
fn repeated_inherits_matches_native() {
    compare_members("inherits", "repeated", &[FIRST, LAST], "0.21");
}

#[test]
fn first_inherits_control_matches_native() {
    compare_members("inherits", "first-only", &[FIRST], "0.22");
}

#[test]
fn last_inherits_control_matches_native() {
    compare_members("inherits", "last-only", &[LAST], "0.21");
}

fn compare_members(key: &str, label: &str, links: &[&str], expected_height: &str) {
    compare_process(
        &format!("vendor-duplicate-{key}-{label}"),
        expected_height,
        |vendor, leaf| {
            let common = read_json(&vendor.join("process/fdm_process_creality_common.json"));
            let mut middle = if key == "inherits" {
                let mut base = read_json(&vendor.join("process/fdm_process_common.json"));
                base.as_object_mut()
                    .unwrap()
                    .extend(common.as_object().unwrap().clone());
                base
            } else {
                common
            };
            let fields = middle.as_object_mut().unwrap();
            fields.insert("name".to_owned(), json!(MIDDLE));
            fields.insert("version".to_owned(), json!("2.5.0"));
            fields.remove("layer_height");
            fields.remove(key);

            let mut bytes = serde_json::to_string(&middle).unwrap();
            assert_eq!(bytes.pop(), Some('}'));
            for link in links {
                let value = if key == "include" {
                    json!([link])
                } else {
                    json!(link)
                };
                bytes.push_str(&format!(",{}:{value}", json!(key)));
            }
            bytes.push('}');
            let middle_path = format!("process/{MIDDLE}.json");
            fs::write(vendor.join(&middle_path), bytes).unwrap();
            leaf.insert("inherits".to_owned(), json!(MIDDLE));

            let first = stage_height_template(vendor, FIRST);
            let path = vendor.join(first["sub_path"].as_str().unwrap());
            let mut alternate = read_json(&path);
            alternate["layer_height"] = json!("0.22");
            write_json(&path, &alternate);
            vec![
                first,
                stage_height_template(vendor, LAST),
                json!({"name": MIDDLE, "sub_path": middle_path}),
            ]
        },
    );
}
