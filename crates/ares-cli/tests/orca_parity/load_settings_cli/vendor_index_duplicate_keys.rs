use std::{fs, path::Path};

use serde_json::{Value, json};

use super::vendor_preset_fixture::{
    compare_process_with_manifest, read_json, stage_height_template, write_json,
};

const TARGET: &str = "ares_index_duplicate_target";
const FIRST: &str = "process/ares_index_duplicate_first.json";
const LAST: &str = "process/ares_index_duplicate_target.json";
const PARENT: &str = "process/fdm_process_creality_common.json";

#[test]
fn repeated_process_list_matches_native() {
    compare_case("process-list-repeated", IndexCase::RepeatedList, "0.21");
}

#[test]
fn repeated_process_sub_path_matches_native() {
    compare_case("process-sub-path-repeated", IndexCase::RepeatedPath, "0.21");
}

#[test]
fn first_process_index_control_matches_native() {
    compare_case("process-index-first-only", IndexCase::FirstOnly, "0.22");
}

#[test]
fn last_process_index_control_matches_native() {
    compare_case("process-index-last-only", IndexCase::LastOnly, "0.21");
}

enum IndexCase {
    RepeatedList,
    RepeatedPath,
    FirstOnly,
    LastOnly,
}

fn compare_case(label: &str, case: IndexCase, height: &str) {
    compare_process_with_manifest(
        &format!("vendor-index-{label}"),
        height,
        |vendor, leaf| {
            assert_eq!(leaf["inherits"], "fdm_process_creality_common");
            let parent_path = vendor.join(PARENT);
            let mut parent = read_json(&parent_path);
            parent.as_object_mut().unwrap().remove("layer_height");
            parent["include"] = json!([TARGET]);
            write_json(&parent_path, &parent);

            let row = stage_height_template(vendor, TARGET);
            assert_eq!(row["sub_path"], LAST);
            let mut first = read_json(&vendor.join(LAST));
            first["layer_height"] = json!("0.22");
            write_json(&vendor.join(FIRST), &first);
            Vec::new()
        },
        |manifest| rewrite_manifest(manifest, case),
    );
}

fn rewrite_manifest(path: &Path, case: IndexCase) {
    let mut root = read_json(path);
    let rows = root
        .as_object_mut()
        .unwrap()
        .remove("process_list")
        .unwrap();
    let rows = rows.as_array().unwrap();
    let position = rows
        .iter()
        .position(|row| row["sub_path"] == PARENT)
        .unwrap();
    let list = |paths: &[&str]| {
        let mut entry = format!(r#"{{"name":{}"#, json!(TARGET));
        for path in paths {
            entry.push_str(&format!(r#", "sub_path":{}"#, json!(path)));
        }
        entry.push('}');
        let mut rows = rows.iter().map(Value::to_string).collect::<Vec<_>>();
        rows.insert(position, entry);
        format!("[{}]", rows.join(",\n"))
    };
    let lists = match case {
        IndexCase::RepeatedList => vec![list(&[FIRST]), list(&[LAST])],
        IndexCase::RepeatedPath => vec![list(&[FIRST, LAST])],
        IndexCase::FirstOnly => vec![list(&[FIRST])],
        IndexCase::LastOnly => vec![list(&[LAST])],
    };
    let mut text = serde_json::to_string(&root).unwrap();
    assert_eq!(text.pop(), Some('}'));
    for list in lists {
        text.push_str(&format!(",\n\"process_list\": {list}"));
    }
    text.push('}');
    fs::write(path, text).unwrap();
}
