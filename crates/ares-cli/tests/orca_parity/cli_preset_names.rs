#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::json;

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{gcode, inventory, run},
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

#[test]
fn cli_preset_names_store_and_serialize_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-preset-names-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let data = stage_datadir(&root);
    let settings = data.join("user/default/_local/b1/process/preset_parent.json");
    let model = repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
    let argv: Vec<OsString> = vec![
        "--debug".into(),
        "0".into(),
        "--datadir".into(),
        data.into_os_string(),
        "--load-settings".into(),
        settings.into_os_string(),
        "--preset-names=Preset A;Preset B".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        model.into_os_string(),
    ];
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "{root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares_bin = stage_installed_cli(&root);
    let ares = run(&ares_bin, &root, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        Some(0),
        "{root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    let expected = ["out/", "out/plate_1.gcode", "out/result.json"];
    assert_eq!(inventory(&native_cwd), expected, "{root:?}");
    assert_eq!(inventory(&ares_cwd), expected, "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
        "result report differs: {root:?}"
    );
    let native_gcode = gcode(&native_cwd);
    assert!(
        native_gcode
            .split(|byte| *byte == b'\n')
            .any(|line| line == b"; preset_names = \"Preset A\";\"Preset B\""),
        "Native did not serialize preset_names; {root:?}"
    );
    assert_eq!(gcode(&ares_cwd), native_gcode, "G-code differs: {root:?}");
}

fn stage_datadir(root: &Path) -> PathBuf {
    let data = root.join("data");
    let system = data.join("system");
    fs::create_dir_all(&system).unwrap();
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    for name in [
        "BBL",
        "BBL.json",
        "OrcaFilamentLibrary",
        "OrcaFilamentLibrary.json",
    ] {
        std::os::unix::fs::symlink(profiles.join(name), system.join(name)).unwrap();
    }
    let user = data.join("user/default");
    fs::create_dir_all(user.join("_local/b1/process")).unwrap();
    fs::write(
        user.join("_local/b1/bundle_metadata.json"),
        json!({"id": "b1", "name": "Preset Names Bundle", "version": "1.0"}).to_string(),
    )
    .unwrap();
    fs::write(
        user.join("_local/b1/process/preset_parent.json"),
        json!({
            "type": "process",
            "name": "Preset Parent",
            "from": "User",
            "inherits": "0.20mm Standard @BBL X1C",
            "version": "2.5.0",
            "instantiation": "true",
            "wall_loops": "4",
        })
        .to_string(),
    )
    .unwrap();
    data
}
