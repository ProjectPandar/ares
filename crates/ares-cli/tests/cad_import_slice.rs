use std::{fs, path::PathBuf};

use assert_cmd::Command;
use predicates::prelude::*;

const MACHINE: &str = r#"{"type":"machine","name":"Acme A1 0.4 nozzle","from":"system","instantiation":"true","printer_model":"A1","printer_variant":"0.4","nozzle_diameter":["0.4"],"printable_area":["0x0","256x0","256x256","0x256"],"layer_change_gcode":"G92 E0"}"#;
const PROCESS: &str = r#"{"type":"process","name":"0.20mm Standard @A1","from":"system","instantiation":"true","layer_height":"0.2","compatible_printers":["Acme A1 0.4 nozzle"]}"#;
const FILAMENT: &str = r#"{"type":"filament","name":"Acme PLA","from":"system","instantiation":"true","filament_diameter":["1.75"],"filament_id":"AF000","filament_start_gcode":[""],"filament_end_gcode":[""]}"#;

fn cad_fixture(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../ares-core/tests/fixtures/cad")
        .join(rel)
}

fn assert_valid_gcode(gcode: &str) {
    assert!(!gcode.is_empty(), "expected non-empty G-code output");
    assert!(
        gcode
            .lines()
            .any(|line| line.starts_with("G1 X") && line.contains(" E")),
        "expected G1 extrusion moves in G-code output"
    );
}

#[test]
fn slice_subcommand_slices_step_and_stp_to_gcode() {
    let temp = tempfile::tempdir().unwrap();
    let options = temp.path().join("options.json");
    fs::write(
        &options,
        br#"{"layer_change_gcode":"G92 E0","sparse_infill_density":0}"#,
    )
    .unwrap();

    let step_path = cad_fixture("step/security_classification.step");
    let stp_path = temp.path().join("part.stp");
    fs::copy(&step_path, &stp_path).unwrap();

    for (label, input) in [("step", step_path), ("stp", stp_path)] {
        let output = temp.path().join(format!("{label}.gcode"));
        Command::cargo_bin("ares")
            .unwrap()
            .args([
                "slice",
                "--options",
                options.to_str().unwrap(),
                "-o",
                output.to_str().unwrap(),
                input.to_str().unwrap(),
            ])
            .assert()
            .success();

        let gcode = fs::read_to_string(&output).unwrap();
        assert_valid_gcode(&gcode);
    }
}

#[test]
fn direct_mode_slices_step_and_stp_with_load_settings() {
    let temp = tempfile::tempdir().unwrap();
    let machine = temp.path().join("machine.json");
    let process = temp.path().join("process.json");
    let filament = temp.path().join("filament.json");
    fs::write(&machine, MACHINE).unwrap();
    fs::write(&process, PROCESS).unwrap();
    fs::write(&filament, FILAMENT).unwrap();
    let settings = format!("{};{}", machine.display(), process.display());

    let step_path = cad_fixture("step/bear.step");
    let stp_path = temp.path().join("bear.stp");
    fs::copy(&step_path, &stp_path).unwrap();

    for (label, input) in [("step", step_path), ("stp", stp_path)] {
        let out_dir = temp.path().join(format!("presets-{label}"));
        fs::create_dir_all(&out_dir).unwrap();
        Command::cargo_bin("ares")
            .unwrap()
            .args([
                "--load-settings",
                &settings,
                "--load-filaments",
                filament.to_str().unwrap(),
                "--slice",
                "0",
                "--outputdir",
                out_dir.to_str().unwrap(),
                input.to_str().unwrap(),
            ])
            .assert()
            .success();

        let gcode = fs::read_to_string(out_dir.join("plate_1.gcode")).unwrap();
        assert_valid_gcode(&gcode);
    }
}

#[test]
fn slice_subcommand_slices_step_with_load_settings() {
    let temp = tempfile::tempdir().unwrap();
    let machine = temp.path().join("machine.json");
    let process = temp.path().join("process.json");
    let filament = temp.path().join("filament.json");
    // `ares slice --load-settings` preserves raw model coordinates (`Placement::None`),
    // so use a centered bed that encloses origin-centered STEP fixtures.
    let centered_machine = MACHINE.replace(
        r#"["0x0","256x0","256x256","0x256"]"#,
        r#"["-128x-128","128x-128","128x128","-128x128"]"#,
    );
    fs::write(&machine, centered_machine).unwrap();
    fs::write(&process, PROCESS).unwrap();
    fs::write(&filament, FILAMENT).unwrap();
    let settings = format!("{};{}", machine.display(), process.display());

    let output = temp.path().join("subcmd-step.gcode");
    Command::cargo_bin("ares")
        .unwrap()
        .args([
            "slice",
            "--load-settings",
            &settings,
            "--load-filaments",
            filament.to_str().unwrap(),
            "-o",
            output.to_str().unwrap(),
            cad_fixture("step/security_classification.step")
                .to_str()
                .unwrap(),
        ])
        .assert()
        .success();

    let gcode = fs::read_to_string(&output).unwrap();
    assert_valid_gcode(&gcode);
}

#[test]
fn malformed_and_unsupported_step_inputs_fail_clearly() {
    let temp = tempfile::tempdir().unwrap();
    let options = temp.path().join("options.json");
    fs::write(&options, b"{}").unwrap();

    let bad_step = temp.path().join("broken.step");
    fs::write(&bad_step, b"not a valid step file").unwrap();

    let unsupported = temp.path().join("model.iges");
    fs::write(&unsupported, b"IGES").unwrap();

    for (input, expected_err) in [
        (&bad_step, "Loading of a model file failed"),
        (&unsupported, "unsupported input extension"),
    ] {
        let output = temp.path().join("out.gcode");
        Command::cargo_bin("ares")
            .unwrap()
            .args([
                "slice",
                "--options",
                options.to_str().unwrap(),
                "-o",
                output.to_str().unwrap(),
                input.to_str().unwrap(),
            ])
            .assert()
            .failure()
            .stderr(predicate::str::contains(expected_err));
    }

    for input in [&bad_step, &unsupported] {
        let out_dir = temp.path().join("direct-bad");
        fs::create_dir_all(&out_dir).unwrap();
        Command::cargo_bin("ares")
            .unwrap()
            .args([
                "--slice",
                "0",
                "--outputdir",
                out_dir.to_str().unwrap(),
                input.to_str().unwrap(),
            ])
            .assert()
            .failure()
            .stderr(predicate::str::is_empty().not());
    }
}
