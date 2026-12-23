use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const CONTROL: &[u8] = include_bytes!("../../../../tests/parity/fan-mixed-timing/control.3mf");

#[test]
fn m201_in_inch_mode_matches_native_on_converting_flavors() {
    for flavor in ["marlin", "marlin2", "klipper", "repetier"] {
        compare(
            m201_project(flavor),
            &format!("inch-m201-{flavor}-"),
            |gcode| {
                assert!(gcode.contains("\nG20\nM201 X14 Y14 Z4 E60\nG21\n"));
                assert!(gcode.contains("; estimated printing time"));
            },
        );
    }
}

#[test]
fn m201_in_inch_mode_keeps_reprapfirmware_unconverted() {
    compare(m201_project("reprapfirmware"), "inch-m201-rrf-", |gcode| {
        assert!(gcode.contains("\nG20\nM201 X14 Y14 Z4 E60\nG21\n"));
    });
}

#[test]
fn arc_ij_centre_scales_in_inch_mode() {
    let layer = "{if layer_num==3}G20\nG1 X4 Y4 F6000\nG2 X5 Y4 I0.5 J0 F3000\nG21\n{endif}";
    for flavor in ["marlin", "klipper"] {
        compare(
            arc_project(flavor, layer),
            &format!("inch-arc-ij-{flavor}-"),
            |gcode| {
                assert!(gcode.contains("\nG20\nG1 X4 Y4 F6000\nG2 X5 Y4 I0.5 J0 F3000\n"));
                assert!(gcode.contains("\nG21\n"));
                assert!(gcode.contains("; estimated printing time"));
            },
        );
    }
}

#[test]
fn arc_r_centre_matches_native_in_millimetre_mode() {
    let layer = "{if layer_num==3}G1 X4 Y4 F6000\nG2 X5 Y4 R0.5 F3000\n{endif}";
    for flavor in ["marlin", "klipper"] {
        compare(
            arc_project(flavor, layer),
            &format!("mm-arc-r-{flavor}-"),
            |gcode| {
                assert!(gcode.contains("\nG1 X4 Y4 F6000\n"));
                assert!(gcode.lines().any(|line| line == "G2 X5 Y4 R0.5 F3000"));
                assert!(gcode.contains("; estimated printing time"));
            },
        );
    }
}

#[test]
fn arc_r_centre_follows_native_double_scaling_in_inch_mode() {
    let layer = "{if layer_num==3}G20\nG1 X4 Y4 F6000\nG2 X5 Y4 R0.5 F3000\nG21\n{endif}";
    compare(
        arc_project("marlin", layer),
        "inch-arc-r-marlin-",
        |gcode| {
            assert!(gcode.contains("\nG20\nG1 X4 Y4 F6000\nG2 X5 Y4 R0.5 F3000\n"));
            assert!(gcode.contains("\nG21\n"));
            assert!(gcode.contains("; estimated printing time"));
        },
    );
}

#[test]
fn malformed_collinear_arc_in_machine_start_matches_native() {
    for flavor in ["marlin", "klipper"] {
        let project = rewrite(CONTROL, |config| {
            config["gcode_flavor"] = json!(flavor);
            config["disable_m73"] = json!("1");
            let start = config["machine_start_gcode"].as_str().unwrap_or("");
            config["machine_start_gcode"] =
                json!(format!("{start}\nG1 X0 Y0 F1200\nG2 X-1 Y0 I1 J0 F1200\n"));
        });
        compare(
            project,
            &format!("full-turn-start-arc-{flavor}-"),
            |gcode| {
                assert!(gcode.contains("G1 X0 Y0 F1200\nG2 X-1 Y0 I1 J0 F1200\n"));
                assert!(gcode.contains("; estimated printing time"));
            },
        );
    }
}

fn m201_project(flavor: &str) -> Vec<u8> {
    rewrite(CONTROL, |config| {
        config["gcode_flavor"] = json!(flavor);
        config["disable_m73"] = json!("0");
        config["silent_mode"] = json!("1");
        config["machine_start_gcode"] = json!(
            "M140 S60\nM104 S200\nG28\nG20\nM201 X14 Y14 Z4 E60\nG21\nG1 X20 Y20 F6000\nM109 S200\n"
        );
    })
}

fn arc_project(flavor: &str, layer: &str) -> Vec<u8> {
    rewrite(CONTROL, |config| {
        config["gcode_flavor"] = json!(flavor);
        config["disable_m73"] = json!("0");
        config["layer_change_gcode"] = json!(layer);
    })
}

fn compare(project: Vec<u8>, label: &str, inspect: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project, label);
    inspect(&case.native);
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn rewrite(source: &[u8], mut update: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut config: Value = serde_json::from_reader(entry).unwrap();
        update(&mut config);
        output
            .start_file(
                "Metadata/project_settings.config",
                SimpleFileOptions::DEFAULT,
            )
            .unwrap();
        serde_json::to_writer(&mut output, &config).unwrap();
    }
    output.finish().unwrap().into_inner()
}
