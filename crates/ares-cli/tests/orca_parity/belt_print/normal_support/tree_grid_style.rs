use std::fs;

use serde_json::Value;

use super::{Axis, fixture_on};
use crate::object_emission_cases::belt_print::{
    ARGS, OrcaRunner, rewrite_project, run_ares, stages,
};

const ACROSS: &[u8] = include_bytes!("../../../../../../tests/parity/belt-placement/across.3mf");
const CANTILEVER: &[u8] =
    include_bytes!("../../../../../../tests/parity/belt-tree-support/organic-cantilever.3mf");

#[test]
fn tree_auto_grid_cantilever_single_placement_matches_native() {
    compare_warning(
        "belt-tree-auto-grid-single",
        rewrite_project(CANTILEVER, |name, bytes| tree_style(bytes, name, "grid")),
    );
}

#[test]
fn tree_auto_snug_cantilever_single_placement_matches_native() {
    compare_warning(
        "belt-tree-auto-snug-single",
        rewrite_project(CANTILEVER, |name, bytes| tree_style(bytes, name, "snug")),
    );
}

#[test]
fn tree_auto_grid_cantilever_two_placements_matches_native() {
    compare_warning(
        "belt-tree-auto-grid-two-placements",
        fixture_on(
            ACROSS,
            Axis::X,
            "0",
            &[("support_type", "tree(auto)"), ("support_style", "grid")],
        ),
    );
}

#[test]
fn tree_auto_snug_cantilever_two_placements_matches_native() {
    compare_warning(
        "belt-tree-auto-snug-two-placements",
        fixture_on(
            ACROSS,
            Axis::X,
            "0",
            &[("support_type", "tree(auto)"), ("support_style", "snug")],
        ),
    );
}

fn tree_style(bytes: Vec<u8>, name: &str, style: &str) -> Vec<u8> {
    if name != "Metadata/project_settings.config" {
        return bytes;
    }
    let mut config: serde_json::Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
    config.insert("support_type".into(), serde_json::json!("tree(auto)"));
    config.insert("support_style".into(), serde_json::json!(style));
    serde_json::to_vec(&config).unwrap()
}

pub(super) fn compare_warning(name: &str, input: Vec<u8>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("belt tree style warnings require Native OrcaSlicer");
        return;
    };
    let work = runner.work_dir().join(name);
    let out = work.join("out");
    fs::create_dir_all(&out).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    let native = stages::run(
        runner.bin(),
        ARGS.map(str::to_owned),
        stages::Stage::Slice,
        &work,
    )
    .unwrap_err();
    let native = native.captured.unwrap();
    assert_eq!(native.code, Some(156), "{work:?}");
    fs::rename(&out, work.join("native")).unwrap();
    fs::create_dir(&out).unwrap();
    let result = run_ares(&work);
    assert_eq!(
        result.status.code(),
        Some(156),
        "{work:?}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report = |folder: &str| -> Value {
        let folder = work.join(folder);
        assert!(!folder.join("plate_1.gcode").exists(), "{folder:?}");
        let result: Value =
            serde_json::from_slice(&fs::read(folder.join("result.json")).unwrap()).unwrap();
        assert_eq!(result["return_code"], -100, "{folder:?}");
        result
    };
    let native = report("native");
    let ares = report("out");
    assert_eq!(ares["error_string"], native["error_string"], "{work:?}");
    assert_eq!(
        ares["sliced_plates"][0]["warning_message"], native["sliced_plates"][0]["warning_message"],
        "{work:?}"
    );
}
