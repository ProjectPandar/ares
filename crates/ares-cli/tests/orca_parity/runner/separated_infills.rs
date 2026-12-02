use super::{
    OrcaRunner, anchoring_zaa::sparse_infill_options::sparse_xy, native_api_cli::NativeCase,
    profile_entry::plater_archive::rewrite_archive,
};
use regex::{Captures, Regex};
use serde_json::{Value, json};

const CUBE: &[u8] = include_bytes!(
    "../../../../../tests/parity/plane-path-object-bounds/hilbert-compensation0.3mf"
);

const TPMS_FK_SHARED: &[u8] =
    include_bytes!("../../../../../tests/parity/tpms-fk-multiline-shared/two-bodies.3mf");

#[test]
fn tpms_fk_shared_single_line_matches_native() {
    let single_line = rewrite_archive(TPMS_FK_SHARED, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["fill_multiline"] = json!("1");
        Some(settings.to_string())
    });
    compare_shared_tpms_fk(&single_line, "tpms-fk-shared-single-line-");
}

#[test]
fn tpms_fk_shared_double_line_matches_native() {
    compare_shared_tpms_fk(TPMS_FK_SHARED, "tpms-fk-shared-double-line-");
}

fn compare_shared_tpms_fk(project: &[u8], label: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Shared TPMS-FK infill requires a Native oracle");
        return;
    };
    let case = NativeCase::slice_live(&runner, project, label);
    assert!(case.native.contains("\n; sparse_infill_pattern = tpmsfk\n"));
    assert!(case.native.contains("\n; separated_infills = 0\n"));
    assert!(!sparse_xy(&case.native).is_empty());
    case.compare(metadata());
}

#[test]
fn hilbert_infill_uses_one_box_by_default_for_disconnected_bodies() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Separated infill requires a Native oracle");
        return;
    };
    let control = native(&runner, "0", "shared");
    assert!(!sparse_xy(&control.native).is_empty());
    control.compare(metadata());
}

#[test]
fn separated_hilbert_infill_uses_each_connected_body_box() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Separated infill requires a Native oracle");
        return;
    };
    let control = native(&runner, "0", "shared");
    let separate = native(&runner, "1", "separate");
    let shared_paths = sparse_xy(&control.native);
    let separate_paths = sparse_xy(&separate.native);
    assert!(!shared_paths.is_empty() && !separate_paths.is_empty());
    assert!(
        shared_paths != separate_paths,
        "separate body bounds must change Native sparse paths"
    );
    separate.compare(metadata());
}

#[test]
fn grid_infill_uses_one_box_by_default_for_disconnected_bodies() {
    compare_grid_control("1");
}

#[test]
fn trapezoidal_grid_infill_uses_one_box_by_default_for_disconnected_bodies() {
    compare_grid_control("2");
}

#[test]
fn separated_grid_infill_uses_each_connected_body_box() {
    compare_separated_grid("1");
}

#[test]
fn separated_trapezoidal_grid_infill_uses_each_connected_body_box() {
    compare_separated_grid("2");
}

fn compare_grid_control(multiline: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Separated Grid infill requires a Native oracle");
        return;
    };
    let control = grid_native(&runner, multiline, "0");
    assert!(!sparse_xy(&control.native).is_empty());
    control.compare(metadata());
}

fn compare_separated_grid(multiline: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Separated Grid infill requires a Native oracle");
        return;
    };
    let control = grid_native(&runner, multiline, "0");
    let separated = grid_native(&runner, multiline, "1");
    let shared_paths = sparse_xy(&control.native);
    let separated_paths = sparse_xy(&separated.native);
    assert!(!shared_paths.is_empty() && !separated_paths.is_empty());
    assert_ne!(shared_paths, separated_paths);
    separated.compare(metadata());
}

fn grid_native(runner: &OrcaRunner, multiline: &str, separated: &str) -> NativeCase {
    let input = two_bodies(CUBE, |settings| {
        settings["sparse_infill_pattern"] = json!("grid");
        settings["fill_multiline"] = json!(multiline);
        settings["separated_infills"] = json!(separated);
    });
    NativeCase::slice(
        runner,
        &input,
        &format!("grid-{multiline}-separated-{separated}-"),
    )
}

fn metadata() -> ares_core::GenerationMetadata {
    ares_core::GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0)
}

fn native(runner: &OrcaRunner, separate: &str, label: &str) -> NativeCase {
    let input = two_bodies(CUBE, |settings| {
        settings["separated_infills"] = json!(separate);
    });
    NativeCase::slice(runner, &input, &format!("hilbert-body-bounds-{label}-"))
}

pub(super) fn two_bodies(cube: &[u8], edit_settings: impl Fn(&mut Value)) -> Vec<u8> {
    let vertices = Regex::new(r#"<vertex x="([^"]+)" y="([^"]+)" z="([^"]+)"/>"#).unwrap();
    let triangles = Regex::new(r#"<triangle v1="(\d+)" v2="(\d+)" v3="(\d+)"/>"#).unwrap();
    rewrite_archive(cube, |member, text| {
        if member == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_str(text).unwrap();
            edit_settings(&mut settings);
            Some(settings.to_string())
        } else if member.starts_with("3D/Objects/") && member.ends_with(".model") {
            assert_eq!(vertices.find_iter(text).count(), 8);
            assert_eq!(triangles.find_iter(text).count(), 12);
            let mut model = text.to_owned();
            let second_vertices: String = vertices
                .captures_iter(text)
                .map(|v: Captures<'_>| {
                    let x = v[1].parse::<f64>().unwrap() + 32.0;
                    let y = v[2].parse::<f64>().unwrap() + 8.0;
                    format!(r#"<vertex x="{x}" y="{y}" z="{}"/>"#, &v[3])
                })
                .collect();
            model.insert_str(model.find("</vertices>").unwrap(), &second_vertices);
            let second_triangles: String = triangles
                .captures_iter(text)
                .map(|triangle: Captures<'_>| {
                    let [a, b, c] =
                        [1, 2, 3].map(|index| triangle[index].parse::<usize>().unwrap() + 8);
                    format!(r#"<triangle v1="{a}" v2="{b}" v3="{c}"/>"#)
                })
                .collect();
            model.insert_str(model.find("</triangles>").unwrap(), &second_triangles);
            Some(model)
        } else {
            None
        }
    })
}
