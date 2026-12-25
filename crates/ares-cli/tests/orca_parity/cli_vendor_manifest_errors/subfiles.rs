//! `PresetBundle.cpp:618-688,906-907,8197-8575`, `OrcaSlicer.cpp:2088-2110`:
//! vendor root type errors, `m_errors` counts, model/preset subfile errors,
//! and `from: "system"` vendor manifest failure propagation.

use std::fs;

use serde_json::json;

use super::{compare, root, user_child};

#[test]
fn root_type_and_non_object_errors_match_native() {
    for (label, manifest, needle) in [
        (
            "root-array",
            "[1, 2, 3]".to_owned(),
            "[json.exception.invalid_iterator.207] cannot use key() for non-object iterators",
        ),
        (
            "version-int",
            json!({"name": "Creality", "version": 123}).to_string(),
            "[json.exception.type_error.302] type must be string, but is number",
        ),
        (
            "name-array",
            json!({"name": ["Creality"], "version": "2.5.0.0"}).to_string(),
            "[json.exception.type_error.302] type must be string, but is array",
        ),
        (
            "url-bool",
            json!({"name": "Creality", "version": "2.5.0.0", "url": true}).to_string(),
            "[json.exception.type_error.302] type must be string, but is boolean",
        ),
    ] {
        let work = root(label);
        let data = work.join("data");
        let system = data.join("system");
        fs::create_dir_all(system.join("Creality")).unwrap();
        fs::write(system.join("Creality.json"), manifest).unwrap();
        let child = user_child(&data);
        let err = compare(label, &data, &child, false);
        assert!(err.contains(needle), "{label}: {err}");
        assert!(
            !err.contains("Suggest cleaning"),
            "{label} should not suggest cleaning: {err}"
        );
    }
}

#[test]
fn vendor_list_shape_errors_report_error_count() {
    for (label, manifest, expected) in [
        (
            "non-array-list",
            json!({"name": "Creality", "version": "2.5.0.0", "machine_list": "bad"}),
            "Failed to load presets for inheritance resolution: Preset loading reported 1 error(s)",
        ),
        (
            "bad-list-items",
            json!({
                "name": "Creality",
                "version": "2.5.0.0",
                "process_list": [123, {"name": 5, "sub_path": "process/x.json"}]
            }),
            "Failed to load presets for inheritance resolution: Preset loading reported 2 error(s)",
        ),
    ] {
        let work = root(label);
        let data = work.join("data");
        let system = data.join("system");
        fs::create_dir_all(system.join("Creality")).unwrap();
        fs::write(system.join("Creality.json"), manifest.to_string()).unwrap();
        let child = user_child(&data);
        let err = compare(label, &data, &child, false);
        assert!(err.contains(expected), "{label}: {err}");
        assert!(
            !err.contains("Suggest cleaning"),
            "{label} should not suggest cleaning: {err}"
        );
    }
}

#[test]
fn vendor_subfile_errors_match_native() {
    // Missing and malformed machine_model_list subfiles include parse_error.101.
    for (label, content) in [("missing-model", None), ("broken-model", Some("{ broken"))] {
        let work = root(label);
        let data = work.join("data");
        let system = data.join("system");
        fs::create_dir_all(system.join("Creality/machine")).unwrap();
        fs::write(
            system.join("Creality.json"),
            json!({
                "name": "Creality",
                "version": "2.5.0.0",
                "machine_model_list": [{"name": "M", "sub_path": "machine/model.json"}]
            })
            .to_string(),
        )
        .unwrap();
        let subfile = system.join("Creality/machine/model.json");
        if let Some(body) = content {
            fs::write(&subfile, body).unwrap();
        }
        let child = user_child(&data);
        let err = compare(label, &data, &child, true);
        assert!(
            err.contains(&format!(
                "Failed loading configuration file {}: [json.exception",
                subfile.display()
            )),
            "{label}: {err}"
        );
        assert!(
            err.contains(&format!(
                "Suggest cleaning the directory {} first",
                system.display()
            )),
            "{label}: {err}"
        );
    }

    // Malformed, empty-inherits, and invalid-option preset subfiles emit the plain
    // Failed loading configuration file <subfile> wrapper without a parse-error tail.
    for (label, body) in [
        ("broken-process", "{ broken".to_owned()),
        (
            "empty-inherits",
            json!({
                "type": "process",
                "name": "P",
                "from": "system",
                "instantiation": "true",
                "inherits": ""
            })
            .to_string(),
        ),
        (
            "bad-option-process",
            json!({
                "type": "process",
                "name": "P",
                "from": "system",
                "instantiation": "true",
                "wall_loops": "not_an_int"
            })
            .to_string(),
        ),
    ] {
        let work = root(label);
        let data = work.join("data");
        let system = data.join("system");
        fs::create_dir_all(system.join("Creality/process")).unwrap();
        fs::write(
            system.join("Creality.json"),
            json!({
                "name": "Creality",
                "version": "2.5.0.0",
                "process_list": [{"name": "P", "sub_path": "process/p.json"}]
            })
            .to_string(),
        )
        .unwrap();
        let subfile = system.join("Creality/process/p.json");
        fs::write(&subfile, body).unwrap();
        let child = user_child(&data);
        let err = compare(label, &data, &child, false);
        assert!(
            err.contains(&format!(
                "Failed loading configuration file {}\nSuggest cleaning the directory {} first",
                subfile.display(),
                system.display()
            )),
            "{label}: {err}"
        );
    }
}

#[test]
fn system_preset_propagates_vendor_version_and_list_errors() {
    for (label, manifest, expected_fragment) in [
        (
            "system-bad-version",
            json!({"name": "Creality", "version": "zz"}),
            "Vendor Creality's config version: zz invalid\nSuggest cleaning the directory ",
        ),
        (
            "system-bad-list",
            json!({"name": "Creality", "version": "2.5.0.0", "machine_list": "bad"}),
            "Vendor bundle contains invalid presets",
        ),
    ] {
        let work = root(label);
        let data = work.join("data");
        let system = data.join("system");
        fs::create_dir_all(system.join("Creality/process")).unwrap();
        fs::write(system.join("Creality.json"), manifest.to_string()).unwrap();
        let preset = system.join("Creality/process/p.json");
        fs::write(
            &preset,
            json!({
                "from": "system",
                "name": "p",
                "inherits": "0.20mm Standard @Creality Ender3 0.4",
                "version": "2.5.0.0",
                "print_settings_id": "p",
                "type": "process",
                "wall_loops": "5"
            })
            .to_string(),
        )
        .unwrap();
        let err = compare(label, &data, &preset, false);
        assert!(err.contains(expected_fragment), "{label}: {err}");
    }
}
