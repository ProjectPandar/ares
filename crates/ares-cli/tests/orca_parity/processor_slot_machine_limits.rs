//! `GCodeProcessor.cpp:5489,5507,5527,5542,5917,5941,6763-6794,7387,7511,7757-7815,7865`:
//! per-slot (`m_machine_config_idx`) axis max feedrate and axis max acceleration
//! on multi-nozzle exports across linear moves, arcs, and live `M201`/`M203` overrides.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use crate::runner::{native_api_cli::sha, native_stream_case};

const UPSTREAM: (&str, &[&str]) = (
    "processor-per-slot-machine-limits",
    &[
        "GCodeProcessor.cpp:5489-5549",
        "GCodeProcessor.cpp:5917-5946",
        "GCodeProcessor.cpp:6763-6794",
        "GCodeProcessor.cpp:7387,7511",
        "GCodeProcessor.cpp:7757-7815",
    ],
);

const H2C_06: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-type1-tower/h2c-0.6-two-heads.3mf");
const H2C_06_SHA256: &str = "2c2cc293aab3cc6c88f3b347a9cf62221428a18a1926a23793065262fc3a674f";

fn patch_h2c(changes: &[(&str, Value)]) -> Vec<u8> {
    assert_eq!(sha(H2C_06), H2C_06_SHA256, "base input SHA");
    let mut archive = zip::ZipArchive::new(Cursor::new(H2C_06)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings = serde_json::from_slice::<Value>(&bytes).unwrap();
            let map = settings.as_object_mut().unwrap();
            map.insert("enable_prime_tower".into(), json!("0"));
            map.insert("emit_machine_limits_to_gcode".into(), json!("0"));
            map.insert("machine_start_gcode".into(), json!(""));
            map.insert("disable_m73".into(), json!("0"));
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

fn check_case(label: &str, changes: &[(&str, Value)], expected_native_needle: &str) {
    let project = patch_h2c(changes);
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
fn h2c_per_slot_axis_max_speed_xy() {
    check_case(
        "h2c-slot-speed-xy",
        &[
            (
                "machine_max_speed_x",
                json!([
                    "500", "500", "500", "500", "500", "500", "30", "30", "30", "30"
                ]),
            ),
            (
                "machine_max_speed_y",
                json!([
                    "500", "500", "500", "500", "500", "500", "30", "30", "30", "30"
                ]),
            ),
        ],
        "M73 P0 R14",
    );
}

#[test]
fn h2c_per_slot_axis_max_acceleration_xy() {
    check_case(
        "h2c-slot-accel-xy",
        &[
            (
                "machine_max_acceleration_x",
                json!([
                    "20000", "20000", "20000", "20000", "20000", "20000", "200", "200", "200",
                    "200"
                ]),
            ),
            (
                "machine_max_acceleration_y",
                json!([
                    "20000", "20000", "20000", "20000", "20000", "20000", "200", "200", "200",
                    "200"
                ]),
            ),
        ],
        "M73 P0 R13",
    );
}

#[test]
fn h2c_per_slot_axis_max_speed_z_e() {
    check_case(
        "h2c-slot-speed-z-e",
        &[
            (
                "machine_max_speed_z",
                json!(["20", "20", "20", "20", "20", "20", "2", "2", "2", "2"]),
            ),
            (
                "machine_max_speed_e",
                json!(["60", "60", "60", "60", "60", "60", "4", "4", "4", "4"]),
            ),
        ],
        "M73 P0 R13",
    );
}

#[test]
fn h2c_per_slot_axis_max_speed_with_arc_fitting() {
    check_case(
        "h2c-slot-speed-xy-arc",
        &[
            ("enable_arc_fitting", json!("enabled")),
            (
                "machine_max_speed_x",
                json!([
                    "500", "500", "500", "500", "500", "500", "30", "30", "30", "30"
                ]),
            ),
            (
                "machine_max_speed_y",
                json!([
                    "500", "500", "500", "500", "500", "500", "30", "30", "30", "30"
                ]),
            ),
        ],
        "M73 P0 R14",
    );
}

#[test]
fn h2c_per_slot_m201_m203_set_all_slots_override() {
    check_case(
        "h2c-slot-m201-m203-override",
        &[
            (
                "machine_max_speed_x",
                json!([
                    "500", "500", "500", "500", "500", "500", "30", "30", "30", "30"
                ]),
            ),
            (
                "machine_max_speed_y",
                json!([
                    "500", "500", "500", "500", "500", "500", "30", "30", "30", "30"
                ]),
            ),
            (
                "machine_max_acceleration_x",
                json!([
                    "20000", "20000", "20000", "20000", "20000", "20000", "200", "200", "200",
                    "200"
                ]),
            ),
            (
                "machine_max_acceleration_y",
                json!([
                    "20000", "20000", "20000", "20000", "20000", "20000", "200", "200", "200",
                    "200"
                ]),
            ),
            (
                "layer_change_gcode",
                json!("{if layer_num == 5}M201 X600 Y600\nM203 X45 Y45{endif}"),
            ),
        ],
        "M203 X45 Y45",
    );
}
