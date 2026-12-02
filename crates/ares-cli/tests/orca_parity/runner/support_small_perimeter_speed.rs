use super::{
    OrcaRunner, native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const GRID: &[u8] = include_bytes!(
    "../../../../../tests/parity/support-contact-overlap/k1-rectilinear-grid-base.3mf"
);

#[test]
fn zero_threshold_keeps_base_and_interface_speeds() {
    compare("disabled", "0", None, ["9000", "4800"]);
}

#[test]
fn short_support_and_interface_use_half_their_role_speeds_by_default() {
    compare("half", "15", None, ["4500", "2400"]);
}

#[test]
fn percent_override_scales_short_support_and_interface_speeds_by_role() {
    compare("quarter", "15", Some("25%"), ["2250", "1200"]);
}

fn compare(label: &str, threshold: &str, speed: Option<&str>, expected: [&str; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("Short support speeds require a Native oracle");
        return;
    };
    let project = rewrite_archive(GRID, |member, text| {
        if member != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["slow_down_for_layer_cooling"] = json!(["0"]);
        settings["small_support_perimeter_threshold"] = json!([threshold]);
        if let Some(speed) = speed {
            settings["small_support_perimeter_speed"] = json!([speed]);
        } else {
            assert_eq!(settings["small_support_perimeter_speed"], json!(["50%"]));
        }
        Some(settings.to_string())
    });
    let reference = NativeCase::slice(&runner, &project, &format!("short-support-{label}-"));
    for ((speeds, expected), role) in extrusion_feedrates(&reference.native)
        .into_iter()
        .zip(expected)
        .zip(["support", "support interface"])
    {
        assert!(
            speeds.contains(expected),
            "{label} {role} has {speeds:?}, expected F{expected}"
        );
    }
    reference.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

fn extrusion_feedrates(gcode: &str) -> [BTreeSet<&str>; 2] {
    let mut role = None;
    let mut feedrate = "";
    let mut speeds = [BTreeSet::new(), BTreeSet::new()];
    for line in gcode.lines() {
        if let Some(name) = line.strip_prefix(";TYPE:") {
            role = match name {
                "Support" => Some(0),
                "Support interface" => Some(1),
                _ => None,
            };
        } else if matches!(line, ";LAYER_CHANGE" | ";WIPE_START") {
            role = None;
        } else {
            let mut words = line.split(';').next().unwrap().split_ascii_whitespace();
            if !matches!(words.next(), Some("G0" | "G1" | "G2" | "G3")) {
                continue;
            }
            let mut moves_xy = false;
            let mut extrudes = false;
            for word in words {
                match word.as_bytes()[0] {
                    b'F' => feedrate = &word[1..],
                    b'X' | b'Y' => moves_xy = true,
                    b'E' => extrudes = word[1..].parse::<f64>().unwrap() > 0.0,
                    _ => (),
                }
            }
            if let Some(role) = role
                && moves_xy
                && extrudes
            {
                speeds[role].insert(feedrate);
            }
        }
    }
    speeds
}
