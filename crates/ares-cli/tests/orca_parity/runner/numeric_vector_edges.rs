#![cfg(target_os = "linux")]

use std::{fs, path::Path, process::Command};

use serde_json::json;

#[path = "numeric_vector_edges/support.rs"]
mod support;

use super::{
    OrcaRunner,
    config_chain8::support::{check_project_fixture, fixture_root, refuse_project_code},
    preset_malformed::support as preset_support,
};
use crate::runner::repo_root;
use support::{
    EMPTY, FIXTURE0, FIXTURE1, FIXTURE2, INFO, SENTINEL, SETTINGS, SLICE_0, SLICE_1, THREE_MF,
    assert_preset_refusal, compare_preset_slice,
};

#[test]
fn embedded_bool_warning_keeps_raw_array_spaces() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("numeric-vector-warning-spaces");
    check_project_fixture(
        &runner,
        &root,
        "soluble-space-settings",
        (FIXTURE1, &[("filament_soluble", json!([" 1", "maybe"]))]),
        SETTINGS,
    );
    check_project_fixture(
        &runner,
        &root,
        "wipe-space-3mf",
        (FIXTURE0, &[("wipe", json!(["0", "  x", "1", " 1"]))]),
        THREE_MF,
    );
}
