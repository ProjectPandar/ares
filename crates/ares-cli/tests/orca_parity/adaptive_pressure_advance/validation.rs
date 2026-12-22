//! Print.cpp:2970-2993 and AdaptivePAProcessor.cpp:352-440 model warnings.
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::Path;

use serde_json::json;

use super::settings;
use crate::{
    CaseInputs, OrcaRunner,
    case_support::{cli_inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner,
};

const LOG: &str = "logs/diagnostics.log";
const BANNER: &str = "cli mode, Current OrcaSlicer Version 2.5.0\n";
const NO_MEASUREMENTS: &str = concat!(
    "Adaptive pressure advance is enabled for one or more extruders, but no ",
    "measurements have been entered in their Adaptive Pressure Advance model."
);
const INVALID_VALUES: &str = concat!(
    "The Adaptive Pressure Advance model for one or more extruders may ",
    "contain invalid values."
);
const SPACED_MODEL: &str =
    "0.027, 8.1416, 2000.0\n0.027, 20.354, 2000.0\n0.017, 8.1416, 10000.0\n0.017, 20.354, 10000.0";

#[test]
fn adaptive_pa_model_validation_warnings() {
    let Some(runner) = OrcaRunner::from_env().unwrap_or_else(|error| panic!("{error}")) else {
        return;
    };
    for (label, model, warning) in [
        ("default-placeholder", "0,0,0\n0,0,0", Some(NO_MEASUREMENTS)),
        ("empty-model", "", Some(NO_MEASUREMENTS)),
        ("spaced-values", SPACED_MODEL, None),
        (
            "flow-not-above-pa",
            "0.5,0.2,2000\n0.4,0.1,10000",
            Some(INVALID_VALUES),
        ),
        (
            "spaced-invalid-value",
            "0.027, 0, 2000.0",
            Some(INVALID_VALUES),
        ),
    ] {
        check_model(&runner, label, model, warning);
    }
}

fn check_model(runner: &OrcaRunner, label: &str, model: &str, warning: Option<&str>) {
    let (machine, process, mut filaments) = settings();
    let requested = [
        ("enable_pressure_advance", json!(["1"])),
        ("pressure_advance", json!(["0.035"])),
        ("adaptive_pressure_advance", json!(["1"])),
        ("adaptive_pressure_advance_model", json!([model])),
    ];
    for filament in &mut filaments {
        for (key, value) in &requested {
            filament.insert((*key).into(), value.clone());
        }
    }
    let exported = runner
        .export_case(
            &CaseInputs {
                label: &format!("adaptive-pa/validation/{label}"),
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &crate::smoke_overrides(),
            &runner::repo_root().join("tests/parity/cube10.stl"),
        )
        .unwrap();
    for (key, value) in &requested {
        runner::application::verify_value(&exported.project, key, value).unwrap();
    }
    let root = tempfile::Builder::new()
        .prefix("adaptive-pa-validation-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let native = root.join("native");
    let ares = root.join("ares");
    let project = sanitize_project(&exported.project);
    run_cli(runner.bin().as_path(), &native, &project);
    run_cli(ares_bin(), &ares, &project);

    let expected = match warning {
        Some(message) => format!("{BANNER}got warnings: {message}\n"),
        None => BANNER.to_owned(),
    };
    let native_log = fs::read_to_string(native.join("cwd").join(LOG)).unwrap();
    assert_eq!(native_log, expected, "unexpected Native log: {root:?}");
    let ares_log = fs::read_to_string(ares.join("cwd").join(LOG)).unwrap();
    assert_eq!(ares_log, native_log, "diagnostic log differs: {root:?}");
    assert_eq!(
        result_comparison_bytes(&fs::read(native.join("cwd/out/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(ares.join("cwd/out/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
    let native_gcode = fs::read(native.join("cwd/out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read(ares.join("cwd/out/plate_1.gcode")).unwrap();
    if let Err(diff) = compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode) {
        panic!("G-code differs for {label}: {diff}; {root:?}");
    }
}

fn ares_bin() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_ares"))
}

fn sanitize_project(input: &[u8]) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut member = reader.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        let bytes = match name.as_str() {
            "Metadata/project_settings.config" => {
                let mut config: serde_json::Map<String, serde_json::Value> =
                    serde_json::from_slice(&bytes).unwrap();
                for (key, value) in [
                    ("printer_settings_id", json!("")),
                    ("print_settings_id", json!("")),
                    ("filament_settings_id", json!([""])),
                    ("inherits_group", json!([""])),
                    ("print_compatible_printers", json!([])),
                    ("compatible_printers", json!([])),
                ] {
                    config.insert(key.to_owned(), value);
                }
                config.remove("flush_volumes_matrix");
                serde_json::to_vec(&config).unwrap()
            }
            "Metadata/slice_info.config" => std::str::from_utf8(&bytes)
                .unwrap()
                .replace(
                    "</config>",
                    concat!(
                        r#"<plate><metadata key="index" value="1"/>"#,
                        r#"<nozzle id="0" extruder_id="1" nozzle_diameter="0.4" volume_type="Standard"/>"#,
                        "</plate></config>",
                    ),
                )
                .into_bytes(),
            _ => bytes,
        };
        writer
            .start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn run_cli(bin: &Path, root: &Path, input: &[u8]) {
    let cwd = root.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let argv = [
        "--debug",
        "2",
        "--logfile",
        LOG,
        "--slice",
        "1",
        "--outputdir",
        "out",
        "input.3mf",
    ];
    assert_eq!(invoke_cli(bin, &cwd, &argv), Some(0), "{root:?}");
    let mut expected = vec![
        "input.3mf",
        "out/",
        "out/plate_1.gcode",
        "out/result.json",
        "logs/",
        LOG,
    ];
    expected.sort_unstable();
    assert_eq!(cli_inventory(&cwd), expected, "{root:?}");
}
