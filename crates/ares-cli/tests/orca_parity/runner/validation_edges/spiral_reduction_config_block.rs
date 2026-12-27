use std::{collections::BTreeMap, ffi::OsString, fs};

use serde_json::{Map, Value, json};

use crate::runner::{OrcaRunner, repo_root};

use super::{PROJECT_SETTINGS, rewrite_3mf_member, run_both, work_root};

const SPIRAL_ARGS: &[&str] = &[
    "--slice",
    "0",
    "--spiral-mode=1",
    "--wall-loops=1",
    "--sparse-infill-density=0%",
    "--top-shell-layers=0",
    "--print-sequence=by object",
    "--outputdir",
    "out",
    "input.3mf",
];

fn config_block(gcode: &str) -> BTreeMap<String, String> {
    let start = gcode
        .find("; CONFIG_BLOCK_START\n")
        .expect("config block start");
    let body = &gcode[start + "; CONFIG_BLOCK_START\n".len()..];
    let end = body.find("; CONFIG_BLOCK_END").expect("config block end");
    body[..end]
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("; ")?;
            let (key, value) = rest.split_once(" = ")?;
            Some((key.to_owned(), value.to_owned()))
        })
        .collect()
}

fn assert_config_block_parity(
    prefix: &str,
    project: &str,
    argv: &[OsString],
    setup: impl Fn(&std::path::Path),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root(prefix);
    let input = fs::read(repo_root().join(project)).unwrap();
    let (native, ares) = run_both(&runner, &root, argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &input).unwrap();
        setup(cwd);
    });
    assert_eq!(
        native.code,
        Some(0),
        "{prefix}: native stderr:\n{}",
        native.stderr
    );
    assert_eq!(ares.code, native.code, "{prefix}: exit mismatch");
    assert_eq!(
        ares.result_json, native.result_json,
        "{prefix}: result.json mismatch"
    );
    let native_gcode = fs::read_to_string(native.cwd.join("out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read_to_string(ares.cwd.join("out/plate_1.gcode")).unwrap();
    assert_eq!(
        config_block(&ares_gcode),
        config_block(&native_gcode),
        "{prefix}: config block mismatch"
    );
}

fn spiral_cli_args() -> Vec<OsString> {
    SPIRAL_ARGS.iter().map(|arg| (*arg).into()).collect()
}

#[test]
fn spiral_by_object_seamgap_keeps_reduced_retract_values() {
    assert_config_block_parity(
        "spiral-reduce-seamgap-",
        "tests/parity/saved-seam-painted/seamgap.3mf",
        &spiral_cli_args(),
        |_| {},
    );
}

#[test]
fn spiral_by_object_x2d_shared_variants_keeps_reduced_retract_values() {
    assert_config_block_parity(
        "spiral-reduce-x2d-",
        "tests/parity/no-tower-timelapse-gate/x2d-no-tower-farthest-disabled.3mf",
        &spiral_cli_args(),
        |_| {},
    );
}

#[test]
fn spiral_by_object_x2d_high_load_keeps_reduced_filament_retract_values() {
    assert_config_block_parity(
        "spiral-reduce-high-load-",
        "tests/parity/filament-group-flush-context/x2d_pla_short_middle_high_load_time.3mf",
        &spiral_cli_args(),
        |_| {},
    );
}

#[test]
fn plate_only_spiral_mode_keeps_reduced_retract_values() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root("plate-spiral-reduce-");
    let input = rewrite_3mf_member(
        &repo_root().join("tests/parity/planar-cut/clone-single.3mf"),
        PROJECT_SETTINGS,
        |raw| {
            let mut map: Map<String, Value> = serde_json::from_slice(raw.unwrap()).unwrap();
            map.remove("filament_retract_when_changing_layer");
            map.insert("spiral_mode".to_owned(), json!("0"));
            serde_json::to_vec_pretty(&Value::Object(map)).unwrap()
        },
    );
    let input = rewrite_3mf_member(
        &replace_bytes(&root, "input.3mf", &input),
        "Metadata/model_settings.config",
        |raw| {
            let text = String::from_utf8(raw.unwrap().to_vec()).unwrap();
            text.replace(
                "<metadata key=\"locked\" value=\"false\"/>",
                "<metadata key=\"locked\" value=\"false\"/>\n    <metadata key=\"spiral_mode\" value=\"true\"/>",
            )
            .into_bytes()
        },
    );
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "input.3mf".into(),
    ];
    let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &input).unwrap();
    });
    assert_eq!(native.code, Some(0), "native stderr:\n{}", native.stderr);
    assert_eq!(ares.code, native.code);
    let native_gcode = fs::read_to_string(native.cwd.join("out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read_to_string(ares.cwd.join("out/plate_1.gcode")).unwrap();
    assert_eq!(
        config_block(&ares_gcode),
        config_block(&native_gcode),
        "plate spiral config block mismatch"
    );
}

fn replace_bytes(root: &std::path::Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let path = root.join(name);
    fs::write(&path, bytes).unwrap();
    path
}
