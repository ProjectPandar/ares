#![cfg(target_os = "linux")]
//! Upstream CreatePresetsDialog helper parity (`ARES_ORCA_CREATE_PRESETS_PROBE_BIN`).

use std::process::Command;

use ares_core::{all_digits, filament_create_id, filament_create_name, remove_special_key};
use serde_json::{Value, json};

fn probe_bin() -> Option<std::path::PathBuf> {
    crate::native_environment::binary("ARES_ORCA_CREATE_PRESETS_PROBE_BIN")
}

fn run_probe(bin: &std::path::Path, input: &Value) -> Value {
    let root = crate::artifacts::root_from_env().unwrap();
    let dir = tempfile::Builder::new()
        .prefix("create-presets-probe-")
        .tempdir_in(root)
        .unwrap();
    let path = dir.path().join("input.json");
    std::fs::write(&path, serde_json::to_vec(input).unwrap()).unwrap();
    let output = Command::new(bin).arg(&path).output().unwrap();
    assert!(
        output.status.success(),
        "probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .rev()
        .find(|line| !line.is_empty())
        .unwrap_or("");
    serde_json::from_str(line)
        .unwrap_or_else(|error| panic!("probe stdout is not JSON ({error}): {stdout:?}"))
}

#[test]
fn create_helpers_match_upstream() {
    let Some(bin) = probe_bin() else {
        return;
    };
    for (vendor, serial, kind) in [
        ("Acme", "Pro", "PLA"),
        ("  Acme\t", " Pro;", "PLA-AERO"),
        ("123", "Silk", "PETG"),
    ] {
        let actual = run_probe(
            &bin,
            &json!({"command": "helpers", "vendor": vendor, "serial": serial, "type": kind}),
        );
        let clean_vendor = remove_special_key(vendor);
        let clean_serial = remove_special_key(serial);
        let ty = if kind == "PLA-AERO" { "PLA Aero" } else { kind };
        assert_eq!(actual["vendor"], clean_vendor);
        assert_eq!(actual["serial"], clean_serial);
        assert_eq!(actual["digits"], all_digits(&clean_vendor));
        assert_eq!(
            actual["name"],
            format!("{clean_vendor} {ty} {clean_serial}")
        );
        assert_eq!(
            actual["name"],
            filament_create_name(&clean_vendor, kind, &clean_serial)
        );
        let expected_md5 = actual["md5"].as_str().unwrap();
        assert_eq!(expected_md5.len(), 32);
        assert!(expected_md5.bytes().all(|byte| byte.is_ascii_hexdigit()));
        let id = filament_create_id(
            "{\"vendors\":[],\"imports\":[]}",
            "",
            &actual["name"].as_str().unwrap(),
            || String::new(),
        )
        .unwrap();
        assert_eq!(id, format!("P{}", &expected_md5[..7]));
        assert_eq!(actual["nozzle"], "0.6");
    }
}

#[test]
fn choices_and_ids_match_upstream_over_all_vendor_profiles() {
    let Some(bin) = probe_bin() else {
        return;
    };
    let root = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let mut entries: Vec<_> = std::fs::read_dir(&root)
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
    let mut filaments = Vec::new();
    let mut types = std::collections::BTreeSet::new();
    let mut table = Vec::new();
    let mut printers = Vec::new();
    let load_order: Vec<_> = entries
        .iter()
        .filter(|(id, _)| id == "OrcaFilamentLibrary")
        .chain(entries.iter().filter(|(id, _)| id != "OrcaFilamentLibrary"))
        .collect();
    for (id, path) in &load_order {
        let raw_index = std::fs::read(path).unwrap();
        let raw_index = raw_index
            .strip_prefix(&[0xef, 0xbb, 0xbf])
            .unwrap_or(&raw_index);
        let index: Value = serde_json::from_slice(raw_index).unwrap();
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
            for entry in index[list].as_array().into_iter().flatten() {
                let sub = entry["sub_path"].as_str().unwrap();
                let raw = std::fs::read(root.join(id).join(sub)).unwrap();
                let raw = raw.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&raw);
                let value: Value = serde_json::from_slice(raw).unwrap();
                if list == "machine_list" {
                    if let Some(name) = value["name"].as_str() {
                        printers.push(name.to_owned());
                    }
                }
                if list == "filament_list" {
                    let name = value["name"].as_str().unwrap_or("").to_owned();
                    let fid = value["filament_id"].as_str().unwrap_or("").to_owned();
                    let kind = value["filament_type"]
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_owned();
                    if !kind.is_empty() {
                        types.insert(kind.clone());
                    }
                    filaments.push(json!({
                        "name": name, "filament_id": fid, "filament_type": kind,
                        "inherits": value["inherits"].as_str().unwrap_or(""),
                        "compatible_printers": value["compatible_printers"].as_array().cloned().unwrap_or_default(),
                        "installed": true,
                    }));
                    if let Some(idx) = name.as_bytes().iter().position(|b| *b == b'@') {
                        let cut = idx.saturating_sub(1);
                        if let Ok(prefix) = std::str::from_utf8(&name.as_bytes()[..cut]) {
                            if fid != "null" {
                                table.push(json!({"name": prefix, "filament_id": fid}));
                            }
                        }
                    }
                }
                files.insert(sub.to_owned(), value);
            }
        }
        vendors.push(json!({"id": id, "index": index, "files": files}));
    }
    let catalog_json = json!({"vendors": vendors, "imports": []}).to_string();
    let installed: Vec<String> = filaments
        .iter()
        .map(|f| f["name"].as_str().unwrap().to_owned())
        .collect();
    let root = crate::artifacts::root_from_env().unwrap();
    let data = tempfile::Builder::new()
        .prefix("create-presets-data-")
        .tempdir_in(root)
        .unwrap();
    std::os::unix::fs::symlink(
        crate::runner::repo_root().join("OrcaSlicer/resources/profiles"),
        data.path().join("system"),
    )
    .unwrap();
    let mut names: Vec<String> = table
        .iter()
        .map(|e| e["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    names.dedup();
    names.push("拓竹PLA@X".to_owned());
    names.push("Name @With @At".to_owned());
    if let Some(first) = names.first().cloned() {
        names.push(first);
    }
    let types_vec: Vec<&str> = types.iter().map(String::as_str).collect();
    let suite = run_probe(
        &bin,
        &json!({"command": "suite", "data_dir": data.path(), "types": types_vec, "names": names}),
    );
    let mut differences = Vec::new();
    let mut equal_choices = 0usize;
    for kind in &types {
        let actual = ares_core::filament_create_choices(&catalog_json, kind, &installed).unwrap();
        let actual = serde_json::to_value(&actual).unwrap();
        let expected = &suite["choices"][kind];
        if actual["base"] == expected["base"] && actual["by_printer"] == expected["by_printer"] {
            equal_choices += 1;
        } else {
            differences.push(format!(
                "type {kind}: base equal={} by_printer equal={}",
                actual["base"] == expected["base"],
                actual["by_printer"] == expected["by_printer"]
            ));
        }
    }
    let table_json = serde_json::to_string(&table).unwrap();
    let mut equal_ids = 0usize;
    for (index, name) in names.iter().enumerate() {
        let actual =
            ares_core::filament_create_id_step(&catalog_json, &table_json, name, None).unwrap();
        let expected = suite["ids"][index].as_str().map(str::to_owned);
        if actual == expected {
            equal_ids += 1;
        } else {
            differences.push(format!("name {name}: core {actual:?} probe {expected:?}"));
        }
    }
    eprintln!(
        "parity choices {equal_choices}/{} types, ids {equal_ids}/{} names, {} differences",
        types.len(),
        names.len(),
        differences.len()
    );
    for line in differences.iter().take(50) {
        eprintln!("DIFF {line}");
    }
    assert!(differences.is_empty(), "{differences:#?}");
}
