use super::run_probe;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn strip_suffix(label: &str) -> &str {
    match label.rsplit_once('_') {
        Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => label,
    }
}
fn mixed_nozzle(names: &[String]) -> bool {
    names
        .iter()
        .any(|n| n.to_ascii_lowercase().contains(" nozzle") && !n.contains(" nozzle"))
}
pub(super) fn load_catalog(root: &std::path::Path) -> (String, Vec<String>, Vec<String>) {
    let mut entries: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .filter_map(|e| {
            let p = e.ok()?.path();
            if p.extension()? != "json" {
                return None;
            }
            Some((p.file_stem()?.to_string_lossy().to_string(), p))
        })
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut vendors = Vec::new();
    let mut names = Vec::new();
    let mut types = BTreeSet::new();
    let order: Vec<_> = entries
        .iter()
        .filter(|(id, _)| id == "OrcaFilamentLibrary")
        .chain(entries.iter().filter(|(id, _)| id != "OrcaFilamentLibrary"))
        .collect();
    for (id, path) in order {
        let raw = std::fs::read(path).unwrap();
        let raw = raw.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&raw);
        let index: Value = serde_json::from_slice(raw).unwrap();
        if index.get("name").and_then(Value::as_str).is_none() {
            continue;
        }
        let mut files = serde_json::Map::new();
        for list in [
            "machine_model_list",
            "machine_list",
            "process_list",
            "filament_list",
        ] {
            add_list_files(
                &root.join(id),
                list,
                &index,
                &mut files,
                &mut (&mut names, &mut types),
            );
        }
        vendors.push(json!({"id": id, "index": index, "files": files}));
    }
    names.sort();
    names.dedup();
    (
        json!({"vendors": vendors, "imports": []}).to_string(),
        names,
        types.into_iter().collect(),
    )
}
fn write_user(dir: &std::path::Path, profile: Value) {
    let folder = dir.join("user/default/filament");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(format!("{}.json", profile["name"].as_str().unwrap())),
        serde_json::to_vec(&profile).unwrap(),
    )
    .unwrap();
}
fn groups(rows: &[(String, String)]) -> (Vec<String>, BTreeMap<String, BTreeSet<String>>) {
    let mut order = Vec::new();
    let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (printer, preset) in rows {
        if !map.contains_key(printer) {
            order.push(printer.clone());
        }
        map.entry(printer.clone())
            .or_default()
            .insert(preset.clone());
    }
    (order, map)
}
#[test]
fn choices_and_ids_match_upstream_over_all_vendor_profiles() {
    let Some(bin) = super::probe_bin() else {
        return;
    };
    let root = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let (catalog_json, raw_names, _) = load_catalog(&root);
    let mut types = ares_core::filament_create_choices(&catalog_json, "", &[])
        .unwrap()
        .types;
    types.sort();
    types.dedup();
    let helper = run_probe(
        &bin,
        &json!({"command":"helpers","vendor":"Collision","serial":"Probe","type":"PLA"}),
    );
    let collision_name = helper["name"].as_str().unwrap().to_owned();
    let collision_id = format!("P{}", &helper["md5"].as_str().unwrap()[..7]);
    let art = crate::artifacts::root_from_env().unwrap();
    let data = tempfile::Builder::new()
        .prefix("create-presets-data-")
        .tempdir_in(art)
        .unwrap();
    std::os::unix::fs::symlink(&root, data.path().join("system")).unwrap();
    let user = [
        json!({"type":"filament","name":"User Child PLA @Bambu Lab X1 Carbon 0.4 nozzle",
            "filament_settings_id":["User Child PLA @Bambu Lab X1 Carbon 0.4 nozzle"],"version":"2.5.5.0",
            "from":"User","inherits":"Bambu PLA Basic @BBL X1C","filament_id":"GFU1","filament_vendor":["U"],
            "filament_type":["PLA"],"compatible_printers":["Bambu Lab X1 Carbon 0.4 nozzle"]}),
        json!({"type":"filament","name":"User Root PLA @Bambu Lab X1 Carbon 0.4 nozzle",
            "filament_settings_id":["User Root PLA @Bambu Lab X1 Carbon 0.4 nozzle"],"version":"2.5.5.0",
            "from":"User","inherits":"","filament_id":"GFU2","filament_vendor":["U"],
            "filament_type":["PLA"]}),
        json!({"type":"filament","name":"User Child Two PLA @Bambu Lab X1 Carbon 0.4 nozzle",
            "filament_settings_id":["User Child Two PLA @Bambu Lab X1 Carbon 0.4 nozzle"],"version":"2.5.5.0",
            "from":"User","inherits":"Bambu PLA Basic @BBL X1C","filament_id":"GFU9","filament_vendor":["U"],
            "filament_type":["PLA"],"compatible_printers":["Bambu Lab X1 Carbon 0.4 nozzle"]}),
        json!({"type":"filament","name":"Bambu PLA Basic @Bambu Lab X1 Carbon 0.4 nozzle",
            "filament_settings_id":["Bambu PLA Basic @Bambu Lab X1 Carbon 0.4 nozzle"],"version":"2.5.5.0",
            "from":"User","inherits":"","filament_id":"GFSA00","filament_vendor":["U"],
            "filament_type":["PLA"],"compatible_printers":["Bambu Lab X1 Carbon 0.4 nozzle"]}),
        json!({"type":"filament","name":"Other @Bambu Lab X1 Carbon 0.4 nozzle",
            "filament_settings_id":["Other @Bambu Lab X1 Carbon 0.4 nozzle"],"version":"2.5.5.0",
            "from":"User","inherits":"","filament_id":collision_id,"filament_vendor":["U"],
            "filament_type":["PLA"],"compatible_printers":["Bambu Lab X1 Carbon 0.4 nozzle"]}),
    ];
    for p in &user {
        write_user(data.path(), p.clone());
    }
    let mut catalog: Value = serde_json::from_str(&catalog_json).unwrap();
    catalog["imports"] = json!([{"profiles": user}]);
    let catalog_json = catalog.to_string();
    let installed = raw_names.clone();
    let mut names = raw_names;
    names.push(collision_name.clone());
    names.push("拓竹PLA@X".to_owned());
    names.push("Name @With @At".to_owned());
    names.push("User Child PLA".to_owned());
    names.push("User Child Two PLA".to_owned());
    names.sort();
    names.dedup();
    let suite = run_probe(
        &bin,
        &json!({"command":"suite","data_dir":data.path(),
        "resources_dir":crate::runner::repo_root().join("OrcaSlicer/resources"),
        "user_dir":"default","time":"fixed-time","types":&types,"names":&names}),
    );
    if suite.get("error").is_some() {
        panic!("probe error: {suite}");
    }
    let mut diffs = Vec::new();
    let mut equal_types = 0usize;
    let mut compared_rows = 0usize;
    let mut mixed_lists = 0usize;
    for kind in &types {
        let actual = serde_json::to_value(
            ares_core::filament_create_choices(&catalog_json, kind, &installed).unwrap(),
        )
        .unwrap();
        let expected = &suite["choices"][kind];
        let mut core_base: BTreeMap<(String, String), (String, &Value)> = BTreeMap::new();
        let mut core_suffix = 0usize;
        for row in actual["base"].as_array().unwrap() {
            let label = row["label"].as_str().unwrap();
            let id = row["filament_id"].as_str().unwrap().to_owned();
            if strip_suffix(label) != label {
                core_suffix += 1;
            }
            core_base.insert(
                (strip_suffix(label).to_owned(), id),
                (label.to_owned(), row),
            );
        }
        let mut orig_base: BTreeMap<(String, String), (String, Value)> = BTreeMap::new();
        let mut orig_suffix = 0usize;
        for row in expected["map"].as_array().unwrap() {
            let label = row["label"].as_str().unwrap();
            let id = row["id"].as_str().unwrap().to_owned();
            if strip_suffix(label) != label {
                orig_suffix += 1;
            }
            orig_base.insert(
                (strip_suffix(label).to_owned(), id),
                (label.to_owned(), row["id"].clone()),
            );
        }
        let core_keys: BTreeSet<_> = core_base.keys().cloned().collect();
        let orig_keys: BTreeSet<_> = orig_base.keys().cloned().collect();
        if core_keys != orig_keys || core_suffix != orig_suffix {
            let only_core: Vec<_> = core_keys.difference(&orig_keys).collect();
            let only_orig: Vec<_> = orig_keys.difference(&core_keys).collect();
            diffs.push(format!("{kind} | base labels | suffix {core_suffix} only-core {only_core:?} | suffix {orig_suffix} only-orig {only_orig:?}"));
        }
        for key in core_keys.intersection(&orig_keys) {
            let (_label, row) = &core_base[key];
            let (olabel, _oid) = &orig_base[key];
            let core_rows: Vec<(String, String)> = row["printers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    (
                        r["printer"].as_str().unwrap().to_owned(),
                        r["preset"].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            let orig_rows: Vec<(String, String)> = expected["base_rows"][olabel.as_str()]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| {
                    (
                        r["printer"].as_str().unwrap().to_owned(),
                        r["preset"].as_str().unwrap().to_owned(),
                    )
                })
                .collect();
            compared_rows += 1;
            let (core_order, core_map) = groups(&core_rows);
            let (orig_order, orig_map) = groups(&orig_rows);
            let mixed = mixed_nozzle(&core_order) || mixed_nozzle(&orig_order);
            if mixed {
                mixed_lists += 1;
            }
            let order_ok = if mixed {
                core_order.iter().collect::<BTreeSet<_>>()
                    == orig_order.iter().collect::<BTreeSet<_>>()
            } else {
                core_order == orig_order
            };
            if !order_ok || core_map != orig_map {
                let mut bad = Vec::new();
                diff_group_maps(&core_map, &orig_map, &mut bad);
                diffs.push(format!(
                    "{kind} | base rows {key:?} mixed={mixed} order_ok={order_ok} | {bad:?}"
                ));
            }
        }
        let core_by: Vec<(String, BTreeSet<String>)> = actual["by_printer"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["printer"].as_str().unwrap().to_owned(),
                    r["presets"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|p| p.as_str().unwrap().to_owned())
                        .collect(),
                )
            })
            .collect();
        let orig_by: Vec<(String, BTreeSet<String>)> = expected["by_printer"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r["printer"].as_str().unwrap().to_owned(),
                    r["presets"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|p| p.as_str().unwrap().to_owned())
                        .collect(),
                )
            })
            .collect();
        let mixed = mixed_nozzle(&core_by.iter().map(|x| x.0.clone()).collect::<Vec<_>>());
        if mixed {
            mixed_lists += 1;
        }
        let order_ok = if mixed {
            core_by.iter().map(|x| &x.0).collect::<BTreeSet<_>>()
                == orig_by.iter().map(|x| &x.0).collect::<BTreeSet<_>>()
        } else {
            core_by
                .iter()
                .map(|x| &x.0)
                .eq(orig_by.iter().map(|x| &x.0))
        };
        let core_bm: BTreeMap<_, _> = core_by.iter().cloned().collect();
        let orig_bm: BTreeMap<_, _> = orig_by.iter().cloned().collect();
        if !order_ok || core_bm != orig_bm {
            let mut bad = Vec::new();
            diff_mixed_maps(&core_bm, &orig_bm, &mut bad);
            diffs.push(format!(
                "{kind} | by_printer mixed={mixed} order_ok={order_ok} | {bad:?}"
            ));
        }
        if core_keys == orig_keys && core_suffix == orig_suffix {
            equal_types += 1;
        }
    }
    let mut equal_ids = 0usize;
    for (i, name) in names.iter().enumerate() {
        let first = ares_core::filament_create_id_step(&catalog_json, "[]", name, None).unwrap();
        let actual = match first {
            Some(id) => id,
            None => {
                ares_core::filament_create_id_step(&catalog_json, "[]", name, Some("fixed-time"))
                    .unwrap()
                    .unwrap()
            }
        };
        let expected = suite["ids"][i].as_str().unwrap().to_owned();
        if actual == expected {
            equal_ids += 1;
        } else {
            diffs.push(format!("id | {name} | {actual:?} | {expected:?}"));
        }
    }
    let summary = format!(
        "types {equal_types}/{}; base rows compared {compared_rows}; mixed printer lists {mixed_lists}; names {equal_ids}/{}; differences {}",
        types.len(),
        names.len(),
        diffs.len()
    );
    let manifest =
        json!({"summary": summary, "differences": diffs, "types": types, "names": names});
    if let Ok(out) = std::env::var("ARES_PARITY_ARTIFACT_ROOT") {
        std::fs::write(
            std::path::Path::new(&out).join("create-presets-differences.json"),
            manifest.to_string(),
        )
        .unwrap();
    }
    for line in diffs.iter().take(60) {
        eprintln!("DIFF {line}");
    }
    assert!(diffs.is_empty(), "{summary}");
}

fn collect_filament_fields(value: &Value, names: &mut Vec<String>, types: &mut BTreeSet<String>) {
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

fn diff_group_maps(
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

fn diff_mixed_maps(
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

fn add_list_files(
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
