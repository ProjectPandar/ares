//! `GCodeWriter.cpp:113-179,423-425,431-434,493-527,543-550,581-596` and
//! `GCode.cpp:6869`: per-extruder machine acceleration, travel acceleration,
//! XY/ZE jerk, and first-layer junction-deviation clamping.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use crate::runner::{native_api_cli::sha, native_stream_case};

const UPSTREAM: (&str, &[&str]) = (
    "writer-per-extruder-machine-limits",
    &[
        "PrintApply.cpp:1426",
        "GCodeWriter.cpp:113-179",
        "GCodeWriter.cpp:423-596",
        "GCode.cpp:6869",
    ],
);

const H2C_06: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf");
const H2C_06_SHA256: &str = "2c2cc293aab3cc6c88f3b347a9cf62221428a18a1926a23793065262fc3a674f";

const J1_DUAL: &[u8] =
    include_bytes!("../../../../tests/parity/brim-collision-volumes/j1-per-extruder.3mf");
const J1_DUAL_SHA256: &str = "d6052281b7fd864ec2ffa37190b8a161e1bca221bd735f8cb75d4c322443be41";

const RRF_SECOND_TOOL: &[u8] = include_bytes!(
    "../../../../tests/parity/sequential-first-layer-nozzle-temperature/second-tool.3mf"
);
const RRF_SECOND_TOOL_SHA256: &str =
    "4b42452f3624af826684df30222017d930d5a49acca24f885c2a671168e6b162";

