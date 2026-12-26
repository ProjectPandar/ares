use std::{ffi::OsString, fs};

use serde_json::json;

use crate::runner::{OrcaRunner, repo_root};

use super::{
    PROJECT_SETTINGS, SAVED_PROJECT, edit_project_settings_json, rewrite_3mf_member, run_both,
    work_root,
};

fn assert_flow_spacing_failure(
    prefix: &str,
    overrides: &[(&str, serde_json::Value)],
    no_check: bool,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = work_root(prefix);
    let archive = rewrite_3mf_member(
        &repo_root().join(SAVED_PROJECT),
        PROJECT_SETTINGS,
        |existing| edit_project_settings_json(existing.unwrap(), overrides),
    );
    let mut argv: Vec<OsString> = Vec::new();
    if no_check {
        argv.push("--no-check".into());
    }
    argv.extend([
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "input.3mf".into(),
    ]);
    let (native, ares) = run_both(&runner, &root, &argv, "out/result.json", |cwd| {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("input.3mf"), &archive).unwrap();
    });
    assert_eq!(native.code, Some(156), "native stderr:\n{}", native.stderr);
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
    let expected = "Invalid spacing supplied to Flow::with_spacing(), check your layer height and extrusion width.";
    assert!(
        native.stderr.contains(expected),
        "native stderr missing diagnostic:\n{}",
        native.stderr
    );
    assert!(
        ares.stderr.contains(expected),
        "ares stderr missing diagnostic:\n{}",
        ares.stderr
    );
}

#[test]
fn initial_layer_line_width_narrower_than_height_returns_flow_spacing_error() {
    assert_flow_spacing_failure(
        "flow-spacing-ilw-mm-",
        &[
            ("initial_layer_print_height", json!("0.2")),
            ("initial_layer_line_width", json!("0.15")),
        ],
        false,
    );
}

#[test]
fn initial_layer_line_width_percent_narrower_than_height_returns_flow_spacing_error() {
    assert_flow_spacing_failure(
        "flow-spacing-ilw-pct-",
        &[
            ("initial_layer_print_height", json!("0.2")),
            ("initial_layer_line_width", json!("40%")),
        ],
        false,
    );
}

#[test]
fn initial_layer_line_width_narrower_than_height_under_no_check_returns_flow_spacing_error() {
    assert_flow_spacing_failure(
        "flow-spacing-ilw-nocheck-",
        &[
            ("initial_layer_print_height", json!("0.2")),
            ("initial_layer_line_width", json!("0.05")),
        ],
        true,
    );
}
