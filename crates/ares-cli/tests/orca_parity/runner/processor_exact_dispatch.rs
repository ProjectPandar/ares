//! Exact command-word dispatch for `G29`/`M622`/`M623` and `VM104`/`VM109`
//! (`docs/architecture/gcode-processor-exact-command-dispatch.md`).
//!
//! Failure inventory before the fix:
//! - `G290` is treated as `G29` by a prefix predicate and adds the 260 s delay.
//! - `VM109` does not synchronize the Klipper planner, shifting timing output.
//! - `VM104`/`VM109` do not update `MoveVertex::temperature`.

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

#[cfg(target_os = "linux")]
use std::{ffi::OsString, fs, path::Path};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive},
};
#[cfg(target_os = "linux")]
use crate::{
    artifacts,
    case_support::{cli_inventory, cli_run},
    golden::{GeneratorKind, normalize_one_generator_line},
    native_wall_clock::result_comparison_bytes,
};

const STOCK: &[u8] = include_bytes!("../../../../../tests/parity/replay/ender3-classic.3mf");
const KLIPPER: &[u8] =
    include_bytes!("../../../../../tests/parity/merged-jerk-tolerance/equal-control.3mf");

fn append_start_gcode(input: &[u8], suffix: &str) -> Vec<u8> {
    let suffix = suffix.to_owned();
    rewrite_archive(input, move |name, source| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(source).unwrap();
        let start = settings["machine_start_gcode"].as_str().unwrap();
        settings["machine_start_gcode"] = json!(format!("{start}\n{suffix}"));
        Some(settings.to_string())
    })
}

fn append_before_layer_gcode(input: &[u8], suffix: &str) -> Vec<u8> {
    let suffix = suffix.to_owned();
    rewrite_archive(input, move |name, source| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(source).unwrap();
        let start = settings["before_layer_change_gcode"].as_str().unwrap();
        settings["before_layer_change_gcode"] = json!(format!("{start}{suffix}"));
        Some(settings.to_string())
    })
}

fn set_layer_change_gcode(input: &[u8], template: &str) -> Vec<u8> {
    let template = template.to_owned();
    rewrite_archive(input, move |name, source| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(source).unwrap();
        settings["layer_change_gcode"] = json!(template);
        Some(settings.to_string())
    })
}

