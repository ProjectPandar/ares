use super::super::anchoring_zaa::sparse_infill_options::extrusion_xy;
use super::{NativeCase, OrcaRunner, TPMS_FK_SHARED, metadata, rewrite_archive};
use serde_json::{Value, json};

#[test]
fn tpms_d_single_line_keeps_a_shared_origin() {
    compare_shared("tpmsd", 1);
}

#[test]
fn tpms_d_double_line_keeps_a_shared_origin() {
    compare_shared("tpmsd", 2);
}

#[test]
fn separated_tpms_d_single_line_follows_each_body() {
    compare_separated("tpmsd", 1);
}

#[test]
fn separated_tpms_d_double_line_follows_each_body() {
    compare_separated("tpmsd", 2);
}

#[test]
fn separated_tpms_fk_single_line_follows_each_body() {
    compare_separated("tpmsfk", 1);
}

#[test]
fn separated_tpms_fk_double_line_follows_each_body() {
    compare_separated("tpmsfk", 2);
}

#[test]
fn gyroid_single_line_keeps_a_shared_origin() {
    compare_shared("gyroid", 1);
}

#[test]
fn gyroid_double_line_keeps_a_shared_origin() {
    compare_shared("gyroid", 2);
}

#[test]
fn separated_gyroid_single_line_follows_each_body() {
    compare_separated("gyroid", 1);
}

#[test]
fn separated_gyroid_double_line_follows_each_body() {
    compare_separated("gyroid", 2);
}

fn compare_shared(pattern: &str, multiline: u8) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Shared infill requires a Native oracle");
        return;
    };
    slice(&runner, pattern, multiline, 0).compare(metadata());
}

fn compare_separated(pattern: &str, multiline: u8) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Separated infill requires a Native oracle");
        return;
    };
    let shared = slice(&runner, pattern, multiline, 0);
    let separated = slice(&runner, pattern, multiline, 1);
    for role in ["Sparse infill", "Internal Bridge"] {
        assert_ne!(
            extrusion_xy(&shared.native, role),
            extrusion_xy(&separated.native, role),
            "separation must move Native {role} paths"
        );
    }
    separated.compare(metadata());
}

fn slice(runner: &OrcaRunner, pattern: &str, multiline: u8, separated: u8) -> NativeCase {
    let multiline = multiline.to_string();
    let separated = separated.to_string();
    let project = rewrite_archive(TPMS_FK_SHARED, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["sparse_infill_pattern"] = json!(pattern);
        settings["fill_multiline"] = json!(multiline);
        settings["separated_infills"] = json!(separated);
        Some(settings.to_string())
    });
    let case = NativeCase::slice_live(
        runner,
        &project,
        &format!("{pattern}-{multiline}-{separated}-"),
    );
    for (key, value) in [
        ("sparse_infill_pattern", pattern),
        ("fill_multiline", &multiline),
        ("separated_infills", &separated),
    ] {
        assert!(case.native.contains(&format!("\n; {key} = {value}\n")));
    }
    for role in ["Sparse infill", "Internal Bridge"] {
        assert!(!extrusion_xy(&case.native, role).is_empty(), "{role}");
    }
    case
}
