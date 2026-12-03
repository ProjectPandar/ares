use serde_json::{Value, json};

use super::{
    CARTESIAN, cartesian_gradient, check_loaded_slice, compare_loaded_rejection,
    compare_loaded_rejection_with_profile, edit_settings,
};

const SHORT_CURVE: &str = "0.5,0.5";
const VALID_CURVE: &str = "0,0.2|1,0.8,,nan";

#[test]
fn rejects_a_gradient_range_without_two_floats() {
    compare_loaded_rejection(
        "cartesian-gradient-range-syntax",
        &gradient_settings(true, "0.20", ""),
        "filament_mixed_gradient_range: slot 3: expected two comma-separated floats, e.g. \"0.10,0.90\"\n",
    );
}

#[test]
fn rejects_a_gradient_range_with_an_endpoint_outside_the_open_interval() {
    compare_loaded_rejection(
        "cartesian-gradient-range-bounds",
        &gradient_settings(true, "0.20,1", ""),
        "filament_mixed_gradient_range: slot 3: start and end ratios must be in (0, 1)\n",
    );
}

#[test]
fn rejects_a_short_curve_from_a_loaded_process_profile() {
    check_curve_rejection(
        "cartesian-profile-short-curve",
        3,
        &gradient_settings(true, "0.20,0.80", ""),
        "filament_mixed_gradient_curve: slot 3: invalid curve (need at least 2 valid control points)\n",
    );
}

#[test]
fn reports_gradient_arity_curve_and_range_errors_in_key_order() {
    let project = edit_settings(&cartesian_gradient("1,2,3", "", true), |settings| {
        settings.get_mut("filament_mixed_gradient_range").unwrap()[3] = json!("0.20,1");
    });
    check_curve_rejection(
        "cartesian-gradient-arity-curve-range",
        4,
        &project,
        concat!(
            "filament_mixed_gradient: slot 4: gradient requires exactly 2 components\n",
            "filament_mixed_gradient_curve: slot 4: invalid curve (need at least 2 valid control points)\n",
            "filament_mixed_gradient_range: slot 4: start and end ratios must be in (0, 1)\n",
        ),
    );
}

#[test]
fn clears_a_short_curve_embedded_in_the_archive() {
    check_loaded_slice(
        "cartesian-embedded-short-curve",
        &gradient_settings(true, "", SHORT_CURVE),
        None,
        |gcode| check_footer(gcode, "filament_mixed_gradient_curve", ";;"),
    );
}

#[test]
fn retains_a_valid_curve_from_a_loaded_process_profile() {
    check_loaded_slice(
        "cartesian-profile-valid-curve",
        &gradient_settings(true, "0.20,0.80", ""),
        Some(&curve_profile(3, VALID_CURVE)),
        |gcode| {
            check_footer(
                gcode,
                "filament_mixed_gradient_curve",
                &format!(";;{VALID_CURVE}"),
            )
        },
    );
}

#[test]
fn retains_invalid_range_and_profile_curve_with_gradient_disabled() {
    check_loaded_slice(
        "cartesian-disabled-invalid-gradient",
        &gradient_settings(false, "0.20,1", ""),
        Some(&curve_profile(3, SHORT_CURVE)),
        |gcode| {
            check_footer(gcode, "filament_mixed_gradient_range", ";;0.20,1");
            check_footer(
                gcode,
                "filament_mixed_gradient_curve",
                &format!(";;{SHORT_CURVE}"),
            );
        },
    );
}

fn check_curve_rejection(name: &str, slots: usize, project: &[u8], diagnostics: &str) {
    compare_loaded_rejection_with_profile(
        name,
        project,
        diagnostics,
        Some(&curve_profile(slots, SHORT_CURVE)),
    );
}

fn gradient_settings(enabled: bool, range: &str, curve: &str) -> Vec<u8> {
    edit_settings(CARTESIAN, |settings| {
        settings.extend([
            (
                "filament_mixed_gradient".to_owned(),
                json!(["0", "0", if enabled { "1" } else { "0" }]),
            ),
            (
                "filament_mixed_gradient_range".to_owned(),
                json!(["", "", range]),
            ),
            (
                "filament_mixed_gradient_curve".to_owned(),
                json!(["", "", curve]),
            ),
        ]);
    })
}

fn curve_profile(slots: usize, curve: &str) -> Value {
    let mut curves = vec![""; slots];
    curves[slots - 1] = curve;
    json!({
        "type": "process",
        "from": "system",
        "name": "Gradient probe",
        "inherits": "",
        "print_extruder_id": ["1", "1"],
        "print_extruder_variant": ["Direct Drive Standard", "Direct Drive High Flow"],
        "filament_mixed_gradient_curve": curves,
    })
}

fn check_footer(gcode: &str, key: &str, expected: &str) {
    let prefix = format!("; {key} = ");
    assert_eq!(
        gcode.lines().find_map(|line| line.strip_prefix(&prefix)),
        Some(expected),
        "config footer for {key}"
    );
}
