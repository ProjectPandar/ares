use super::temp_root;

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};

use crate::runner::OrcaRunner;

fn patched_r1() -> Vec<u8> {
    let source = include_bytes!("../../../../../tests/parity/semm-ramming/R1.3mf");
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            value["wipe_tower_x"] = json!(["80"]);
            value["wipe_tower_y"] = json!(["120"]);
            value["filament_diameter"] = json!(["1.75", "2.0"]);
            value["enable_pressure_advance"] = json!(["1", "1"]);
            value["adaptive_pressure_advance"] = json!(["1", "1"]);
            value["adaptive_pressure_advance_model"] = json!(["0,0,0\n0,0,0", "0,0,0\n0,0,0"]);
            bytes = serde_json::to_vec(&value).unwrap();
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::default().compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn warning_order_matches_native_for_layered_tower_and_adaptive_pa() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-warning-order-");
    let input = root.join("warning-order.3mf");
    fs::write(&input, patched_r1()).unwrap();
    let argv = [
        "--debug".into(),
        "2".into(),
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ]
    .map(OsString::from);
    let native = crate::case_support::cli_no_check::run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    let ares = crate::case_support::cli_no_check::run(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
    );
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(native.status.code(), Some(155), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        crate::case_support::cli_no_check::inventory(&ares_cwd.join("out")),
        crate::case_support::cli_no_check::inventory(&native_cwd.join("out")),
        "{root:?}"
    );
    let warning_lines = |cwd: &std::path::Path| {
        fs::read_to_string(cwd.join("00000.log"))
            .unwrap()
            .lines()
            .filter(|line| line.starts_with("got warnings:"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let native_warnings = warning_lines(&native_cwd);
    let ares_warnings = warning_lines(&ares_cwd);
    assert_eq!(native_warnings.len(), 3, "{root:?}: {native_warnings:?}");
    assert!(
        native_warnings[0].contains("Prime tower is too close to others"),
        "{root:?}"
    );
    assert!(
        native_warnings[1].contains("Different nozzle diameters"),
        "{root:?}"
    );
    assert!(
        native_warnings[2].contains("Adaptive pressure advance"),
        "{root:?}"
    );
    assert_eq!(ares_warnings, native_warnings, "{root:?}");
    assert_eq!(
        crate::native_wall_clock::result_comparison_bytes(
            &fs::read(ares_cwd.join("out/result.json")).unwrap()
        ),
        crate::native_wall_clock::result_comparison_bytes(
            &fs::read(native_cwd.join("out/result.json")).unwrap()
        ),
        "{root:?}"
    );
}
