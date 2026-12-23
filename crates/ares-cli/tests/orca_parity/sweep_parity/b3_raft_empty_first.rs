use super::temp_root;

use std::{ffi::OsString, fs, path::Path};

use serde_json::json;

use crate::{
    case_support::cli_no_check::{inventory, run},
    load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

#[test]
fn b3_raft_layers_with_empty_first_layer_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-b3-raft-empty-first-");
    let presets = preset_files(&root, "BBL", "Bambu Lab A1 mini 0.2 nozzle");
    let mut process: serde_json::Value =
        serde_json::from_slice(&fs::read(&presets[1]).unwrap()).unwrap();
    process["raft_layers"] = json!("2");
    let process_path = root.join("process-raft2.json");
    fs::write(&process_path, serde_json::to_vec(&process).unwrap()).unwrap();
    let settings = format!("{};{}", presets[0], process_path.display());
    let model =
        repo_root().join("OrcaSlicer/resources/profiles/FLSun/flsun_T1_buildplate_model.stl");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        presets[2].clone().into(),
        "--scale".into(),
        "0.250".into(),
        model.into_os_string(),
    ]
    .map(OsString::from);
    let native = run(runner.bin(), &root, "native", &argv);
    let native_out = root.join("native/cwd/out");
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    assert_eq!(inventory(&native_out), ["result.json"], "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    assert_eq!(inventory(&ares_out), ["result.json"], "{root:?}");
    let native_report = fs::read(native_out.join("result.json")).unwrap();
    let ares_report = fs::read(ares_out.join("result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
}
