use super::{
    OrcaRunner, anchoring_zaa::sparse_infill_options::extrusion_xy, native_api_cli::NativeCase,
    profile_entry::plater_archive::rewrite_archive, separated_infills::two_bodies,
};
use ares_core::GenerationMetadata;
use regex::{Captures, Regex};
use serde_json::json;

const CUBE: &[u8] = include_bytes!(
    "../../../../../tests/parity/plane-path-object-bounds/archimedean-compensation01.3mf"
);

#[test]
fn archimedean_top_fill_centers_on_each_surface() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Surface centering requires a Native oracle");
        return;
    };
    let control = native(&runner, CUBE, "each_surface");
    assert!(!extrusion_xy(&control.native, "Top surface").is_empty());
    control.compare(metadata());
}

#[test]
fn archimedean_top_fill_centers_on_each_connected_body() {
    compare_centering(&sheared_cube(), "each_model");
}

#[test]
fn archimedean_top_fill_centers_on_the_whole_assembly() {
    compare_centering(CUBE, "each_assembly");
}

fn compare_centering(cube: &[u8], centering: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Surface centering requires a Native oracle");
        return;
    };
    let control = native(&runner, cube, "each_surface");
    let changed = native(&runner, cube, centering);
    let control_top = extrusion_xy(&control.native, "Top surface");
    let changed_top = extrusion_xy(&changed.native, "Top surface");
    assert!(!control_top.is_empty() && !changed_top.is_empty());
    assert!(
        control_top != changed_top,
        "{centering} must change Native top surface extrusion paths"
    );
    control.compare(metadata());
    changed.compare(metadata());
}

fn sheared_cube() -> Vec<u8> {
    let vertices = Regex::new(r#"<vertex x="([^"]+)" y="([^"]+)" z="([^"]+)"/>"#).unwrap();
    rewrite_archive(CUBE, |member, text| {
        (member.starts_with("3D/Objects/") && member.ends_with(".model")).then(|| {
            vertices
                .replace_all(text, |vertex: &Captures<'_>| {
                    let x = vertex[1].parse::<f64>().unwrap();
                    let z = vertex[3].parse::<f64>().unwrap();
                    let shifted_x = x + 0.2 * z;
                    format!(
                        r#"<vertex x="{shifted_x}" y="{}" z="{}"/>"#,
                        &vertex[2], &vertex[3]
                    )
                })
                .into_owned()
        })
    })
}

fn native(runner: &OrcaRunner, cube: &[u8], centering: &str) -> NativeCase {
    let input = two_bodies(cube, |settings| {
        settings["top_surface_pattern"] = json!("archimedeanchords");
        settings["center_of_surface_pattern"] = json!(centering);
        settings["separated_infills"] = json!("0");
    });
    NativeCase::slice(runner, &input, &format!("archimedean-top-{centering}-"))
}

fn metadata() -> GenerationMetadata {
    GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0)
}
