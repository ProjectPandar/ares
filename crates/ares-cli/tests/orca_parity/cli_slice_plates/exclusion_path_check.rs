#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use crate::{
    artifacts,
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const WARNING: &str = "A G-code move intersects a collision volume for extruder 1. This may cause a printer collision.";
const FIXTURE: &[u8] =
    include_bytes!("../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");

#[test]
fn multi_plate_start_gcode_hit_carries_warning_like_native() {
    verify("hit", "30x30,40x30,40x40,30x40", ["", WARNING]);
}

#[test]
fn multi_plate_without_exclusion_intersection_has_no_warning() {
    verify("miss", "150x150,170x150,170x170,150x170", ["", ""]);
}

fn verify(name: &str, exclude: &str, expected_messages: [&str; 2]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("exclusion-path-check-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, FIXTURE).unwrap();
    let argv: Vec<OsString> = [
        "--debug",
        "0",
        "--slice",
        "0",
        "--outputdir",
        "out",
        "--bed-exclude-volumes",
        exclude,
        "--machine-start-gcode",
        "G90\nG1 Z5 F5000\nG1 X10 Y10 F6000\nG1 X60 Y60 F6000",
        input.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    assert_eq!(native.stderr, b"", "{root:?}");
    assert_eq!(ares.stderr, b"", "{root:?}");

    let native_json = fs::read(root.join("native/cwd/out/result.json")).unwrap();
    let ares_json = fs::read(root.join("ares/cwd/out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_json),
        result_comparison_bytes(&native_json),
        "{root:?}"
    );
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        inventory(&root.join("native/cwd")),
        "{root:?}"
    );

    for (engine, bytes) in [("native", &native_json), ("ares", &ares_json)] {
        let value: Value = serde_json::from_slice(bytes).unwrap();
        assert_eq!(value["return_code"], 0, "{engine}: {root:?}");
        assert_eq!(
            value["warnings"],
            serde_json::json!([]),
            "{engine}: {root:?}"
        );
        let plates = value["sliced_plates"].as_array().unwrap();
        assert_eq!(plates.len(), 2, "{engine}: {root:?}");
        for (index, expected) in expected_messages.iter().enumerate() {
            assert_eq!(
                plates[index]["warning_message"],
                *expected,
                "{engine} plate {}: {root:?}",
                index + 1
            );
        }
    }
}
