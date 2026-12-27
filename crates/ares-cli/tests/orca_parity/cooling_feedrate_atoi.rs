//! `CoolingBuffer.cpp:408-412,985-1005`: C `atoi` modal feedrate prefix parsing
//! on fractional-without-leading-zero, overflowing integer, and non-finite `F` words.

use std::io::{Cursor, Read, Write};
use std::process::Command;

use serde_json::{Value, json};

use crate::runner::{native_api_cli::sha, native_stream_case};

const UPSTREAM: (&str, &[&str]) = (
    "cooling-feedrate-atoi",
    &["CoolingBuffer.cpp:408-412", "CoolingBuffer.cpp:985-1005"],
);

const REGULAR_CONTROL: &[u8] =
    include_bytes!("../../../../tests/parity/first-layer-travel-jerk/regular-control.3mf");
const REGULAR_CONTROL_SHA256: &str =
    "4abbd244d5d70ed4d1b9a9814189c2e7cd3a8dfb069d8c76f3809c13c199b739";

fn with_project_settings(fixture: &[u8], expected_sha: &str, overrides: Value) -> Vec<u8> {
    assert_eq!(sha(fixture), expected_sha, "base fixture sha mismatch");
    let map = overrides
        .as_object()
        .expect("overrides must be a JSON object");
    let mut reader = zip::ZipArchive::new(Cursor::new(fixture)).expect("valid 3mf zip");
    let mut out = Cursor::new(Vec::with_capacity(fixture.len()));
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
    let bytes = with_project_settings(
        REGULAR_CONTROL,
        REGULAR_CONTROL_SHA256,
        json!({
            "disable_m73": "0",
            "gcode_flavor": "marlin2",
            "layer_change_gcode": layer_change_gcode,
        }),
    );
    let digest = sha(&bytes);
    native_stream_case::check(UPSTREAM, case, &bytes, &digest, (false, |_, _| {}));
}

#[test]
fn fractional_feedrate_without_leading_zero() {
    check_layer_gcode("f-dot5", "G1 X10 Y20 F.5");
}

#[test]
fn signed_fractional_feedrate_without_leading_zero() {
    check_layer_gcode("f-signed-dot5", "G1 X10 Y20 F-.5\nG1 X11 Y21 F+.5");
}

#[test]
fn feedrate_only_fractional_dedup() {
    check_layer_gcode("f-only-dot5-dedup", "G1 F.5\nG1 F.5");
}

#[test]
fn overflowing_integer_feedrates() {
    check_layer_gcode(
        "f-overflow-int",
        "G1 X10 Y20 F99999999999\nG1 X11 Y21 F-99999999999",
    );
}

#[test]
fn nonfinite_feedrates_complete_without_panicking() {
    let work = tempfile::tempdir().expect("tempdir");
    for (label, gcode) in [
        ("f-nan", "G1 X10 Y20 FNaN"),
        ("f-inf", "G1 FInf"),
        ("f-neginf", "G1 F-Inf"),
    ] {
        let bytes = with_project_settings(
            REGULAR_CONTROL,
            REGULAR_CONTROL_SHA256,
            json!({
                "disable_m73": "0",
                "gcode_flavor": "marlin2",
                "layer_change_gcode": gcode,
            }),
        );
        let input = work.path().join(format!("{label}.3mf"));
        let out_dir = work.path().join(format!("{label}-out"));
        std::fs::write(&input, &bytes).expect("write 3mf");
        std::fs::create_dir_all(&out_dir).expect("create out dir");

        let output = Command::new(env!("CARGO_BIN_EXE_ares"))
            .args(["--slice", "0", "--outputdir"])
            .arg(&out_dir)
            .arg(&input)
            .output()
            .expect("run ares");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{label}: expected clean non-panicking exit 0, got {:?}\nstderr: {stderr}",
            output.status.code()
        );
        assert!(
            !stderr.contains("panicked at"),
            "{label}: unexpected panic in stderr: {stderr}"
        );
        let gcode_path = std::fs::read_dir(&out_dir)
            .expect("read out dir")
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().and_then(|ext| ext.to_str()) == Some("gcode"))
            .expect("emitted gcode file");
        let text = std::fs::read_to_string(gcode_path).expect("read emitted gcode");
        assert!(
            !text.contains("-2147483648") && !text.contains("nans"),
            "{label}: emitted non-finite timing sentinel"
        );
    }
}
