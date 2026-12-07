#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use serde_json::{Value, json};

use super::super::{OrcaRunner, application, repo_root, stages};
use super::project_preset_refresh::replace_settings;
use crate::{golden, native_wall_clock::result_comparison_bytes};

#[test]
fn legacy_wall_order_marks_infill_first_changed_in_a_project() {
    check(("name", "project_settings"), true, "is_infill_first;;");
}

#[test]
fn legacy_wall_order_recognizes_a_mixed_case_project_name_key() {
    check(("NaMe", "project_settings"), true, "is_infill_first;;");
}

#[test]
fn legacy_wall_order_does_not_mark_changes_for_a_nonmatching_project_name_value() {
    check(("name", "Project_Settings"), true, ";;");
}

#[test]
fn project_name_alone_does_not_mark_infill_first_changed() {
    check(("name", "project_settings"), false, ";;");
}

const PROJECT: (&str, &str) = ("name", "project_settings");
const OTHER: (&str, &str) = ("name", "Project_Settings");
const CHANGES: &str = "different_settings_to_system";
const INNER_FIRST: &str = "infill/inner wall/outer wall";

#[test]
fn legacy_hybrid_support_marks_type_and_style_changed_in_a_project() {
    check_support(
        PROJECT,
        "hybrid(auto)",
        json!([]),
        "tree_hybrid",
        r#""support_type;support_style";;"#,
    );
}

#[test]
fn legacy_hybrid_support_derives_style_for_a_nonmatching_name_without_marking_changes() {
    check_support(OTHER, "hybrid(auto)", json!([]), "tree_hybrid", ";;");
}

#[test]
fn canonical_tree_support_keeps_the_authored_style_and_empty_change_list() {
    check_support(PROJECT, "tree(auto)", json!([]), "grid", ";;");
}

#[test]
fn legacy_hybrid_support_removes_stale_wall_order_without_duplicating_support_type() {
    check_support(
        PROJECT,
        "hybrid(auto)",
        json!(["wall_sequence;support_type", "", ""]),
        "tree_hybrid",
        r#""support_type;support_style";;"#,
    );
}

#[test]
fn legacy_inner_first_order_removes_stale_wall_order_from_each_change_column() {
    check_order(
        PROJECT,
        Some(INNER_FIRST),
        json!([
            "wall_sequence",
            "wall_sequence;filament_flow_ratio",
            "wall_sequence;machine_start_gcode"
        ]),
        "is_infill_first;filament_flow_ratio;machine_start_gcode",
    );
}

#[test]
fn legacy_outer_first_order_keeps_the_wall_order_change() {
    compare(
        PROJECT,
        [
            ("wall_infill_order", json!("infill/outer wall/inner wall")),
            ("wall_sequence", json!("outer wall/inner wall")),
            (CHANGES, json!(["wall_sequence", "", ""])),
        ],
        &[
            (CHANGES, r#""wall_sequence;is_infill_first";;"#),
            ("wall_sequence", "outer wall/inner wall"),
            ("is_infill_first", "1"),
        ],
    );
}

#[test]
fn legacy_wall_order_does_not_remove_changes_for_a_nonmatching_name() {
    compare(
        OTHER,
        [
            ("wall_infill_order", json!(INNER_FIRST)),
            (CHANGES, json!(["wall_sequence", "", ""])),
        ],
        &[(CHANGES, "wall_sequence;;"), ("is_infill_first", "0")],
    );
}

#[test]
fn no_legacy_order_keeps_the_wall_order_change() {
    check_order(
        PROJECT,
        None,
        json!(["wall_sequence", "", ""]),
        "wall_sequence;;",
    );
}

#[test]
fn legacy_wall_order_fills_an_empty_change_list() {
    check_order(PROJECT, Some(INNER_FIRST), json!([]), "is_infill_first;;");
}

#[test]
fn legacy_wall_order_leaves_an_empty_change_list_for_a_nonmatching_name() {
    check_order(OTHER, Some(INNER_FIRST), json!([]), ";;");
}

#[test]
fn no_legacy_order_leaves_an_empty_change_list() {
    check_order(PROJECT, None, json!([]), ";;");
}

fn check(name: (&str, &str), legacy_order: bool, changed: &str) {
    check_order(
        name,
        legacy_order.then_some(INNER_FIRST),
        json!(["", "", ""]),
        changed,
    );
}

fn check_order(name: (&str, &str), order: Option<&str>, columns: Value, changed: &str) {
    let patch = [(CHANGES, columns)]
        .into_iter()
        .chain(order.map(|order| ("wall_infill_order", json!(order))));
    let infill_first = if order.is_some() { "1" } else { "0" };
    compare(
        name,
        patch,
        &[(CHANGES, changed), ("is_infill_first", infill_first)],
    );
}

fn check_support(
    name: (&str, &str),
    support_type: &str,
    columns: Value,
    style: &str,
    changed: &str,
) {
    compare(
        name,
        [
            ("support_type", json!(support_type)),
            ("support_style", json!("grid")),
            (CHANGES, columns),
        ],
        &[
            (CHANGES, changed),
            ("support_type", "tree(auto)"),
            ("support_style", style),
        ],
    );
}

fn compare<'a>(
    (key, name): (&str, &str),
    patch: impl IntoIterator<Item = (&'a str, Value)>,
    expected: &[(&str, &str)],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = fs::read(repo_root().join("tests/parity/orca_cli_ender3.3mf")).unwrap();
    let mut settings = application::settings(&input).unwrap();
    settings.remove("name");
    settings.insert(key.to_owned(), json!(name));
    settings.extend(
        patch
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value)),
    );
    let project = runner.work.join("input.3mf");
    fs::write(&project, replace_settings(&input, &settings)).unwrap();
    let native = runner.work.join("native");
    let ares = runner.work.join("ares");
    let slice = |bin: &Path, cwd: &Path| {
        let output = cwd.join("out");
        fs::create_dir_all(&output).unwrap();
        let args = [
            "--slice",
            "1",
            "--outputdir",
            "out",
            project.to_str().unwrap(),
        ];
        stages::run_exact_with_env(bin, args.map(str::to_owned), &[], stages::Stage::Slice, cwd)
            .unwrap_or_else(|error| panic!("{error}; {cwd:?}"));
        output
    };
    let native = slice(runner.bin(), &native);
    let reference = fs::read_to_string(native.join("plate_1.gcode")).unwrap();
    for (key, token) in expected {
        let line = format!("; {key} = {token}");
        assert!(
            reference.lines().any(|actual| actual == line),
            "missing Native option {key} = {token}; {:?}",
            runner.work
        );
    }

    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &ares);
    assert_eq!(
        result_comparison_bytes(&fs::read(ares.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native.join("result.json")).unwrap()),
        "complete result.json: {:?}",
        runner.work
    );
    let actual = fs::read_to_string(ares.join("plate_1.gcode")).unwrap();
    let reference = without_banner(&reference);
    let actual = without_banner(&actual);
    if let Some(diff) = golden::first_difference(reference.as_bytes(), actual.as_bytes()) {
        panic!("whole G-code: {diff}; {:?}", runner.work);
    }
}

fn without_banner(gcode: &str) -> String {
    gcode
        .split_inclusive('\n')
        .filter(|line| !line.starts_with("; generated by "))
        .collect()
}
