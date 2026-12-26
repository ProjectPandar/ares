use std::{ffi::OsString, fs};

use serde_json::{Map, Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::{STL_DIR, read_json_map, run_both, work_root};

fn assert_load_settings_legacy_array_parity(
    prefix: &str,
    machine_edits: &[(&str, Value)],
    checked_keys: &[&str],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root(prefix);
    let stl_dir = repo_root().join(STL_DIR);
    let mut map: Map<String, Value> =
        serde_json::from_slice(&fs::read(stl_dir.join("machine.json")).unwrap()).unwrap();
    for (key, value) in machine_edits {
        map.insert((*key).to_owned(), value.clone());
    }
    let machine_bytes = serde_json::to_vec_pretty(&Value::Object(map)).unwrap();

    let argv: Vec<OsString> = vec![
        "--load-settings".into(),
        "machine.json;process.json".into(),
        "--export-settings".into(),
        "out/settings.json".into(),
        "--outputdir".into(),
        "out".into(),
        stl_dir.join("cube10.stl").into_os_string(),
    ];
    let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("machine.json"), &machine_bytes).unwrap();
        fs::copy(stl_dir.join("process.json"), cwd.join("process.json")).unwrap();
    });
    assert_eq!(native.code, Some(0), "native stderr:\n{}", native.stderr);
    assert_eq!(
        ares.code, native.code,
        "exit code mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
    assert_eq!(
        ares.result_json, native.result_json,
        "result.json mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
    let native_cfg = read_json_map(&native.cwd.join("out/settings.json"));
    let ares_cfg = read_json_map(&ares.cwd.join("out/settings.json"));
    for key in checked_keys {
        assert_eq!(
            ares_cfg.get(*key),
            native_cfg.get(*key),
            "exported {key} mismatch"
        );
    }
}

#[test]
fn load_settings_machine_legacy_big_traffic_and_direct_drive_match_native() {
    assert_load_settings_legacy_array_parity(
        "load-settings-legacy-array-bt-dd-",
        &[
            ("default_nozzle_volume_type", json!(["Big Traffic"])),
            ("extruder_type", json!(["DirectDrive"])),
        ],
        &["default_nozzle_volume_type", "extruder_type"],
    );
}

#[test]
fn load_settings_machine_legacy_nozzle_volume_normal_and_big_traffic_match_native() {
    assert_load_settings_legacy_array_parity(
        "load-settings-legacy-array-norm-bt-",
        &[
            ("default_nozzle_volume_type", json!(["Normal"])),
            ("nozzle_volume_type", json!(["Big Traffic"])),
        ],
        &["default_nozzle_volume_type", "nozzle_volume_type"],
    );
}
