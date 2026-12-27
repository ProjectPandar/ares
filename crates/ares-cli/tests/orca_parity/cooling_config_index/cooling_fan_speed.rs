//! `CoolingBuffer.cpp:760-890`: fan speed ramp float arithmetic and the
//! float-local vs int-member emission test.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use crate::runner::native_api_cli::sha;

const ENDER3: &[u8] = include_bytes!("../../../../../tests/parity/orca_cli_ender3.3mf");
const ENDER3_SHA256: &str = "7fb06c23baed9c8e06757cc0f7128c827e0b232eaa2655af687e4708014037c5";

fn with_settings(overrides: Value) -> Vec<u8> {
    assert_eq!(sha(ENDER3), ENDER3_SHA256, "base fixture sha mismatch");
    let map = overrides.as_object().expect("overrides object");
    let mut reader = zip::ZipArchive::new(Cursor::new(ENDER3)).expect("valid 3mf");
    let mut out = Cursor::new(Vec::with_capacity(ENDER3.len()));
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut entry = reader.by_index(index).expect("zip entry");
            let name = entry.name().to_owned();
            let options =
                zip::write::SimpleFileOptions::default().compression_method(entry.compression());
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).expect("read entry");
            if name == "Metadata/project_settings.config" {
                let mut config: Value =
                    serde_json::from_slice(&bytes).expect("project_settings.config JSON");
                let object = config.as_object_mut().expect("config object");
                object.extend(map.iter().map(|(k, v)| (k.clone(), v.clone())));
                bytes = serde_json::to_vec_pretty(&config).expect("serialize config");
            }
            writer.start_file(&name, options).expect("start zip entry");
            writer.write_all(&bytes).expect("write zip entry");
        }
        writer.finish().expect("finish zip");
    }
    out.into_inner()
}

fn check_case(label: &str, upstream: &[&str], overrides: Value) {
    let bytes = with_settings(overrides);
    let digest = sha(&bytes);
    crate::runner::native_stream_case::check(
        ("cooling-fan-speed", upstream),
        label,
        &bytes,
        &digest,
        (false, |_, _| {}),
    );
}

#[test]
fn cooling_fan_ramp_uses_float_factor() {
    check_case(
        "ramp-f32-factor",
        &["CoolingBuffer.cpp:813-844"],
        json!({
            "fan_max_speed": ["45"],
            "fan_min_speed": ["45"],
            "full_fan_speed_layer": ["10"],
            "close_fan_the_first_x_layers": ["0"],
            "fan_cooling_layer_time": ["100"],
            "slow_down_layer_time": ["100"],
            "gcode_comments": "1",
            "disable_m73": "0",
        }),
    );
}

#[test]
fn cooling_fan_fractional_speed_repeats_like_native() {
    check_case(
        "fractional-speed-repeat",
        &["CoolingBuffer.cpp:760-890"],
        json!({
            "fan_max_speed": ["50.4"],
            "fan_min_speed": ["33.7"],
            "fan_cooling_layer_time": ["100"],
            "slow_down_layer_time": ["20"],
            "close_fan_the_first_x_layers": ["0"],
            "gcode_comments": "1",
            "disable_m73": "0",
        }),
    );
}
