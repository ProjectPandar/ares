//! Ignored attributes still cross the public XML validation boundary.

use super::{MODEL, OrcaRunner, fs, sha, with_attributes};
use crate::runner::stages;

#[test]
fn invalid_attribute_name_start_matches_native_rejection() {
    native_rejects_name("invalid-name-start", "1noise=\"ignored\"");
}

#[test]
fn invalid_qualified_attribute_name_matches_native_rejection() {
    native_rejects_name("invalid-qualified-name", "future:?noise=\"ignored\"");
}

fn native_rejects_name(label: &str, attributes: &str) {
    let project = with_attributes(&[(MODEL, "triangle", attributes)]);
    let root = tempfile::Builder::new()
        .prefix(&format!("model-xml-native-guard-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    let output = root.join("native");
    fs::write(&input, &project).unwrap();
    fs::create_dir(&output).unwrap();
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let failure = stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            output.to_str().unwrap().to_owned(),
            input.to_str().unwrap().to_owned(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap_err();
    assert_eq!(failure.kind, stages::FailureKind::Process);
    let captured = failure.captured.unwrap();
    assert_eq!(captured.code.map(|code| code.rem_euclid(256)), Some(250));
    assert!(String::from_utf8_lossy(&captured.stderr).contains("Loading of a model file failed."));
    fs::write(
        root.join("native-rejection.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "case": label, "input_sha256": sha(&project), "native_exit": captured.code,
            "native_first": true,
        }))
        .unwrap(),
    )
    .unwrap();
    let ares_root = check_rejection(label, project, "invalid project model XML:");
    fs::write(
        root.join("ares-root.json"),
        serde_json::to_vec(&ares_root).unwrap(),
    )
    .unwrap();
}

#[test]
fn ignored_attribute_cannot_hide_general_entity_reference() {
    rejects("general-entity", "future:noise=\"&undefined;\"");
}

#[test]
fn ignored_attribute_cannot_hide_illegal_literal_character() {
    rejects("illegal-character", "future:noise=\"\u{1}\"");
}

#[test]
fn ignored_attribute_cannot_hide_duplicate_raw_attribute() {
    rejects(
        "duplicate-attribute",
        "future:noise=\"a\" future:noise=\"b\"",
    );
}

#[test]
fn ignored_attributes_cannot_bypass_count_limit() {
    let attributes = (0..1_025)
        .map(|index| format!("future:noise{index}=\"ignored\""))
        .collect::<Vec<_>>()
        .join(" ");
    rejects("attribute-count", &attributes);
}

#[test]
fn ignored_attribute_cannot_hide_unescaped_ampersand() {
    rejects("unescaped-ampersand", "future:noise=\"a&b\"");
}

fn rejects(label: &str, attributes: &str) {
    check_rejection(
        label,
        with_attributes(&[(MODEL, "triangle", attributes)]),
        "invalid project model XML:",
    );
}

pub(super) fn check_rejection(
    label: &str,
    project: Vec<u8>,
    error_prefix: &str,
) -> std::path::PathBuf {
    let root = tempfile::Builder::new()
        .prefix(&format!("model-xml-guard-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, &project).unwrap();
    let api_error = ares_core::load_project(&project)
        .err()
        .map(|error| error.to_string());
    let cli = crate::runner::application::cli_command()
        .args(["slice", "-o"])
        .arg(root.join("ares.gcode"))
        .arg(&input)
        .output()
        .unwrap();
    fs::write(root.join("cli.stdout"), &cli.stdout).unwrap();
    fs::write(root.join("cli.stderr"), &cli.stderr).unwrap();
    fs::write(
        root.join("rejection.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "case": label, "api_error": api_error, "cli_exit": cli.status.code(),
            "native_comparison": false, "preserved_ares_xml_safety_policy": true,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(
        api_error.is_some_and(|error| error.starts_with(error_prefix)),
        "API guard at {root:?}"
    );
    assert!(!cli.status.success(), "CLI guard at {root:?}");
    assert!(
        String::from_utf8_lossy(&cli.stderr).contains(error_prefix),
        "CLI XML guard at {root:?}"
    );
    root
}
