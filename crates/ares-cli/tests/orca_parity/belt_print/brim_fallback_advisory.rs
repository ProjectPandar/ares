use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, artifacts,
    case_support::{cli_inventory, fifo_case, invoke_cli},
    golden::{GeneratorKind, first_difference, normalize_one_generator_line},
    native_wall_clock::result_comparison_bytes,
};

const LOG: &str = "logs/diagnostics.log";
const BANNER: &str = "cli mode, Current OrcaSlicer Version 2.5.0\n";
const ADVISORY: &str = concat!(
    "Belt printers support outer and inner brim only. ",
    "Auto, Mouse ear and Painted brim are printed as Outer brim only, using Brim width.",
);

#[test]
fn logs_auto_brim_fallback_for_positive_width() {
    compare_log("auto_brim", ["2", "0", "0"], true, true);
}

#[test]
fn logs_mouse_ear_brim_fallback_for_positive_leading_length() {
    compare_log("brim_ears", ["0", "2", "0"], true, true);
}

#[test]
fn logs_painted_brim_fallback_for_positive_extra_width() {
    compare_log("painted", ["0", "0", "2"], true, true);
}

#[test]
fn ordinary_outer_brim_does_not_log_a_fallback() {
    compare_log("outer_only", ["2", "0", "0"], true, false);
}

#[test]
fn zero_size_auto_brim_does_not_log_a_fallback() {
    compare_log("auto_brim", ["0", "0", "0"], true, false);
}

#[test]
fn fixed_bed_auto_brim_does_not_log_a_belt_fallback() {
    compare_log("auto_brim", ["2", "0", "0"], false, false);
}

#[test]
fn suppresses_the_advisory_below_warning_verbosity_without_changing_slice_artifacts() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_root();
    let input = fixture("auto_brim", ["2", "0", "0"], true);
    for (name, bin, generator) in [
        ("native", runner.bin().as_path(), GeneratorKind::Orca),
        ("ares", ares_bin(), GeneratorKind::Ares),
    ] {
        let engine = root.join(name);
        let warning = engine.join("warning");
        run(bin, &warning, &input, Logging::Warning);
        for (name, logging) in [("error", Logging::Error), ("default", Logging::Default)] {
            let quiet = engine.join(name);
            run(bin, &quiet, &input, logging);
            compare_slice_artifacts(&warning.join("cwd"), &quiet.join("cwd"), &generator);
        }
    }
}

#[test]
fn fifo_validation_advisory_replaces_plate_start() {
    compare_fifo("auto_brim", true);
}

#[test]
fn fifo_outer_brim_preserves_ordinary_plate_start() {
    compare_fifo("outer_only", false);
}

fn compare_fifo(brim: &str, advisory: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_root();
    let project = root.join("input.3mf");
    fs::write(&project, fixture(brim, ["2", "0", "0"], true)).unwrap();
    let args = [
        "--debug",
        "2",
        "--logfile",
        LOG,
        "--slice",
        "1",
        "--outputdir",
        "out",
    ];
    let run = |bin, cwd, pipe| fifo_case::run(bin, cwd, &project, &args, (pipe, 0));
    let native_control = root.join("native-control");
    let native_dir = root.join("native-fifo");
    let ares_control = root.join("ares-control");
    let ares_dir = root.join("ares-fifo");
    run(runner.bin(), &native_control, false);
    let native = run(runner.bin(), &native_dir, true);
    check_fifo_artifacts(&native_control, &native_dir, &GeneratorKind::Orca, advisory);
    run(ares_bin(), &ares_control, false);
    let ares = run(ares_bin(), &ares_dir, true);
    check_fifo_artifacts(&ares_control, &ares_dir, &GeneratorKind::Ares, advisory);
    let report =
        |dir: &Path| result_comparison_bytes(&fs::read(dir.join("out/result.json")).unwrap());
    assert_eq!(report(&native_control), report(&ares_control), "{root:?}");

    let start = if advisory {
        json!({"plate_count":1,"plate_index":1,"plate_percent":0,"total_percent":3,"warning":ADVISORY})
    } else {
        json!({"message":"Slicing begins","plate_count":1,"plate_index":1,"plate_percent":4,"total_percent":6})
    };
    let first_plate_record = ares
        .iter()
        .position(|record| record["plate_index"] == 1)
        .unwrap();
    assert_eq!(ares[first_plate_record], start, "{root:?}");
    assert_eq!(
        ares[first_plate_record + 1]["message"],
        "Slicing mesh",
        "{root:?}"
    );
    let warnings: Vec<_> = ares
        .iter()
        .filter(|record| record.get("warning").is_some())
        .collect();
    assert_eq!(
        warnings,
        if advisory { vec![&start] } else { Vec::new() },
        "{root:?}"
    );
    assert_eq!(
        ares.iter()
            .filter(|record| record["message"] == "Slicing begins")
            .count(),
        usize::from(!advisory),
        "{root:?}"
    );

    let terminal = json!({"message":"All done, Success","plate_count":1,"plate_index":0,"plate_percent":100,"total_percent":100});
    assert_eq!(native.last(), Some(&terminal), "{root:?}");
    assert_eq!(ares.last(), Some(&terminal), "{root:?}");
    let mut remaining = ares.iter();
    for record in native {
        assert!(
            remaining.any(|candidate| *candidate == record),
            "missing ordered record {record} at {root:?}"
        );
    }
}

