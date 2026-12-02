use super::{
    OrcaRunner, native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive,
};
use serde_json::{Value, json};

const CUBE: &[u8] = include_bytes!(
    "../../../../../tests/parity/plane-path-object-bounds/hilbert-compensation0.3mf"
);

#[test]
fn default_concentric_bottom_starts_on_an_inner_ring() {
    compare("default", |length| length < 1.0);
}

#[test]
fn inward_concentric_bottom_starts_on_the_outer_ring() {
    compare("inward", |length| length > 5.0);
}

fn compare(order: &str, check_length: impl FnOnce(f64) -> bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Concentric bottom order requires a Native oracle");
        return;
    };
    let project = rewrite_archive(CUBE, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["bottom_surface_pattern"] = json!("concentric");
        settings["bottom_surface_fill_order"] = json!(order);
        Some(settings.to_string())
    });
    let reference = NativeCase::slice(&runner, &project, &format!("concentric-bottom-{order}-"));
    let length = first_ring_segment(&reference.native);
    assert!(
        check_length(length),
        "{order} starts with a {length} mm segment"
    );
    reference.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

fn first_ring_segment(gcode: &str) -> f64 {
    let bottom = gcode.split_once(";TYPE:Bottom surface\n").unwrap().1;
    let mut points = bottom
        .lines()
        .take_while(|line| !line.starts_with(";TYPE:"))
        .filter_map(|line| {
            let mut words = line.strip_prefix("G1 ")?.split_ascii_whitespace();
            let x: f64 = words.next()?.strip_prefix('X')?.parse().unwrap();
            let y: f64 = words.next()?.strip_prefix('Y')?.parse().unwrap();
            let extrusion: f64 = words.next()?.strip_prefix('E')?.parse().unwrap();
            (extrusion > 0.0).then_some((x, y))
        });
    let (x1, y1) = points.next().unwrap();
    let (x2, y2) = points.next().unwrap();
    (x2 - x1).hypot(y2 - y1)
}
