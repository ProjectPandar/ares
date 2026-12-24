use serde_json::json;

use super::super::OrcaRunner;
use super::support::{check_project_export_key, check_project_fixture, fixture_root};

const SLICE_0: &[&str] = &["--slice", "0", "--outputdir", "out"];
const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
const TWO_REGION: &str = "tests/parity/interface-shells/two-region-prism.3mf";
const TWO_CATEGORIES: &str = "tests/parity/bbl-type1-tower/two-categories.3mf";
const H2C: &str = "tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf";

#[test]
fn empty_list_printing_cases_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("empty-list-print");
    for key in [
        "extruder_offset",
        "filament_end_gcode",
        "filament_start_gcode",
        "nozzle_temperature",
        "nozzle_temperature_range_high",
        "nozzle_temperature_range_low",
    ] {
        check_project_fixture(
            &runner,
            &root,
            &format!("ender3-{key}"),
            (ENDER3, &[(key, json!([]))]),
            SLICE_0,
        );
    }
    for key in ["filament_is_support", "filament_soluble"] {
        check_project_fixture(
            &runner,
            &root,
            &format!("ender3-support-{key}"),
            (ENDER3, &[("enable_support", json!("1")), (key, json!([]))]),
            SLICE_0,
        );
    }
    for (fixture, label) in [
        (TWO_REGION, "two-region"),
        (TWO_CATEGORIES, "two-categories"),
        (H2C, "h2c"),
    ] {
        for key in ["filament_is_support", "filament_soluble"] {
            check_project_fixture(
                &runner,
                &root,
                &format!("{label}-{key}"),
                (
                    fixture,
                    &[
                        ("enable_prime_tower", json!("0")),
                        ("wipe", json!(["0", "0", "0", "0"])),
                        ("enable_support", json!("0")),
                        (key, json!([])),
                    ],
                ),
                SLICE_0,
            );
        }
    }
}

#[test]
fn two_categories_empty_list_values_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture_root("empty-list-values");
    for key in [
        "nozzle_temperature",
        "nozzle_temperature_initial_layer",
        "volumetric_speed_coefficients",
        "filament_wipe",
    ] {
        check_project_fixture(
            &runner,
            &root,
            &format!("slice-{key}"),
            (TWO_CATEGORIES, &[(key, json!([]))]),
            SLICE_0,
        );
    }
    check_project_export_key(
        &runner,
        &root,
        "retract-when-changing-layer-empty-bool",
        (
            TWO_CATEGORIES,
            &[("filament_retract_when_changing_layer", json!([""]))],
        ),
        (
            &["--export-3mf", "out/x.3mf"],
            "filament_retract_when_changing_layer",
            Some(&json!(["nil", "nil", "nil", "nil"])),
        ),
    );
}
