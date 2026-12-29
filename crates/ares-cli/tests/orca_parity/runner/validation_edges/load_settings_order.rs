use std::{ffi::OsString, fs};

use serde_json::{Map, Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::{STL_DIR, run_both, work_root};

fn assert_support_count_precedes_validate_on_slice(
    prefix: &str,
    expected_stderr: &str,
    process_set: &[(&str, Value)],
    filament1_set: &[(&str, Value)],
    filament2_set: &[(&str, Value)],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root(prefix);
    let stl_dir = repo_root().join(STL_DIR);

    let edit_json = |file: &str, edits: &[(&str, Value)]| {
        let mut map: Map<String, Value> =
            serde_json::from_slice(&fs::read(stl_dir.join(file)).unwrap()).unwrap();
        for (key, value) in edits {
            map.insert((*key).to_owned(), value.clone());
        }
        serde_json::to_vec_pretty(&Value::Object(map)).unwrap()
    };

    let process_bytes = edit_json("process.json", process_set);
    let fil1_bytes = edit_json("filament.json", filament1_set);
    let mut fil2_edits = vec![("name", json!("Test Filament 2"))];
    fil2_edits.extend_from_slice(filament2_set);
    let fil2_bytes = edit_json("filament.json", &fil2_edits);

    let argv: Vec<OsString> = vec![
        "--load-settings".into(),
        "machine.json;process.json".into(),
        "--load-filaments".into(),
        "filament.json;filament2.json".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        stl_dir.join("cube10.stl").into_os_string(),
    ];
    let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::copy(stl_dir.join("machine.json"), cwd.join("machine.json")).unwrap();
        fs::write(cwd.join("process.json"), &process_bytes).unwrap();
        fs::write(cwd.join("filament.json"), &fil1_bytes).unwrap();
        fs::write(cwd.join("filament2.json"), &fil2_bytes).unwrap();
    });
    // 2.5.5 OrcaSlicer.cpp:3984-3987 pads the short support vector, so
    // loaded-config validation refuses these process/filament values instead.
    assert_eq!(native.code, Some(238), "native stderr:\n{}", native.stderr);
    assert_eq!(native.stderr, expected_stderr);
    assert_eq!(
        ares.code, native.code,
        "exit code mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
    assert_eq!(ares.stderr, native.stderr);
    assert_eq!(
        ares.result_json, native.result_json,
        "result.json mismatch\nnative stderr:\n{}\nares stderr:\n{}",
        native.stderr, ares.stderr
    );
}

#[test]
fn load_settings_slice_filament_support_count_precedes_layer_height_validate() {
    assert_support_count_precedes_validate_on_slice(
        "load-settings-order-lh0-",
        "Param values in 3mf/config error: \nlayer_height: invalid value 0.000000\n",
        &[("layer_height", json!("0"))],
        &[],
        &[],
    );
}

#[test]
fn load_settings_slice_filament_support_count_precedes_flow_ratio_validate() {
    assert_support_count_precedes_validate_on_slice(
        "load-settings-order-flow0-",
        "Param values in 3mf/config error: \nfilament_flow_ratio: invalid value 0.98,0\n",
        &[],
        &[("filament_flow_ratio", json!(["0.98"]))],
        &[("filament_flow_ratio", json!(["0"]))],
    );
}
