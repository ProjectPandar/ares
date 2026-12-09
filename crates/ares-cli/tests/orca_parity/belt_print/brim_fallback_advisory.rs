use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, artifacts,
    case_support::{cli_inventory, invoke_cli},
    golden::{GeneratorKind, first_difference, normalize_one_generator_line},
    native_wall_clock::result_comparison_bytes,
};

#[path = "brim_fallback_advisory/fifo.rs"]
mod fifo;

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
            compare_slice_artifacts(&warning.join("cwd"), &quiet.join("cwd"), &generator, 1);
        }
    }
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

fn compare_slice_artifacts(
    warning: &Path,
    quiet: &Path,
    generator: &GeneratorKind,
    plate_count: usize,
) {
    let json =
        |dir: &Path| result_comparison_bytes(&fs::read(dir.join("out/result.json")).unwrap());
    assert_eq!(json(warning), json(quiet), "result.json differs: {quiet:?}");

    let gcode = |dir: &Path, plate: usize| {
        let bytes = fs::read(dir.join(format!("out/plate_{plate}.gcode"))).unwrap();
        match generator {
            GeneratorKind::Orca => normalize_one_generator_line(&bytes, GeneratorKind::Orca)
                .unwrap_or_else(|error| panic!("{dir:?}: {error}")),
            GeneratorKind::Ares => bytes,
        }
    };
    for plate in 1..=plate_count {
        if let Some(diff) = first_difference(&gcode(warning, plate), &gcode(quiet, plate)) {
            panic!("plate {plate} G-code differs: {quiet:?}: {diff}");
        }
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
