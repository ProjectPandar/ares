use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::super::{
    cli_no_check::{inventory, run},
    export_3mf_sliced_rejection::rewrite_project,
};
use super::{compare, outputs};
use crate::runner::{OrcaRunner, repo_root};

const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const CLOSE_FAN: &str = "--close-fan-the-first-x-layers";
const ANCHOR: &str = "--infill-anchor";

#[test]
fn empty_close_fan_first_layers_matches_native_default_on_x1c() {
    verify(X1C, "empty-close-fan-x1c", &[CLOSE_FAN, ""], None);
}

#[test]
fn empty_close_fan_first_layers_matches_native_default_on_mk4() {
    verify(MK4, "empty-close-fan-mk4", &[CLOSE_FAN, ""], None);
}

#[test]
fn empty_close_fan_first_layers_reads_the_registered_default_over_saved_two() {
    verify(
        X1C,
        "empty-close-fan-saved-two",
        &[CLOSE_FAN, ""],
        Some(json!(["2"])),
    );
}

#[test]
fn explicit_close_fan_first_layers_two_matches_native() {
    verify(X1C, "close-fan-two", &[CLOSE_FAN, "2"], None);
}

#[test]
fn negative_infill_anchor_matches_native() {
    verify(MK4, "infill-anchor-negative", &[ANCHOR, "-1"], None);
}

#[test]
fn negative_infill_anchor_percent_matches_native() {
    verify(
        MK4,
        "infill-anchor-negative-percent",
        &[ANCHOR, "-1%"],
        None,
    );
}

#[test]
fn positive_infill_anchor_matches_native() {
    verify(MK4, "infill-anchor-positive", &[ANCHOR, "20"], None);
}

fn verify(source: &str, label: &str, options: &[&str], close_fan: Option<Value>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(label);
    let saved = root.join("saved.3mf");
    let export = [
        OsString::from("--export-3mf"),
        saved.clone().into_os_string(),
        repo_root().join(source).into_os_string(),
    ];
    let result = run(runner.bin(), &root, "resave", &export);
    assert!(result.status.success(), "{root:?}: {result:?}");
    let input = if let Some(value) = close_fan {
        let bytes = rewrite_project(&fs::read(&saved).unwrap(), |name, text| {
            if name != "Metadata/project_settings.config" {
                return text.to_owned();
            }
            let mut config: Value = serde_json::from_str(text).unwrap();
            config["close_fan_the_first_x_layers"] = value.clone();
            config.to_string()
        });
        let path = root.join("edited.3mf");
        fs::write(&path, bytes).unwrap();
        path
    } else {
        saved
    };
    let mut argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .chain(options.iter().copied())
        .map(OsString::from)
        .collect();
    argv.push(input.into_os_string());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert!(native.status.success(), "{root:?}: {native:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let expected = root.join("native/cwd");
    let actual = root.join("ares/cwd");
    let files = inventory(&expected);
    assert_eq!(inventory(&actual), files, "{root:?}");
    for path in files.iter().filter(|name| name.ends_with(".log")) {
        assert_eq!(
            fs::read_to_string(actual.join(path)).unwrap(),
            fs::read_to_string(expected.join(path)).unwrap(),
            "{path} in {root:?}"
        );
    }
    compare(
        &outputs(&expected, true, &["plate_1.gcode"]),
        &outputs(&actual, true, &["plate_1.gcode"]),
        false,
        &root,
    );
}
