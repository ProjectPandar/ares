//! `GCodeReader.cpp:94` and `GCodeProcessor.cpp:5287-5295`: `nan(payload)` word
//! parsing and `max_abs_delta == 0.0f` early return in `process_G1`.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use crate::runner::{native_api_cli::sha, native_stream_case};

const UPSTREAM: (&str, &[&str]) = (
    "processor-nonfinite-motion",
    &["GCodeReader.cpp:94", "GCodeProcessor.cpp:5287-5295"],
);

const REGULAR_CONTROL: &[u8] =
    include_bytes!("../../../../tests/parity/first-layer-travel-jerk/regular-control.3mf");
const REGULAR_CONTROL_SHA256: &str =
    "4abbd244d5d70ed4d1b9a9814189c2e7cd3a8dfb069d8c76f3809c13c199b739";

fn with_layer_change_gcode(layer_change_gcode: &str) -> Vec<u8> {
    assert_eq!(
        sha(REGULAR_CONTROL),
        REGULAR_CONTROL_SHA256,
        "base fixture sha mismatch"
    );
    let overrides = json!({
        "disable_m73": "0",
        "gcode_flavor": "marlin2",
        "layer_change_gcode": layer_change_gcode,
    });
    let map = overrides.as_object().expect("overrides object");
    let mut reader = zip::ZipArchive::new(Cursor::new(REGULAR_CONTROL)).expect("valid 3mf zip");
    let mut out = Cursor::new(Vec::with_capacity(REGULAR_CONTROL.len()));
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
                object.extend(map.iter().map(|(key, value)| (key.clone(), value.clone())));
                bytes = serde_json::to_vec_pretty(&config).expect("serialize config");
            }
            writer.start_file(&name, options).expect("start zip entry");
            writer.write_all(&bytes).expect("write zip entry");
        }
        writer.finish().expect("finish zip");
    }
    out.into_inner()
}

fn check_layer_gcode(case: &str, layer_change_gcode: &str) {
    let bytes = with_layer_change_gcode(layer_change_gcode);
    let digest = sha(&bytes);
    native_stream_case::check(UPSTREAM, case, &bytes, &digest, (false, |_, _| {}));
}

#[test]
fn extruder_nan_early_returns_without_poisoning_estimate() {
    check_layer_gcode("g1-e-nan", "G1 ENaN");
}

#[test]
fn extruder_nan_payload_matches_fast_float() {
    check_layer_gcode("g1-e-nan-payload", "G1 ENaN(123)");
}

#[test]
fn extruder_signed_nan_payload_matches_fast_float() {
    check_layer_gcode("g1-e-signed-nan-payload", "G1 E-NaN(abc_1)");
}
