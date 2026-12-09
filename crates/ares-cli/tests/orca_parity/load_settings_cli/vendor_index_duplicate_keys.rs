use std::{fs, path::Path};

use serde_json::{Map, Value, json};

use super::vendor_preset_fixture::{
    compare_invalid_manifest, compare_process_with_manifest, read_json, stage_height_template,
    write_json,
};

const TARGET: &str = "ares_index_duplicate_target";
const FIRST: &str = "process/ares_index_duplicate_first.json";
const LAST: &str = "process/ares_index_duplicate_target.json";
const PARENT: &str = "process/fdm_process_creality_common.json";

#[test]
fn mixed_case_root_name_matches_native() {
    compare_root_case("root-name-mixed-case", |root| {
        let name = root.as_object_mut().unwrap().remove("name").unwrap();
        root["NaMe"] = name;
    });
}

#[test]
fn omitted_root_name_matches_native() {
    compare_root_case("root-name-omitted", |root| {
        root.as_object_mut().unwrap().remove("name");
    });
}

#[test]
fn mixed_case_root_metadata_matches_native() {
    compare_root_case("root-metadata-mixed-case", |root| {
        root["UrL"] = json!("https://example.invalid/");
        root["DeScRiPtIoN"] = json!("fixture description");
    });
}

#[test]
fn mixed_case_root_version_matches_native() {
    compare_root_case("root-version-mixed-case", |root| {
        let version = root.as_object_mut().unwrap().remove("version").unwrap();
        root["VeRsIoN"] = version;
    });
}

#[test]
fn omitted_root_version_matches_native() {
    compare_root_case("root-version-omitted", |root| {
        root.as_object_mut().unwrap().remove("version");
    });
}

#[test]
fn mixed_case_root_description_accepts_json() {
    compare_root_case("root-description-json", |root| {
        root["DeScRiPtIoN"] = json!({"label": "fixture description"});
    });
}

#[test]
fn colliding_root_name_spellings_match_native() {
    compare_root_case("root-name-collision", |root| {
        root["NaMe"] = json!("Alternate display name");
    });
}

#[test]
fn repeated_root_version_matches_native() {
    compare_process_with_manifest(
        "vendor-index-root-version-repeated",
        "0.21",
        stage_template,
        |manifest| {
            rewrite_manifest(manifest, IndexCase::LastOnly);
            let text = fs::read_to_string(manifest).unwrap();
            fs::write(
                manifest,
                format!(r#"{{"version":"not-a-version",{}"#, &text[1..]),
            )
            .unwrap();
        },
    );
}

#[test]
fn invalid_mixed_case_root_version_matches_native_rejection() {
    reject_root_case("root-version-invalid", |root| {
        root.as_object_mut().unwrap().remove("version");
        root["VeRsIoN"] = json!("not-a-version");
    });
}

#[test]
fn earlier_invalid_version_spelling_matches_native_rejection() {
    reject_root_case("root-version-invalid-before-valid", |root| {
        root["VeRsIoN"] = json!("not-a-version");
    });
}

#[test]
fn invalid_mixed_case_root_url_matches_native_rejection() {
    reject_root_case("root-url-invalid", |root| {
        root.as_object_mut().unwrap().remove("url");
        root["UrL"] = json!(123);
    });
}

fn compare_root_case(label: &str, edit: impl FnOnce(&mut Value)) {
    compare_process_with_manifest(
        &format!("vendor-index-{label}"),
        "0.21",
        stage_template,
        |manifest| edit_root(manifest, edit),
    );
}

fn reject_root_case(label: &str, edit: impl FnOnce(&mut Value)) {
    compare_invalid_manifest(
        &format!("vendor-index-{label}"),
        stage_template,
        |manifest| {
            edit_root(manifest, edit);
        },
    );
}

fn edit_root(manifest: &Path, edit: impl FnOnce(&mut Value)) {
    rewrite_manifest(manifest, IndexCase::LastOnly);
    let mut root = read_json(manifest);
    edit(&mut root);
    write_json(manifest, &root);
}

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
        stage_template,
        |manifest| rewrite_manifest(manifest, case),
    );
}

fn stage_template(vendor: &Path, leaf: &mut Map<String, Value>) -> Vec<Value> {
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
