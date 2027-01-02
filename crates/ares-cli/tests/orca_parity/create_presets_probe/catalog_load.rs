use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn record_filament(value: &Value, names: &mut Vec<String>, types: &mut BTreeSet<String>) {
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

pub(super) struct LoadState {
    pub(super) names: Vec<String>,
    pub(super) types: BTreeSet<String>,
}

pub(super) fn load_list(
    root: &std::path::Path,
    id: &str,
    index: &Value,
    list: &str,
    state: &mut LoadState,
) -> serde_json::Map<String, Value> {
    let mut files = serde_json::Map::new();
    for entry in index[list].as_array().into_iter().flatten() {
        let sub = entry["sub_path"].as_str().unwrap();
        let raw = std::fs::read(root.join(id).join(sub)).unwrap();
        let raw = raw.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&raw);
        let value: Value = serde_json::from_slice(raw).unwrap();
        if list == "filament_list" {
            record_filament(&value, &mut state.names, &mut state.types);
        }
        files.insert(sub.to_owned(), value);
    }
    files
}

pub(super) fn mixed_nozzle(names: &[String]) -> bool {
    names
        .iter()
        .any(|n| n.to_ascii_lowercase().contains(" nozzle") && !n.contains(" nozzle"))
}

pub(super) fn map_diffs(
    core: &BTreeMap<String, BTreeSet<String>>,
    orig: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let keys: BTreeSet<&String> = core.keys().chain(orig.keys()).collect();
    keys.into_iter()
        .filter(|p| core.get(*p) != orig.get(*p))
        .map(|p| format!("{p}: core {:?} orig {:?}", core.get(p), orig.get(p)))
        .collect()
}

pub(super) fn printer_diffs(
    core: &BTreeMap<String, BTreeSet<String>>,
    orig: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let keys: BTreeSet<&String> = core.keys().chain(orig.keys()).collect();
    keys.into_iter()
        .filter(|p| core.get(*p) != orig.get(*p))
        .map(|p| {
            let a = core.get(p);
            let b = orig.get(p);
            let only_core: Vec<_> = a
                .map(|s| s.difference(b.unwrap()).cloned().collect())
                .unwrap_or_default();
            let only_orig: Vec<_> = b
                .map(|s| s.difference(a.unwrap()).cloned().collect())
                .unwrap_or_default();
            format!("{p}: only-core {only_core:?} only-orig {only_orig:?}")
        })
        .collect()
}