fn patch_project(base: &[u8], expected_sha: &str, changes: &[(&str, Value)]) -> Vec<u8> {
    assert_eq!(sha(base), expected_sha, "base input SHA");
    let mut archive = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings = serde_json::from_slice::<Value>(&bytes).unwrap();
            let map = settings.as_object_mut().unwrap();
            for (key, value) in changes {
                map.insert((*key).to_owned(), value.clone());
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer
            .start_file(
                entry.name(),
                zip::write::SimpleFileOptions::default().compression_method(entry.compression()),
            )
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn check_case(
    base: &[u8],
    expected_sha: &str,
    label: &str,
    changes: &[(&str, Value)],
    expected_native_needle: &str,
) {
    let project = patch_project(base, expected_sha, changes);
    let digest = sha(&project);
    native_stream_case::check(
        UPSTREAM,
        label,
        &project,
        &digest,
        (false, |reference, _| {
            assert!(
                reference.native.contains(expected_native_needle),
                "expected Native {label} to contain {expected_native_needle:?}"
            );
        }),
    );
}

#[test]
fn bbl_h2c_per_extruder_accel_and_jerk_ze() {
    check_case(
        H2C_06,
        H2C_06_SHA256,
        "bbl-h2c-per-extruder-accel-jerk-ze",
        &[
            ("enable_prime_tower", json!("0")),
            (
                "machine_max_acceleration_extruding",
                json!([
                    "10000", "10000", "10000", "10000", "10000", "10000", "1800", "1800", "1800",
                    "1800"
                ]),
            ),
            (
                "machine_max_jerk_x",
                json!(["12", "12", "12", "12", "12", "12", "4", "4", "4", "4"]),
            ),
            (
                "machine_max_jerk_y",
                json!(["12", "12", "12", "12", "12", "12", "3", "3", "3", "3"]),
            ),
            (
                "machine_max_jerk_z",
                json!(["3", "3", "3", "3", "3", "3", "1.5", "1.5", "1.5", "1.5"]),
            ),
            (
                "machine_max_jerk_e",
                json!(["4", "4", "4", "4", "4", "4", "1.2", "1.2", "1.2", "1.2"]),
            ),
            (
                "default_acceleration",
                json!(["6000", "6000", "6000", "6000", "6000"]),
            ),
            ("default_jerk", json!(["9", "9", "9", "9", "9"])),
            ("outer_wall_jerk", json!(["7", "7", "7", "7", "7"])),
        ],
        "M205 X4 Y3 Z1.5 E1.2",
    );
}

#[test]
fn marlin2_two_slot_per_extruder_accel_travel_jerk() {
    check_case(
        J1_DUAL,
        J1_DUAL_SHA256,
        "marlin2-two-slot-accel-travel-jerk",
        &[
            ("printer_extruder_id", json!(["1", "2"])),
            (
                "printer_extruder_variant",
                json!(["Direct Drive Standard", "Direct Drive Standard"]),
            ),
            (
                "extruder_variant_list",
                json!(["Direct Drive Standard", "Direct Drive Standard"]),
            ),
            ("gcode_flavor", json!("marlin2")),
            (
                "machine_max_acceleration_extruding",
                json!(["8000", "8000", "1500", "1500"]),
            ),
            (
                "machine_max_acceleration_travel",
                json!(["9000", "9000", "1200", "1200"]),
            ),
            ("machine_max_jerk_x", json!(["15", "15", "4", "4"])),
            ("machine_max_jerk_y", json!(["14", "14", "3", "3"])),
            ("default_acceleration", json!(["6000", "6000"])),
            ("outer_wall_acceleration", json!(["5000", "5000"])),
            ("travel_acceleration", json!(["7000", "7000"])),
            ("default_jerk", json!(["10", "10"])),
            ("outer_wall_jerk", json!(["8", "8"])),
            ("travel_jerk", json!(["12", "12"])),
        ],
        "M204 P1500",
    );
}

#[test]
fn klipper_two_slot_per_extruder_xy_accel_and_scv() {
    check_case(
        J1_DUAL,
        J1_DUAL_SHA256,
        "klipper-two-slot-xy-accel-scv",
        &[
            ("printer_extruder_id", json!(["1", "2"])),
            (
                "printer_extruder_variant",
                json!(["Direct Drive Standard", "Direct Drive Standard"]),
            ),
            (
                "extruder_variant_list",
                json!(["Direct Drive Standard", "Direct Drive Standard"]),
            ),
            ("gcode_flavor", json!("klipper")),
            (
                "machine_max_acceleration_extruding",
                json!(["8000", "8000", "8000", "8000"]),
            ),
            (
                "machine_max_acceleration_x",
                json!(["7000", "7000", "1200", "1200"]),
            ),
            (
                "machine_max_acceleration_y",
                json!(["6000", "6000", "900", "900"]),
            ),
            ("machine_max_jerk_x", json!(["15", "15", "4", "4"])),
            ("machine_max_jerk_y", json!(["15", "15", "3", "3"])),
            ("default_acceleration", json!(["5000", "5000"])),
            ("default_jerk", json!(["10", "10"])),
            ("outer_wall_jerk", json!(["8", "8"])),
        ],
        "ACCEL=900",
    );
}

#[test]
fn rrf_two_slot_second_tool_accel_travel_jerk() {
    check_case(
        RRF_SECOND_TOOL,
        RRF_SECOND_TOOL_SHA256,
        "rrf-two-slot-second-tool-limits",
        &[
            ("printer_extruder_id", json!(["1", "2"])),
            (
                "printer_extruder_variant",
                json!(["Direct Drive Standard", "Direct Drive Standard"]),
            ),
            (
                "extruder_variant_list",
                json!(["Direct Drive Standard", "Direct Drive Standard"]),
            ),
            ("gcode_flavor", json!("reprapfirmware")),
            (
                "machine_max_acceleration_extruding",
                json!(["8000", "8000", "1400", "1400"]),
            ),
            (
                "machine_max_acceleration_travel",
                json!(["9000", "9000", "1100", "1100"]),
            ),
            ("machine_max_jerk_x", json!(["18", "18", "4", "4"])),
            ("machine_max_jerk_y", json!(["16", "16", "3", "3"])),
            ("default_acceleration", json!(["6000", "6000"])),
            ("travel_acceleration", json!(["7000", "7000"])),
            ("default_jerk", json!(["10", "10"])),
            ("outer_wall_jerk", json!(["8", "8"])),
        ],
        "M204 T1100",
    );
}

#[test]
fn marlin2_two_slot_second_tool_junction_deviation() {
    check_case(
        RRF_SECOND_TOOL,
        RRF_SECOND_TOOL_SHA256,
        "marlin2-two-slot-second-tool-jd",
        &[
            ("printer_extruder_id", json!(["1", "2"])),
            (
                "printer_extruder_variant",
                json!(["Direct Drive Standard", "Direct Drive Standard"]),
            ),
            (
                "extruder_variant_list",
                json!(["Direct Drive Standard", "Direct Drive Standard"]),
            ),
            ("gcode_flavor", json!("marlin2")),
            ("emit_machine_limits_to_gcode", json!("0")),
            (
                "machine_max_junction_deviation",
                json!(["0.08", "0.08", "0.02", "0.02"]),
            ),
            ("default_junction_deviation", json!(["0.05", "0.05"])),
        ],
        "M205 J0.020",
    );
}