fn check_fifo_artifacts(control: &Path, pipe: &Path, generator: &GeneratorKind, advisory: bool) {
    let expected_log = if advisory {
        format!("{BANNER}got warnings: {ADVISORY}\n")
    } else {
        BANNER.to_owned()
    };
    for case in [control, pipe] {
        assert_eq!(
            cli_inventory(&case.join("out")),
            ["plate_1.gcode", "result.json"],
            "{case:?}"
        );
        assert_eq!(
            fs::read_to_string(case.join(LOG)).unwrap(),
            expected_log,
            "{case:?}"
        );
        let report: Value =
            serde_json::from_slice(&fs::read(case.join("out/result.json")).unwrap()).unwrap();
        assert_eq!(report["warnings"], json!([]), "{case:?}");
        assert_eq!(
            report["sliced_plates"][0]["warning_message"], "",
            "{case:?}"
        );
    }
    for file in ["stdout", "stderr"] {
        assert_eq!(
            fs::read(control.join(file)).unwrap(),
            fs::read(pipe.join(file)).unwrap(),
            "{file} at {pipe:?}"
        );
    }
    compare_slice_artifacts(control, pipe, generator);
}

fn compare_log(brim: &str, dimensions: [&str; 3], belt: bool, advisory: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_root();
    let input = fixture(brim, dimensions, belt);
    let native = root.join("native");
    let ares = root.join("ares");
    run(runner.bin(), &native, &input, Logging::Warning);
    run(ares_bin(), &ares, &input, Logging::Warning);

    let expected = if advisory {
        format!("{BANNER}got warnings: {ADVISORY}\n")
    } else {
        BANNER.to_owned()
    };
    let native_log = fs::read_to_string(native.join("cwd").join(LOG)).unwrap();
    assert_eq!(native_log, expected, "unexpected Native log: {root:?}");
    assert_eq!(
        fs::read_to_string(ares.join("cwd").join(LOG)).unwrap(),
        native_log,
        "diagnostic log differs: {root:?}"
    );
}

fn ares_bin() -> &'static Path {
    Path::new(env!("CARGO_BIN_EXE_ares"))
}

fn artifacts_root() -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix("belt-brim-fallback-advisory-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

enum Logging {
    Warning,
    Error,
    Default,
}

fn run(bin: &Path, root: &Path, input: &[u8], logging: Logging) {
    let cwd = root.join("cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("input.3mf"), input).unwrap();
    let mut argv = match logging {
        Logging::Warning => vec!["--debug", "2", "--logfile", LOG],
        Logging::Error => vec!["--debug", "1", "--logfile", LOG],
        Logging::Default => Vec::new(),
    };
    argv.extend(super::ARGS);
    assert_eq!(invoke_cli(bin, &cwd, &argv), Some(0), "{root:?}");

    let mut expected = vec!["input.3mf", "out/", "out/plate_1.gcode", "out/result.json"];
    if matches!(logging, Logging::Warning) {
        expected.extend(["logs/", LOG]);
    }
    expected.sort_unstable();
    assert_eq!(cli_inventory(&cwd), expected, "{root:?}");
    for path in [
        cwd.join("out/result.json"),
        root.join("stdout.log"),
        root.join("stderr.log"),
    ] {
        assert!(
            !fs::read_to_string(&path).unwrap().contains(ADVISORY),
            "{path:?}"
        );
    }
}

fn compare_slice_artifacts(warning: &Path, quiet: &Path, generator: &GeneratorKind) {
    let json =
        |dir: &Path| result_comparison_bytes(&fs::read(dir.join("out/result.json")).unwrap());
    assert_eq!(json(warning), json(quiet), "result.json differs: {quiet:?}");

    let gcode = |dir: &Path| {
        let bytes = fs::read(dir.join("out/plate_1.gcode")).unwrap();
        match generator {
            GeneratorKind::Orca => normalize_one_generator_line(&bytes, GeneratorKind::Orca)
                .unwrap_or_else(|error| panic!("{dir:?}: {error}")),
            GeneratorKind::Ares => bytes,
        }
    };
    if let Some(diff) = first_difference(&gcode(warning), &gcode(quiet)) {
        panic!("G-code differs: {quiet:?}: {diff}");
    }
}

fn fixture(brim: &str, [width, leading, extra]: [&str; 3], belt: bool) -> Vec<u8> {
    super::project_with(
        belt,
        false,
        &[
            ("belt_slice_rotation_angle", json!("45")),
            ("build_plate_tilt_x", json!("45")),
            ("brim_type", json!(brim)),
            ("brim_width", json!(width)),
            ("brim_object_gap", json!("0")),
            ("leading_brim_length", json!(leading)),
            ("extra_brim_width", json!(extra)),
            ("enable_prime_tower", json!("0")),
            ("enable_support", json!("0")),
            // Bypass the check for whether automatic supports should be enabled.
            ("enforce_support_layers", json!("1")),
            // Use embedded settings only, without installed preset compatibility lookups.
            ("printer_settings_id", json!("")),
            ("print_settings_id", json!("")),
            ("filament_settings_id", json!([""])),
            ("inherits_group", json!(["", "", ""])),
            ("print_compatible_printers", json!([])),
            ("compatible_printers", json!([])),
        ],
        false,
        |name, bytes| {
            match name {
            "Metadata/project_settings.config" => {
                let mut config: serde_json::Map<String, Value> =
                    serde_json::from_slice(&bytes).unwrap();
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
        }
        },
    )
}
