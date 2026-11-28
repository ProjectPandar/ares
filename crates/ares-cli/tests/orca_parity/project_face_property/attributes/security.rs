//! Ignored attributes still cross the public XML validation boundary.

use super::{MODEL, fs, with_attributes};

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
    let project = with_attributes(&[(MODEL, "triangle", attributes)]);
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
        api_error.is_some_and(|error| error.starts_with("invalid project model XML:")),
        "API guard at {root:?}"
    );
    assert!(!cli.status.success(), "CLI guard at {root:?}");
}
