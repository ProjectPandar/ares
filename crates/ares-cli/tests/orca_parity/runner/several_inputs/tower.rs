//! The global arrange stores one prime tower position per plate before the
//! settings are written (`OrcaSlicer.cpp:5782-5803,6335-6340`).
use serde_json::json;

use super::flag::{compare, edited};

const TWO_PLATES: &[u8] =
    include_bytes!("../../../../../../tests/parity/validation/print-bed-two-plates.3mf");
const BAMBU: &[u8] =
    include_bytes!("../../../../../../tests/parity/bbl-layer-object-labels/two-object.3mf");
const STL: &[u8] = include_bytes!("../../../../../../tests/parity/cube10.stl");
const SETTINGS: [&str; 2] = ["--export-settings", "out/o.json"];
const SETTINGS_ARRANGED: [&str; 4] = ["--export-settings", "out/o.json", "--arrange", "1"];

#[test]
fn exported_settings_hold_the_arranged_tower_position_of_every_plate() {
    let outside = edited(TWO_PLATES, None, |settings| {
        settings.insert("wipe_tower_x".into(), json!(["400"]));
        settings.insert("wipe_tower_y".into(), json!(["10", "400"]));
    });
    let without_tower = edited(TWO_PLATES, None, |settings| {
        settings.insert("enable_prime_tower".into(), json!("0"));
    });
    compare(&[
        (
            "two plates and a model",
            &[("t.3mf", TWO_PLATES), ("a.stl", STL)],
            &SETTINGS,
        ),
        (
            "two plates arranged",
            &[("t.3mf", TWO_PLATES)],
            &SETTINGS_ARRANGED,
        ),
        (
            "two plates and a model, not arranged",
            &[("t.3mf", TWO_PLATES), ("a.stl", STL)],
            &["--export-settings", "out/o.json", "--arrange", "0"],
        ),
        (
            "tower outside the bed",
            &[("t.3mf", &outside), ("a.stl", STL)],
            &SETTINGS,
        ),
        (
            "tower outside the bed, one input",
            &[("t.3mf", &outside)],
            &SETTINGS_ARRANGED,
        ),
        (
            "no prime tower",
            &[("t.3mf", &without_tower), ("a.stl", STL)],
            &SETTINGS,
        ),
    ]);
}

#[test]
fn a_loaded_printer_keeps_the_plate_size_of_the_project_for_the_tower() {
    let presets = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/validation/cli-exit/compat17");
    let preset = |name: &str| presets.join(name).to_str().unwrap().to_owned();
    let settings = format!(
        "{};{}",
        preset("machine-same-name.json"),
        preset("process-compatible-including.json")
    );
    let filament = preset("filament-generic-pla.json");
    let load = ["--load-settings", &settings, "--load-filaments", &filament];
    let files: [(&str, &[u8]); 2] = [("b.3mf", BAMBU), ("a.stl", STL)];
    compare(&[
        ("settings", &files, &[&SETTINGS[..], &load].concat()),
        ("models", &files, &[&["--export-stl"][..], &load].concat()),
    ]);
}
