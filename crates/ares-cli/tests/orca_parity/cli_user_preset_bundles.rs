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

struct Case {
    label: &'static str,
    preset: &'static str,
    wall_loops: &'static str,
    print_settings_id: &'static str,
    sparse_infill_density: &'static str,
}

const CASES: &[Case] = &[
    Case {
        label: "local-parent",
        preset: "_local/b1/process/bundle_parent.json",
        wall_loops: "4",
        print_settings_id: "Bundle Parent",
        sparse_infill_density: "15%",
    },
    Case {
        label: "flat-child",
        preset: "process/user_child.json",
        wall_loops: "4",
        print_settings_id: "User Child",
        sparse_infill_density: "25%",
    },
    Case {
        label: "subscribed-parent",
        preset: "_subscribed/s1/process/sub_parent.json",
        wall_loops: "5",
        print_settings_id: "Sub Parent",
        sparse_infill_density: "15%",
    },
];

#[test]
fn user_and_subscribed_bundle_presets_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for case in CASES {
        compare_bundle(&runner, case);
    }
}

fn compare_bundle(runner: &OrcaRunner, case: &Case) {
    let root = tempfile::Builder::new()
        .prefix(&format!("bundle-presets-{}-", case.label))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let data = stage_bundle_datadir(&root);
    let settings = data.join("user/default").join(case.preset);
    let model = repo_root().join("tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
    let argv: Vec<OsString> = vec![
        "--debug".into(),
        "0".into(),
        "--datadir".into(),
        data.into_os_string(),
        "--load-settings".into(),
        settings.into_os_string(),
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
    let expected_lines = [
        format!("; wall_loops = {}", case.wall_loops),
        format!("; print_settings_id = {}", case.print_settings_id),
        format!("; sparse_infill_density = {}", case.sparse_infill_density),
    ];
    for expected_line in &expected_lines {
        assert!(
            native_gcode
                .split(|byte| *byte == b'\n')
                .any(|line| line == expected_line.as_bytes()),
            "Native did not emit {expected_line:?}; {root:?}"
        );
    }
    assert_eq!(gcode(&ares_cwd), native_gcode, "G-code differs: {root:?}");
}

fn stage_bundle_datadir(root: &Path) -> PathBuf {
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
    fs::create_dir_all(user.join("process")).unwrap();
    fs::create_dir_all(user.join("_subscribed/s1/process")).unwrap();
    fs::write(
        user.join("_local/b1/bundle_metadata.json"),
        json!({"id": "b1", "name": "Bundle One", "version": "1.0"}).to_string(),
    )
    .unwrap();
    fs::write(
        user.join("_local/b1/process/bundle_parent.json"),
        json!({
            "type": "process",
            "name": "Bundle Parent",
            "from": "User",
            "inherits": "0.20mm Standard @BBL X1C",
            "version": "2.5.0",
            "instantiation": "true",
            "wall_loops": "4",
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        user.join("process/user_child.json"),
        json!({
            "type": "process",
            "name": "User Child",
            "from": "User",
            "inherits": "_local/b1/bundle_parent",
            "version": "2.5.0",
            "instantiation": "true",
            "sparse_infill_density": "25%",
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        user.join("_subscribed/s1/bundle_metadata.json"),
        json!({"id": "s1", "name": "Sub One", "version": "1.0"}).to_string(),
    )
    .unwrap();
    fs::write(
        user.join("_subscribed/s1/process/sub_parent.json"),
        json!({
            "type": "process",
            "name": "Sub Parent",
            "from": "User",
            "inherits": "0.20mm Standard @BBL X1C",
            "version": "2.5.0",
            "instantiation": "true",
            "wall_loops": "5",
        })
        .to_string(),
    )
    .unwrap();
    data
}
