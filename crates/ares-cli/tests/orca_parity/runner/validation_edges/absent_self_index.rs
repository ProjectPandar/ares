use std::{ffi::OsString, fs};

use serde_json::{Map, Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::{PROJECT_SETTINGS, read_json_map, rewrite_3mf_member, run_both, work_root};

const FOUR_FILAMENTS: &str = "tests/parity/skirt-minlength-multitool/tools1-minimum0.3mf";

fn without_variant_fields(remove_variant: bool) -> Vec<u8> {
    rewrite_3mf_member(&repo_root().join(FOUR_FILAMENTS), PROJECT_SETTINGS, |raw| {
        let mut map: Map<String, Value> = serde_json::from_slice(raw.unwrap()).unwrap();
        map.remove("filament_self_index");
        if remove_variant {
            map.remove("filament_extruder_variant");
        }
        serde_json::to_vec_pretty(&Value::Object(map)).unwrap()
    })
}

fn assert_saved_export_matches(prefix: &str, remove_variant: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root(prefix);
    let input = without_variant_fields(remove_variant);
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--export-settings".into(),
        "out/settings.json".into(),
        "--outputdir".into(),
        "out".into(),
        "input.3mf".into(),
    ];
    let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &input).unwrap();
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
    let native_settings = read_json_map(&native.cwd.join("out/settings.json"));
    let ares_settings = read_json_map(&ares.cwd.join("out/settings.json"));
    assert_eq!(
        native_settings.get("filament_self_index"),
        Some(&json!(["1"])),
        "Native self index at {root:?}"
    );
    assert_eq!(
        ares_settings, native_settings,
        "exported settings mismatch at {root:?}"
    );
}

#[test]
fn saved_project_without_self_index_and_variant_exports_native_default() {
    assert_saved_export_matches("absent-self-and-variant-", true);
}

#[test]
fn saved_project_without_self_index_exports_native_default() {
    assert_saved_export_matches("absent-self-only-", false);
}
