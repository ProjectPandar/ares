//! Object, part and height range option key membership and page layout against the
//! real-source probe (`tools/chain-probe/layer-ranges-cut.py`) and the web process layout.

use std::collections::BTreeSet;

use ares_core::{layer_range_accepts, object_accepts, option_definitions, part_accepts};
use serde_json::{Value, json};

fn strings(value: &Value) -> BTreeSet<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.as_str().unwrap().to_owned())
        .collect()
}

fn layout_keys(source: &str) -> BTreeSet<String> {
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("key: \""))
        .filter_map(|rest| rest.strip_suffix("\",").map(str::to_owned))
        .collect()
}

#[test]
fn object_part_and_range_membership_match_the_real_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_LAYER_RANGES_BIN") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.json");
    let output = dir.path().join("out.json");
    std::fs::write(
        &input,
        serde_json::to_vec(&json!({ "sequences": [] })).unwrap(),
    )
    .unwrap();
    let status = std::process::Command::new(&probe)
        .arg(&input)
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success(), "probe failed with {status}");
    let result: Value = serde_json::from_slice(&std::fs::read(&output).unwrap()).unwrap();
    let sets = &result["key_sets"];
    let print_options = strings(&sets["print_options"]);
    let object_class = strings(&sets["object_class"]);
    let region_class = strings(&sets["region_class"]);
    let layout_strings = strings(&sets["layout_strings"]);
    let laid_out: BTreeSet<String> = print_options
        .intersection(&layout_strings)
        .cloned()
        .collect();

    let source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/app/src/sidebar/processLayout.ts"
    ))
    .unwrap();
    assert_eq!(
        layout_keys(&source),
        laid_out,
        "web process layout differs from the original TabPrint::build pages"
    );

    let mut class_union = object_class.clone();
    class_union.extend(region_class.iter().cloned());
    let object_expected: BTreeSet<String> =
        print_options.intersection(&class_union).cloned().collect();
    let part_expected: BTreeSet<String> =
        print_options.intersection(&region_class).cloned().collect();
    let mut range_expected = part_expected.clone();
    range_expected.insert("layer_height".to_owned());

    let mut universe = class_union.clone();
    universe.extend(print_options.iter().cloned());
    universe.extend(layout_strings.iter().cloned());
    universe.extend(
        option_definitions()
            .iter()
            .map(|definition| definition.key.to_owned()),
    );
    for key in &universe {
        assert_eq!(
            object_accepts(key),
            object_expected.contains(key),
            "object membership for {key}"
        );
        assert_eq!(
            part_accepts(key),
            part_expected.contains(key),
            "part membership for {key}"
        );
        assert_eq!(
            layer_range_accepts(key),
            range_expected.contains(key),
            "height range membership for {key}"
        );
    }
}