#[test]
fn lowercase_m204_matches_native_timing() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = append_before_layer_gcode(STOCK, "m204 S1\n");
    let case = NativeCase::slice_live(&runner, &project, "lowercase-m204-accel-");
    assert!(case.native.contains("\nm204 S1\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn m2040_prefix_is_not_m204() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = append_before_layer_gcode(STOCK, "M2040 S1\n");
    let case = NativeCase::slice_live(&runner, &project, "m2040-prefix-");
    assert!(case.native.contains("\nM2040 S1\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn lowercase_g1_moves_match_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = append_before_layer_gcode(
        STOCK,
        "g1 X50 Y50 F3000\ng1 X150 Y150 F3000\ng1 X50 Y50 F3000\n",
    );
    let case = NativeCase::slice_live(&runner, &project, "lowercase-g1-");
    assert!(case.native.contains("\ng1 X50 Y50 F3000\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn klipper_lowercase_set_velocity_limit_matches_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = append_before_layer_gcode(KLIPPER, "set_velocity_limit ACCEL=1\n");
    let case = NativeCase::slice_live(&runner, &project, "klipper-lowercase-setvel-");
    assert!(case.native.contains("\nset_velocity_limit ACCEL=1\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn marlin_set_velocity_limit_is_ignored_like_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = append_before_layer_gcode(STOCK, "SET_VELOCITY_LIMIT ACCEL=20000\n");
    let case = NativeCase::slice_live(&runner, &project, "marlin-setvel-ignored-");
    assert!(case.native.contains("\nSET_VELOCITY_LIMIT ACCEL=20000\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn m0_between_moves_is_ignored_like_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = set_layer_change_gcode(
        KLIPPER,
        "{if layer_num == 0}\nG1 X0 Y0 F6000\nG1 X50 Y0 F12000\nM0\nG1 X100 Y0 F12000\nG1 X150 Y0 F6000\n{endif}\n",
    );
    let case = NativeCase::slice_live(&runner, &project, "m0-between-moves-");
    assert!(case.native.contains("\nM0\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn m1_between_moves_synchronizes_like_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = set_layer_change_gcode(
        KLIPPER,
        "{if layer_num == 0}\nG1 X0 Y0 F6000\nG1 X50 Y0 F12000\nM1\nG1 X100 Y0 F12000\nG1 X150 Y0 F6000\n{endif}\n",
    );
    let case = NativeCase::slice_live(&runner, &project, "m1-between-moves-");
    assert!(case.native.contains("\nM1\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn g29_exact_word_ignores_g290_prefix_like_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = append_start_gcode(STOCK, "G290 ; G29 prefix probe");
    let case = NativeCase::slice_live(&runner, &project, "g29-exact-word-");
    assert!(case.native.contains("\nG290 ; G29 prefix probe\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn vm109_alias_synchronizes_klipper_like_native() {
    let runner = OrcaRunner::from_env()
        .unwrap()
        .expect("official v2.5.0 slicing oracle");
    let project = append_start_gcode(
        KLIPPER,
        "G1 X20 Y20 F6000\nVM109 S215 ; VM109 alias wait\nG1 X30 Y30 F6000",
    );
    let case = NativeCase::slice_live(&runner, &project, "vm109-klipper-sync-");
    assert!(case.native.contains("\nVM109 S215 ; VM109 alias wait\n"));
    case.compare(GenerationMetadata::default());
}

#[test]
fn vm104_vm109_update_move_vertex_temperature_like_native() {
    let oracle = crate::native_environment::binary("ARES_PROCGCODE_BIN")
        .expect("ARES_PROCGCODE_BIN Native GCodeProcessor oracle");
    let directory = tempfile::Builder::new()
        .prefix("vm-temp-oracle-")
        .tempdir()
        .unwrap();
    let input = directory.path().join("input.gcode");
    let csv = directory.path().join("moves.csv");
    let gcode =
        "M104 S200\nG1 X1 Y1 F1200\nVM104 S220\nG1 X2 Y2 F1200\nVM109 R230 T0\nG1 X3 Y3 F1200\n";
    std::fs::write(&input, gcode).unwrap();
    let output = std::process::Command::new(oracle)
        .arg("--process-gcode")
        .arg(&input)
        .arg("--dump-moves")
        .arg(&csv)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "native processor: {:?}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let native = std::fs::read_to_string(&csv).unwrap();
    let mut rows = native.lines();
    let header = rows.next().unwrap().split(',').collect::<Vec<_>>();
    let column = |name: &str| header.iter().position(|value| *value == name).unwrap();
    let (id_col, type_col, temp_col, internal_col) = (
        column("gcode_id"),
        column("type"),
        column("temperature"),
        column("internal_only"),
    );
    let expected = rows
        .map(|line| line.split(',').collect::<Vec<_>>())
        .filter(|row| row[internal_col] == "0")
        .map(|row| {
            (
                row[id_col].parse::<u32>().unwrap(),
                row[type_col].parse::<u8>().unwrap(),
                row[temp_col].parse::<f32>().unwrap().to_bits(),
            )
        })
        .collect::<Vec<_>>();
    let processed = ares_core::gcode_processor::process_gcode(
        gcode,
        &ares_core::ProjectSettings::default(),
        false,
        false,
    );
    let actual = processed
        .result
        .moves
        .iter()
        .filter(|vertex| !vertex.internal_only)
        .map(|vertex| {
            (
                vertex.gcode_id,
                vertex.move_type as u8,
                vertex.temperature.to_bits(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        actual, expected,
        "VM104/VM109 move-vertex temperature must match Native"
    );
}

#[cfg(target_os = "linux")]
const PROCESSOR_STATE_PROBE: &str = "G90\nM83\nG1 X30 Y30 Z0.5 E1 F6000\nG3 X60 Y60 F1200 E2\nG1 X80 Y80 E2 F2400\nG2 X90 Y40 R0 F600 E2\nG1 X100 Y50 E2 F2400\nG3 X110 Y60 I F900 E2\nG1 X120 Y70 E2 F2400\nG3 X130 Y80 J F900 E2\nG1 X140 Y90 E2 F2400\nM82\nG92\nM132 X Y Z E\nG1 X10 Y10 Z0.2 E12 F3000\nG1 X40 Y40 E13 F3000";

#[cfg(target_os = "linux")]
#[test]
fn invalid_arc_admission_and_m132_match_native_complete_processor_output() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = append_start_gcode(STOCK, PROCESSOR_STATE_PROBE);
    let root = tempfile::Builder::new()
        .prefix("processor-arc-m132-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, &project).unwrap();
    let argv: Vec<OsString> = [
        "--debug",
        "0",
        "--slice",
        "0",
        "--outputdir",
        "out",
        input.to_str().unwrap(),
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    let native = cli_run(runner.bin(), &root, "native", &argv);
    let ares = cli_run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native exit at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "exit at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "{root:?}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "result.json at {root:?}"
    );
    let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
    let native_text = normalize_one_generator_line(&native_gcode, GeneratorKind::Orca).unwrap();
    let ares_text = normalize_one_generator_line(&ares_gcode, GeneratorKind::Ares).unwrap();
    let native_text = String::from_utf8(native_text).unwrap();
    let ares_text = String::from_utf8(ares_text).unwrap();
    for line in PROCESSOR_STATE_PROBE.lines() {
        assert!(
            native_text.lines().any(|candidate| candidate == line),
            "Native missing probe line {line:?} at {root:?}"
        );
    }
    for suffix in [
        "; estimated printing time (normal mode) = ",
        "; estimated first layer printing time (normal mode) = ",
        "; filament used [mm] = ",
        "; total filament used [g] = ",
    ] {
        assert!(
            native_text.lines().any(|line| line.starts_with(suffix)),
            "Native missing {suffix} at {root:?}"
        );
        assert!(
            ares_text.lines().any(|line| line.starts_with(suffix)),
            "Ares missing {suffix} at {root:?}"
        );
    }
    assert_eq!(
        ares_text, native_text,
        "complete G-code including time statistics at {root:?}"
    );
}
