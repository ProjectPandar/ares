use super::{Checks, fixtures::*};
use serde_json::{Value, json};

fn mixed(before: &mut Value, flags: &[bool]) {
    before["filament_is_mixed"] = json!(flags);
    before["filament_mixed_components"] = json!(["", "1,2", "2,1"]);
    before["filament_mixed_sublayer_ratios"] = json!(["", "25,75", "60,40"]);
    before["filament_mixed_gradient"] = json!([false, true, true]);
    before["filament_mixed_gradient_range"] = json!(["", "10:90", "20:80"]);
    before["filament_mixed_gradient_curve"] = json!(["", "linear", "ease"]);
    before["filament_mixed_gradient_per_part"] = json!([false, true, false]);
}

#[test]
fn mixed_snapshots_preserve_gradient_metadata_across_growth_shrink_and_colour_only() {
    let mut checks = Checks::default();
    let mut before = state(&[USER, PLA, ABS], 1);
    mixed(&mut before, &[false, false, true]);
    let trays = vec![
        tray(0, "pla", "PLA", "#111111"),
        tray(1, "petg", "PETG", "#222222"),
        tray(2, "abs", "ABS", "#333333"),
    ];
    for (label, items, mode) in [
        ("mixed-grow", trays.clone(), overwrite()),
        ("mixed-shrink", trays[..1].to_vec(), overwrite()),
        ("mixed-colour-only", trays.clone(), colour_only(Value::Null)),
    ] {
        checks.compare(
            label,
            &catalog(),
            &request(SINGLE, before.clone(), items, mode),
        );
    }
    mixed(&mut before, &[false, true, false]);
    before["filament_colour_type"] = json!([]);
    checks.compare(
        "mixed-non-trailing",
        &catalog(),
        &request(SINGLE, before, trays, colour_only(Value::Null)),
    );
    checks.finish();
}

#[test]
fn toolchanger_padding_only_extends_names() {
    let mut checks = Checks::default();
    let mut unavailable = vec![tray(0, "pla", "PLA", "#555555")];
    unavailable[0].1["filament_changed"] = json!(false);
    checks.compare(
        "toolchanger-padding",
        &catalog(),
        &request(TOOL, state(&["Unavailable"], 1), unavailable, overwrite()),
    );
    checks.finish();
}

#[test]
fn non_fff_is_rejected_before_native_printer_load_would_index_an_absent_default() {
    let mut checks = Checks::default();
    let mut catalog = catalog();
    let printer = catalog["vendors"][0]["files"]
        .as_object_mut()
        .unwrap()
        .values_mut()
        .find(|record| record["type"] == "machine" && record["name"] == SINGLE)
        .unwrap();
    printer["printer_technology"] = json!("SLA");
    checks.rejects(
        "non-fff-printer",
        &catalog,
        &request(SINGLE, state(&[PLA], 1), vec![], overwrite()),
        "FFF",
    );
    checks.finish();
}

#[test]
fn empty_stored_multi_colour_errors_only_when_written_with_entries() {
    let mut checks = Checks::default();
    let catalog = catalog();
    let mut before = state(&[PLA], 1);
    before["filament_multi_colour"] = json!([]);
    // PresetBundle.cpp:5111-5113 grows the option without a default (Config.hpp:688-700).
    checks.rejects(
        "empty-multi-colour-write",
        &catalog,
        &request(
            SINGLE,
            before.clone(),
            vec![tray(0, "pla", "PLA", "#666666")],
            overwrite(),
        ),
        "multi-colour",
    );
    checks.compare(
        "empty-multi-colour-noop",
        &catalog,
        &request(SINGLE, before, vec![empty(0, false)], overwrite()),
    );
    checks.finish();
}

#[test]
fn mapped_and_placeholder_modes_keep_defined_shifted_raw_index_results() {
    let mut checks = Checks::default();
    let own = user(
        "User Root",
        "",
        json!({"filament_id":"user-root","filament_type":["PLA"]}),
    );
    let catalog = catalog_with(&[], &[own]);
    let mut before = state(&[], 1);
    before["filament_colour"] = json!(["#123456"]);
    // The first staged entry makes the dropped second tray look past slot zero for an old preset.
    before["filaments"] = json!(["User Root"]);
    before["filament_colour_type"] = json!(["1"]);
    let trays = vec![
        tray(1, "user-root", "PLA", "#111111"),
        tray(2, "drop", "NYLON", "#222222"),
        tray(3, "user-root", "PLA", "#333333"),
    ];
    let mode = mapped(json!({"0":reference(2)}), true);
    checks.compare(
        "mapped-shifted-payload",
        &catalog,
        &request(SINGLE, before.clone(), trays.clone(), mode.clone()),
    );
    let mut invalid = trays;
    invalid.insert(2, empty(4, false));
    checks.rejects(
        "mapped-empty-outside-payload",
        &catalog,
        &request(SINGLE, before, invalid, mode),
        "prepared tray",
    );

    let items = vec![
        empty(0, false),
        tray(1, "pla", "PLA", "#111111"),
        tray(2, "petg", "PETG", "#222222"),
        empty(3, true),
    ];
    let common = super::fixtures::catalog();
    checks.compare(
        "placeholder-shifted-payload",
        &common,
        &request(SINGLE, state(&[ABS, PLA], 1), items, overwrite()),
    );
    let bad = vec![
        empty(0, false),
        empty(1, true),
        tray(2, "petg", "PETG", "#222222"),
    ];
    checks.rejects(
        "placeholder-outside-payload",
        &common,
        &request(
            SINGLE,
            state(&[ABS, PLA, PETG], 1),
            bad.clone(),
            overwrite(),
        ),
        "prepared tray",
    );
    let mut control = bad;
    control[0] = empty(0, true);
    checks.compare(
        "placeholder-aligned-neighbour",
        &common,
        &request(SINGLE, state(&[ABS, PLA, PETG], 1), control, overwrite()),
    );
    checks.finish();
}

