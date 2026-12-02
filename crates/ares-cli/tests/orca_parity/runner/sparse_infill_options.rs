use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive},
};
use serde_json::{Value, json};

const CUBE: &[u8] = include_bytes!(
    "../../../../../tests/parity/plane-path-object-bounds/hilbert-compensation0.3mf"
);

#[test]
fn hilbert_corner_smoothing_changes_sparse_paths_like_native() {
    compare(
        "hilbert-corner-smoothing",
        &[],
        ("sparse_infill_smooth_factor", "0%", "35%"),
    );
}

#[test]
fn three_d_honeycomb_top_covers_change_sparse_paths_like_native() {
    compare(
        "honeycomb-top-covers",
        &[
            ("sparse_infill_pattern", "3dhoneycomb"),
            ("sparse_infill_density", "20%"),
            ("bottom_shell_layers", "3"),
            ("top_shell_layers", "3"),
        ],
        ("infill_complete_top", "0", "1"),
    );
}

fn compare(label: &str, fixed: &[(&str, &str)], (key, off, on): (&str, &str, &str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Sparse infill options require a Native oracle");
        return;
    };
    let [control, enabled] = [("off", off), ("on", on)].map(|(case, value)| {
        let project = rewrite_archive(CUBE, |name, text| {
            if name != "Metadata/project_settings.config" {
                return None;
            }
            let mut settings: Value = serde_json::from_str(text).unwrap();
            for &(fixed_key, fixed_value) in fixed {
                settings[fixed_key] = json!(fixed_value);
            }
            settings[key] = json!(value);
            Some(settings.to_string())
        });
        NativeCase::slice(&runner, &project, &format!("{label}-{case}-"))
    });
    let before = sparse_xy(&control.native);
    let after = sparse_xy(&enabled.native);
    assert!(!before.is_empty() && !after.is_empty(), "{label}");
    assert!(before != after, "{label} must change Native sparse paths");
    let metadata = ares_core::GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0);
    control.compare(metadata);
    enabled.compare(metadata);
}

pub(in crate::runner) fn sparse_xy(gcode: &str) -> Vec<Vec<&str>> {
    extrusion_xy(gcode, "Sparse infill")
}

pub(in crate::runner) fn extrusion_xy<'a>(gcode: &'a str, role: &str) -> Vec<Vec<&'a str>> {
    let mut in_role = false;
    let mut geometry = Vec::new();
    for line in gcode.lines() {
        if let Some(feature) = line.strip_prefix(";TYPE:") {
            in_role = feature == role;
        } else if matches!(line, ";LAYER_CHANGE" | ";WIPE_START") {
            in_role = false;
        } else if in_role {
            let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
            if !matches!(words.next(), Some("G1" | "G2" | "G3")) {
                continue;
            }
            let mut xy = Vec::new();
            let mut extruding = false;
            for word in words {
                match word.as_bytes()[0] {
                    b'X' | b'Y' | b'I' | b'J' => xy.push(word),
                    b'E' => extruding = word[1..].parse::<f64>().unwrap() > 0.0,
                    _ => (),
                }
            }
            if extruding && !xy.is_empty() {
                geometry.push(xy);
            }
        }
    }
    geometry
}
