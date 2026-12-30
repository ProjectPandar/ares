use super::{OrcaRunner, VendorProfiles, export};
use crate::runner::{application, repo_root};
use serde_json::json;

fn compare((vendor, printer): (&str, &str), (process, filament): (&str, &str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let repo = repo_root();
    let profiles =
        VendorProfiles::load(&repo.join("OrcaSlicer/resources/profiles"), vendor).unwrap();
    let selection = crate::select_printer(&profiles, vendor, printer).unwrap();
    let exported = export(
        &runner,
        &profiles,
        &selection,
        &repo.join("tests/parity/cube10.stl"),
    )
    .unwrap_or_else(|error| panic!("{printer}: {error}"));
    for (key, value) in [
        ("printer_settings_id", json!(printer)),
        ("print_settings_id", json!(process)),
        ("filament_settings_id", json!([filament])),
    ] {
        application::verify_value(&exported.project, key, &value).unwrap();
    }
    let case = runner
        .slice_case(&exported)
        .unwrap_or_else(|error| panic!("{printer}: {error}"));
    let outcome = crate::compare_case(&case);
    assert_eq!(
        outcome.status, "PASS",
        "{printer}: {} ({:?})",
        outcome.detail, outcome.artifacts
    );
}

#[test]
fn a1_mini_0_4_standard_pla_matches_native() {
    compare(
        ("BBL", "Bambu Lab A1 mini 0.4 nozzle"),
        ("0.20mm Standard @BBL A1M", "Bambu PLA Basic @BBL A1M"),
    );
}

#[test]
fn a1_mini_0_6_standard_pla_matches_native() {
    compare(
        ("BBL", "Bambu Lab A1 mini 0.6 nozzle"),
        (
            "0.30mm Standard @BBL A1M 0.6 nozzle",
            "Bambu PLA Basic @BBL A1M",
        ),
    );
}

#[test]
fn x1_carbon_0_6_standard_pla_matches_native() {
    compare(
        ("BBL", "Bambu Lab X1 Carbon 0.6 nozzle"),
        (
            "0.30mm Standard @BBL X1C 0.6 nozzle",
            "Bambu PLA Basic @BBL X1C 0.6 nozzle",
        ),
    );
}

#[test]
fn p2s_0_4_standard_pla_matches_native() {
    compare(
        ("BBL", "Bambu Lab P2S 0.4 nozzle"),
        ("0.20mm Standard @BBL P2S", "Bambu PLA Basic @BBL P2S"),
    );
}

#[test]
fn p2s_0_6_standard_pla_matches_native() {
    compare(
        ("BBL", "Bambu Lab P2S 0.6 nozzle"),
        (
            "0.30mm Standard @BBL P2S 0.6 nozzle",
            "Bambu PLA Basic @BBL P2S 0.6 nozzle",
        ),
    );
}

#[test]
fn k1_0_6_standard_pla_matches_native() {
    compare(
        ("Creality", "Creality K1 (0.6 nozzle)"),
        (
            "0.30mm Standard @Creality K1 (0.6 nozzle)",
            "Generic PLA HF @Creality",
        ),
    );
}

#[test]
fn k2_0_6_standard_pla_matches_native() {
    compare(
        ("Creality", "Creality K2 0.6 nozzle"),
        (
            "0.30mm Standard @Creality K2 0.6 nozzle",
            "Generic PLA @Creality K2-all",
        ),
    );
}

#[test]
fn ender_3_v3_0_4_standard_pla_matches_native() {
    compare(
        ("Creality", "Creality Ender-3 V3 0.4 nozzle"),
        (
            "0.20mm Standard @Creality Ender-3 V3",
            "Generic PLA @Ender-3 V3-all",
        ),
    );
}

#[test]
fn ender_3_v3_0_6_optimal_pla_matches_native() {
    compare(
        ("Creality", "Creality Ender-3 V3 0.6 nozzle"),
        (
            "0.30mm Standard @Creality Ender-3 V3",
            "Generic PLA @Ender-3 V3-all",
        ),
    );
}

#[test]
fn centauri_carbon_0_4_standard_pla_matches_native() {
    compare(
        ("Elegoo", "Elegoo Centauri Carbon 0.4 nozzle"),
        ("0.20mm Standard @Elegoo CC 0.4 nozzle", "Elegoo PLA @ECC"),
    );
}

#[test]
fn centauri_carbon_0_6_standard_pla_matches_native() {
    compare(
        ("Elegoo", "Elegoo Centauri Carbon 0.6 nozzle"),
        ("0.30mm Standard @Elegoo CC 0.6 nozzle", "Elegoo PLA @ECC"),
    );
}