#[test]
fn only_paths_that_index_missing_parallel_values_are_rejected() {
    let mut checks = Checks::default();
    let catalog = catalog();
    let loaded = vec![tray(0, "pla", "PLA", "#000001")];
    let mut before = state(&[PLA, PETG], 1);
    before["filament_colour_type"] = json!([]);
    checks.compare(
        "ragged-overwrite",
        &catalog,
        &request(SINGLE, before.clone(), loaded.clone(), overwrite()),
    );
    checks.compare(
        "ragged-unmapped",
        &catalog,
        &request(
            SINGLE,
            before.clone(),
            loaded.clone(),
            mapped(json!({}), false),
        ),
    );
    checks.rejects(
        "mapped-missing-types",
        &catalog,
        &request(
            SINGLE,
            before.clone(),
            loaded.clone(),
            mapped(json!({"0":reference(0)}), false),
        ),
        "colour type",
    );
    checks.rejects(
        "placeholder-missing-types",
        &catalog,
        &request(SINGLE, before, vec![empty(0, true)], overwrite()),
        "colour type",
    );
    let mut before = state(&[PLA], 1);
    before["filament_colour"] = json!([]);
    checks.rejects(
        "append-missing-colours",
        &catalog,
        &request(SINGLE, before, loaded.clone(), mapped(json!({}), true)),
        "colour",
    );
    let mut before = state(&[], 1);
    before["filament_colour"] = json!(["#000001"]);
    before["filament_colour_type"] = json!(["1"]);
    checks.rejects(
        "mapped-missing-names",
        &catalog,
        &request(
            SINGLE,
            before,
            loaded,
            mapped(json!({"0":reference(0)}), false),
        ),
        "preset",
    );
    checks.finish();
}

#[test]
fn flush_rebuild_preserves_non_square_stride_and_defined_odd_vector() {
    let mut checks = Checks::default();
    let catalog = catalog();
    let trays = vec![
        tray(-1, "pla", "PLA", "#111111"),
        tray(2, "petg", "PETG", "#222222"),
    ];
    let mut before = state(&[PLA], 1);
    before["flush_volumes_matrix"] = json!([11, 12, 13, 14, 15]);
    before["flush_volumes_vector"] = json!([7, 19, 27]);
    checks.compare(
        "non-square-flush-odd-vector",
        &catalog,
        &request(SINGLE, before, trays.clone(), overwrite()),
    );
    let mut before = state(&[PLA], 1);
    before["flush_volumes_vector"] = json!([7]);
    checks.rejects(
        "flush-missing-pair",
        &catalog,
        &request(SINGLE, before.clone(), trays.clone(), overwrite()),
        "flush volumes",
    );
    before["flush_multiplier"] = json!([]);
    checks.rejects(
        "flush-no-multiplier",
        &catalog,
        &request(SINGLE, before.clone(), trays, overwrite()),
        "flush multiplier",
    );
    checks.compare(
        "zero-sync-ignores-flush",
        &catalog,
        &request(SINGLE, before, vec![empty(0, false)], overwrite()),
    );
    checks.finish();
}

#[test]
fn rejects_invalid_keys_and_unloaded_active_presets() {
    let mut checks = Checks::default();
    let catalog = catalog();
    let mut fixture = request(SINGLE, state(&[PLA], 1), vec![], overwrite());
    for key in ["2147483648", "1.5"] {
        fixture["trays"] = json!({(key):tray(0,"pla","PLA","#111111").1});
        checks.rejects("invalid-signed-key", &catalog, &fixture, "invalid");
    }
    fixture["trays"] = json!({});
    fixture["printer"] = json!("Unloaded");
    checks.rejects("unloaded-printer", &catalog, &fixture, "printer");
    fixture["printer"] = json!(SINGLE);
    fixture["process"] = json!("Unloaded");
    checks.rejects("unloaded-process", &catalog, &fixture, "process");
    checks.finish();
}
