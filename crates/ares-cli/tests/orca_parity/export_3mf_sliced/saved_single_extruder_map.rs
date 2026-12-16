//! Single-extruder refresh resets the applied filament map in both Ares and Native.

use serde_json::{Value, json};

use super::{GCODE, comparator::Member, resaved::compare_with_save_options};

const FIXTURE: &str = "sequential-first-layer-nozzle-temperature/second-tool.3mf";
const SLICE: &[&str] = &["--slice", "1"];
const ROD_47_5: &[&str] = &["--extruder-clearance-height-to-rod", "47.5"];
const ROD_45: &[&str] = &["--extruder-clearance-height-to-rod", "45"];
const ROD_47_5_MAP_1_1: &[&str] = &[
    "--extruder-clearance-height-to-rod",
    "47.5",
    "--filament-map",
    "1,1",
];

fn member<'a>(members: &'a [Member], name: &str) -> &'a [u8] {
    let mut found = members.iter().filter(|entry| entry.name == name);
    let bytes = &found.next().unwrap().bytes;
    assert!(found.next().is_none(), "duplicate {name}");
    bytes
}

fn export_settings(members: &[Member]) -> Value {
    serde_json::from_slice(member(members, "Metadata/project_settings.config")).unwrap()
}

fn assert_export(members: &[Member], label: &str, nozzles: &[&str], raw_map: &[&str]) {
    let settings = export_settings(members);
    assert_eq!(
        settings["nozzle_diameter"],
        json!(nozzles),
        "{label} nozzle_diameter"
    );
    assert_eq!(
        settings["filament_map"],
        json!(raw_map),
        "{label} saved filament_map"
    );
    assert_eq!(
        settings["filament_map_2"],
        json!(["1"]),
        "{label} filament_map_2"
    );
    let (applied_map, applied_map_2) = if nozzles.len() == 1 {
        ("1,1", "0,0")
    } else {
        ("1,2", "0,1")
    };
    let gcode = std::str::from_utf8(member(members, GCODE)).unwrap();
    for (field, value) in [
        ("nozzle_diameter", nozzles.join(",")),
        ("filament_map", applied_map.to_owned()),
        ("filament_map_2", applied_map_2.to_owned()),
    ] {
        let line = format!("; {field} = {value}");
        assert!(
            gcode.lines().any(|actual| actual == line),
            "{label}: missing {line:?}"
        );
    }
}

fn assert_refreshed(members: &[Member], label: &str, raw_map: &[&str]) {
    assert_export(members, label, &["0.4"], raw_map);
}

fn assert_unrefreshed(members: &[Member], label: &str) {
    assert_export(members, label, &["0.4", "0.4"], &["1", "2"]);
}

#[test]
fn rod_resave_refreshes_to_one_nozzle_and_applies_map_1_1() {
    compare_with_save_options(FIXTURE, ROD_47_5, SLICE, |native, ares| {
        assert_refreshed(&native, "native", &["1", "2"]);
        assert_refreshed(&ares, "ares", &["1", "2"]);
    });
}

#[test]
fn bare_uptodate_refreshes_to_one_nozzle_and_applies_map_1_1() {
    compare_with_save_options(
        FIXTURE,
        &[],
        &["--slice", "1", "--uptodate"],
        |native, ares| {
            assert_refreshed(&native, "native", &["1", "2"]);
            assert_refreshed(&ares, "ares", &["1", "2"]);
        },
    );
}

#[test]
fn unrefreshed_slice_keeps_stored_two_nozzle_machine() {
    compare_with_save_options(FIXTURE, &[], SLICE, |native, ares| {
        assert_unrefreshed(&native, "native");
        assert_unrefreshed(&ares, "ares");
    });
}

#[test]
fn same_value_rod_resave_keeps_stored_two_nozzle_machine() {
    compare_with_save_options(FIXTURE, ROD_45, SLICE, |native, ares| {
        assert_unrefreshed(&native, "native");
        assert_unrefreshed(&ares, "ares");
    });
}

#[test]
fn explicit_map_resave_refreshes_to_one_nozzle() {
    compare_with_save_options(FIXTURE, ROD_47_5_MAP_1_1, SLICE, |native, ares| {
        assert_refreshed(&native, "native", &["1", "1"]);
        assert_refreshed(&ares, "ares", &["1", "1"]);
    });
}
