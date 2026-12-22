#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{gcode, inventory, run},
    },
    native_wall_clock::result_comparison_bytes,
    presets::VendorProfiles,
    runner::repo_root,
};

#[test]
fn binary_preset_cache_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_case(&runner, "cache-only", true);
    compare_case(&runner, "json-fallback", false);
}

fn compare_case(runner: &OrcaRunner, label: &str, cache_only: bool) {
    let root = tempfile::Builder::new()
        .prefix(&format!("binary-preset-cache-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let data = stage_datadir(&root, cache_only);
    let machine = data.join("user/default/_local/b1/machine/cache_machine.json");
    let process = data.join("user/default/_local/b1/process/cache_parent.json");
    let filament = data.join("user/default/_local/b1/filament/cache_filament.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let model = repo_root().join("tests/parity/cube10.stl");
    let argv: Vec<OsString> = vec![
        "--debug".into(),
        "0".into(),
        "--datadir".into(),
        data.into_os_string(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        filament.into_os_string(),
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
        "; wall_loops = 4",
        "; print_settings_id = Cache Parent",
        "; sparse_infill_density = 15%",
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

fn stage_datadir(root: &Path, cache_only: bool) -> PathBuf {
    let data = root.join("data");
    let system = data.join("system");
    fs::create_dir_all(&system).unwrap();
    if cache_only {
        fs::copy(
            repo_root().join("tests/parity/binary-preset-cache/BenFab.opc"),
            system.join("BenFab.opc"),
        )
        .unwrap();
    } else {
        fs::write(system.join("BenFab.opc"), b"not a preset cache").unwrap();
        let profiles = repo_root().join("OrcaSlicer/resources/profiles");
        for name in ["BenFab", "BenFab.json"] {
            std::os::unix::fs::symlink(profiles.join(name), system.join(name)).unwrap();
        }
    }
    let user = data.join("user/default");
    fs::create_dir_all(user.join("_local/b1/machine")).unwrap();
    fs::create_dir_all(user.join("_local/b1/process")).unwrap();
    fs::create_dir_all(user.join("_local/b1/filament")).unwrap();
    fs::write(
        user.join("_local/b1/bundle_metadata.json"),
        json!({"id": "b1", "name": "Cache Bundle", "version": "1.0"}).to_string(),
    )
    .unwrap();
    fs::write(
        user.join("_local/b1/machine/cache_machine.json"),
        json!({
            "type": "machine",
            "name": "Cache Machine",
            "from": "User",
            "inherits": "BenFab 450 0.4 nozzle",
            "version": "2.5.0",
            "instantiation": "true",
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        user.join("_local/b1/process/cache_parent.json"),
        json!({
            "type": "process",
            "name": "Cache Parent",
            "from": "User",
            "inherits": "0.20mm Standard @BenFab 450 0.4 nozzle",
            "version": "2.5.0",
            "instantiation": "true",
            "wall_loops": "4",
        })
        .to_string(),
    )
    .unwrap();
    let profiles =
        VendorProfiles::load(&repo_root().join("OrcaSlicer/resources/profiles"), "BenFab").unwrap();
    let mut filament = profiles.filament("Generic PLA @System").unwrap();
    filament.extend([
        ("name".into(), json!("Cache Filament")),
        ("type".into(), json!("filament")),
        ("from".into(), json!("User")),
        ("instantiation".into(), json!("true")),
    ]);
    fs::write(
        user.join("_local/b1/filament/cache_filament.json"),
        serde_json::to_vec(&Value::Object(filament)).unwrap(),
    )
    .unwrap();
    data
}
