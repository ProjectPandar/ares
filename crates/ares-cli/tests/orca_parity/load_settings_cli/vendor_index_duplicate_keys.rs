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

#[test]
fn mixed_case_process_list_matches_native() {
    compare_case("mixed-case-list", IndexCase::MixedList, "0.21");
}

#[test]
fn split_case_process_lists_match_native() {
    compare_case("split-case-lists", IndexCase::SplitLists, "0.21");
}

#[test]
fn mixed_case_process_sub_path_matches_native() {
    compare_case("mixed-case-sub-path", IndexCase::MixedPath, "0.21");
}

#[test]
fn colliding_case_process_sub_paths_match_native() {
    compare_case(
        "colliding-case-sub-paths",
        IndexCase::CollidingPaths,
        "0.22",
    );
}

enum IndexCase {
    RepeatedList,
    RepeatedPath,
    FirstOnly,
    LastOnly,
    MixedList,
    SplitLists,
    MixedPath,
    CollidingPaths,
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
    let entry = |paths: &[(&str, &str)]| {
        let mut entry = format!(r#"{{"name":{}"#, json!(TARGET));
        for (key, path) in paths {
            entry.push_str(&format!(r#", "{key}":{}"#, json!(path)));
        }
        entry.push('}');
        entry
    };
    let list = |paths: &[(&str, &str)]| {
        let mut rows = rows.iter().map(Value::to_string).collect::<Vec<_>>();
        rows.insert(position, entry(paths));
        format!("[{}]", rows.join(",\n"))
    };
    let first = ("sub_path", FIRST);
    let last = ("sub_path", LAST);
    let mixed_path = ("SuB_PaTh", LAST);
    let lower = "process_list";
    let mixed = "PrOcEsS_LiSt";
    let lists = match case {
        IndexCase::RepeatedList => vec![(lower, list(&[first])), (lower, list(&[last]))],
        IndexCase::RepeatedPath => vec![(lower, list(&[first, last]))],
        IndexCase::FirstOnly => vec![(lower, list(&[first]))],
        IndexCase::LastOnly => vec![(lower, list(&[last]))],
        IndexCase::MixedList => vec![(mixed, list(&[last]))],
        IndexCase::SplitLists => vec![
            (lower, Value::Array(rows.clone()).to_string()),
            (mixed, format!("[{}]", entry(&[last]))),
        ],
        IndexCase::MixedPath => vec![(lower, list(&[mixed_path]))],
        IndexCase::CollidingPaths => vec![(lower, list(&[first, mixed_path]))],
    };
    let mut text = serde_json::to_string(&root).unwrap();
    assert_eq!(text.pop(), Some('}'));
    for (key, list) in lists {
        text.push_str(&format!(",\n\"{key}\": {list}"));
    }
    text.push('}');
    fs::write(path, text).unwrap();
}
