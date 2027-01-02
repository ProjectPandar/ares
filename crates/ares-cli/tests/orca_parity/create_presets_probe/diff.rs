use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

pub(super) fn collect_filament_fields(
    value: &Value,
    names: &mut Vec<String>,
    types: &mut BTreeSet<String>,
) {
    if let Some(name) = value["name"].as_str() {
        names.push(name.to_owned());
    }
    if let Some(t) = value["filament_type"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(Value::as_str)
        && !t.is_empty()
    {
        types.insert(t.to_owned());
    }
}

pub(super) fn diff_group_maps(
    core_map: &BTreeMap<String, BTreeSet<String>>,
    orig_map: &BTreeMap<String, BTreeSet<String>>,
    bad: &mut Vec<String>,
) {
    for p in core_map
        .keys()
        .chain(orig_map.keys())
        .collect::<BTreeSet<_>>()
    {
        if core_map.get(p.as_str()) != orig_map.get(p.as_str()) {
            bad.push(format!(
                "{p}: core {:?} orig {:?}",
                core_map.get(p.as_str()),
                orig_map.get(p.as_str())
            ));
        }
    }
}

pub(super) fn diff_mixed_maps(
    core_bm: &BTreeMap<String, BTreeSet<String>>,
    orig_bm: &BTreeMap<String, BTreeSet<String>>,
    bad: &mut Vec<String>,
) {
    for p in core_bm
        .keys()
        .chain(orig_bm.keys())
        .collect::<BTreeSet<_>>()
    {
        let a = core_bm.get(p.as_str());
        let b = orig_bm.get(p.as_str());
        if a == b {
            continue;
        }
        let only_core: Vec<_> = a
            .map(|s| s.difference(b.unwrap()).cloned().collect())
            .unwrap_or_default();
        let only_orig: Vec<_> = b
            .map(|s| s.difference(a.unwrap()).cloned().collect())
            .unwrap_or_default();
        bad.push(format!(
            "{p}: only-core {only_core:?} only-orig {only_orig:?}"
        ));
    }
}

pub(super) fn add_list_files(
    vendor_dir: &std::path::Path,
    list: &str,
    index: &Value,
    files: &mut serde_json::Map<String, Value>,
    fields: &mut (&mut Vec<String>, &mut BTreeSet<String>),
) {
    let (names, types) = fields;
    for entry in index[list].as_array().into_iter().flatten() {
        let sub = entry["sub_path"].as_str().unwrap();
        let raw = std::fs::read(vendor_dir.join(sub)).unwrap();
        let raw = raw.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&raw);
        let value: Value = serde_json::from_slice(raw).unwrap();
        if list == "filament_list" {
            collect_filament_fields(&value, names, types);
        }
        files.insert(sub.to_owned(), value);
    }
}
