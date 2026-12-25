//! Bracket variables in custom G-code text (`legacy_variable_expansion`,
//! `PlaceholderParser.cpp:2364-2371`): only `[name]` and `[name[name]]`.

use super::{compare_refusal, compare_slice, temp_root};

use std::{ffi::OsString, fs, path::Path};

use crate::runner::{OrcaRunner, repo_root};

fn arguments(root: &Path, template: &str) -> Vec<OsString> {
    let fixtures = repo_root().join("tests/parity/direct-stl-process-compatibility");
    let mut machine: serde_json::Value =
        serde_json::from_slice(&fs::read(fixtures.join("machine.json")).unwrap()).unwrap();
    machine["layer_change_gcode"] = template.into();
    let path = root.join("machine.json");
    fs::write(&path, serde_json::to_vec(&machine).unwrap()).unwrap();
    [
        "--slice".into(),
        "0".into(),
        "--arrange".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!(
            "{};{}",
            path.display(),
            fixtures.join("process.json").display()
        )
        .into(),
        "--load-filaments".into(),
        fixtures.join("filament.json").into_os_string(),
        repo_root()
            .join("OrcaSlicer/tests/data/20mm_cube.obj")
            .into_os_string(),
    ]
    .to_vec()
}

fn assert_rejections(cases: &[(&str, &str)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for &(template, reason) in cases {
        let root = temp_root("sweep-legacy-brackets-");
        let (native, _) = compare_refusal(&runner, &root, &arguments(&root, template), 156);
        let message = String::from_utf8_lossy(&native.stderr);
        assert!(message.contains(reason), "{template:?}: {message}");
    }
}

#[test]
fn brackets_hold_only_a_variable_name() {
    const FORMAT: &str = "1. Expecting a legacy variable expansion format";
    const LITERAL: &str = "1. Expecting tag literal-char";
    assert_rejections(&[
        (";A[0]", FORMAT),
        (";A[ ]", FORMAT),
        (";A[if]", FORMAT),
        (";A[\"x\"]", FORMAT),
        (";[0] [nope]", FORMAT),
        (";A\n;B [-1] C\n;D", "2. Expecting a legacy variable"),
        (";A[layer_num+1]", LITERAL),
        (";A[layer num]", LITERAL),
        (";A[layer_num", LITERAL),
        (";A[nope]", "1: Variable does not exist"),
    ]);
}

#[test]
fn bracket_index_is_an_integer_variable() {
    assert_rejections(&[
        (";[nozzle_temperature[0]]", "1. Expecting an identifier."),
        (
            ";[nozzle_temperature[layer_num]",
            "1. Expecting tag literal-char",
        ),
        (";[nozzle_temperature[nope]]", "1: Variable does not exist"),
        (
            ";[nozzle_temperature[layer_z]]",
            "1: Indexing variable has to be integer",
        ),
        (
            ";[layer_num[layer_num]]",
            "1: Trying to index a scalar variable",
        ),
    ]);
}

#[test]
fn brackets_are_parsed_in_inactive_branches() {
    assert_rejections(&[
        (
            ";{if layer_num==9999}[0]{endif}",
            "1. Expecting a legacy variable",
        ),
        (
            ";{if layer_num>=0}ok{else}{if 1==1}[a b]{endif}{endif}",
            "1. Expecting tag literal-char",
        ),
    ]);
}

#[test]
fn bracket_variables_expand_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-legacy-brackets-");
    let template = ";[ layer_num ] [nozzle_temperature] [nozzle_temperature_0] \
        [nozzle_temperature[layer_num]] [ nozzle_temperature_ [ layer_num ] ]] \
        {if layer_num==9999}[nope] [nope[nope]]{endif}[max_layer_z]";
    compare_slice(&runner, &root, &arguments(&root, template));
}
