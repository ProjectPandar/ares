use std::{ffi::OsString, fs};

use serde_json::{Map, Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::{
    PROJECT_SETTINGS, SAVED_PROJECT, STL_DIR, edit_project_settings_json, rewrite_3mf_member,
    run_both, work_root,
};

#[test]
fn empty_printable_area_3mf_arrange_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root("empty-bed-3mf-arrange-");
    let archive = rewrite_3mf_member(
        &repo_root().join(SAVED_PROJECT),
        PROJECT_SETTINGS,
        |existing| edit_project_settings_json(existing.unwrap(), &[("printable_area", json!([]))]),
    );
    let argv: Vec<OsString> = vec![
        "--arrange".into(),
        "1".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "input.3mf".into(),
    ];
    let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &archive).unwrap();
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
}

#[test]
fn empty_printable_area_load_settings_stl_slice_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root("empty-bed-stl-slice-");
    let stl_dir = repo_root().join(STL_DIR);
    let mut machine: Map<String, Value> =
        serde_json::from_slice(&fs::read(stl_dir.join("machine.json")).unwrap()).unwrap();
    machine.insert("printable_area".to_owned(), json!([]));
    let machine_bytes = serde_json::to_vec_pretty(&Value::Object(machine)).unwrap();
    let argv: Vec<OsString> = vec![
        "--load-settings".into(),
        "machine.json;process.json".into(),
        "--load-filaments".into(),
        "filament.json".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        stl_dir.join("cube10.stl").into_os_string(),
    ];
    let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("machine.json"), &machine_bytes).unwrap();
        fs::copy(stl_dir.join("process.json"), cwd.join("process.json")).unwrap();
        fs::copy(stl_dir.join("filament.json"), cwd.join("filament.json")).unwrap();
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
}
