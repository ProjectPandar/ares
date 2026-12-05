use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::runner::{OrcaRunner, join_paths, repo_root, stages};

const OUTER_FIRST: (&str, &str) = ("outer wall/inner wall", "Outer wall");
const INNER_FIRST: (&str, &str) = ("inner wall/outer wall", "Inner wall");
const LEGACY_OUTER_FIRST: (&str, &str) = ("wall_infill_order", "outer wall/inner wall/infill");

#[test]
fn manifest_process_inherits_legacy_outer_wall_order_like_native() {
    compare_wall_order(Some(LEGACY_OUTER_FIRST), None, OUTER_FIRST);
}

#[test]
fn manifest_process_inherits_canonical_outer_wall_order_like_native() {
    compare_wall_order(Some(("wall_sequence", OUTER_FIRST.0)), None, OUTER_FIRST);
}

#[test]
fn manifest_process_child_wall_order_overrides_inherited_legacy_value() {
    compare_wall_order(
        Some(LEGACY_OUTER_FIRST),
        Some(("wall_sequence", INNER_FIRST.0)),
        INNER_FIRST,
    );
}

#[test]
fn direct_process_legacy_wall_order_keeps_outer_wall_first() {
    compare_wall_order(None, Some(LEGACY_OUTER_FIRST), OUTER_FIRST);
}

fn compare_wall_order(
    parent_option: Option<(&str, &str)>,
    process_option: Option<(&str, &str)>,
    expected: (&str, &str),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let work = runner.work_dir();
    let source = if let Some(parent_option) = parent_option {
        let vendor = work.join("WallOrderVendor");
        let directory = vendor.join("process");
        fs::create_dir_all(&directory).unwrap();
        let mut parent = process("Inherited base", Some(parent_option));
        parent["instantiation"] = json!("false");
        write_json(&directory.join("base.json"), &parent);
        let mut child = process("Inherited process", process_option);
        child["inherits"] = json!("Inherited base");
        child["instantiation"] = json!("true");
        let source = directory.join("child.json");
        write_json(&source, &child);
        write_json(
            &vendor.with_extension("json"),
            &json!({
                "name": "WallOrderVendor", "version": "02.05.00.00", "force_update": "0",
                "machine_model_list": [], "machine_list": [], "filament_list": [],
                "process_list": [
                    {"name": "Inherited base", "sub_path": "process/base.json"},
                    {"name": "Inherited process", "sub_path": "process/child.json"}
                ]
            }),
        );
        source
    } else {
        let source = work.join("process.json");
        write_json(&source, &process("Direct process", process_option));
        source
    };

    let fixtures = repo_root().join("tests/parity/cli-explicit-machine-limits");
    let machine = fixtures.join("machine.json");
    let args = [
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        ".".to_owned(),
        "--load-settings".to_owned(),
        join_paths([&machine, &source].into_iter()),
        "--load-filaments".to_owned(),
        fixtures.join("filament.json").to_str().unwrap().to_owned(),
        fixtures.join("cube10.stl").to_str().unwrap().to_owned(),
    ];
    let native = work.join("native");
    let ares = work.join("ares");
    fs::create_dir(&native).unwrap();
    fs::create_dir(&ares).unwrap();
    stages::run_exact_with_env(
        runner.bin(),
        args.clone(),
        &[],
        stages::Stage::Slice,
        &native,
    )
    .unwrap();
    stages::run_exact_with_env(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        args,
        &[],
        stages::Stage::Application,
        &ares,
    )
    .unwrap();

    let native = fs::read_to_string(native.join("plate_1.gcode")).unwrap();
    let ares = fs::read_to_string(ares.join("plate_1.gcode")).unwrap();
    let native_order = wall_order(&native);
    assert_eq!(
        native_order, expected,
        "Native wall sequence and first wall"
    );
    assert_eq!(
        wall_order(&ares),
        native_order,
        "Ares wall sequence and first wall differ from Native"
    );
}

fn process(name: &str, option: Option<(&str, &str)>) -> Value {
    let mut fields =
        json!({"type": "process", "from": "system", "name": name, "version": "2.5.0.0"});
    if let Some((key, value)) = option {
        fields[key] = json!(value);
    }
    fields
}

fn write_json(path: &Path, fields: &Value) {
    fs::write(path, serde_json::to_vec_pretty(fields).unwrap()).unwrap();
}

fn wall_order(gcode: &str) -> (&str, &str) {
    let sequence = gcode
        .lines()
        .find_map(|line| line.strip_prefix("; wall_sequence = "))
        .unwrap();
    let first_wall = gcode
        .lines()
        .filter_map(|line| {
            line.strip_prefix(";TYPE:")
                .or_else(|| line.strip_prefix("; FEATURE: "))
        })
        .find(|role| matches!(*role, "Outer wall" | "Inner wall"))
        .unwrap();
    (sequence, first_wall)
}
