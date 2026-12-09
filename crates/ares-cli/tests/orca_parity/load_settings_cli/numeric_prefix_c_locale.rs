//! Config.hpp:847–853,941–954,1266–1272,1384–1391,1461–1475: public
//! numeric-prefix parity for the float families. The Native receipt is
//! generated at runtime; no Native output is committed.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::runner::stages;

macro_rules! parity_case {
    ($name:ident, $label:literal, $source_index:literal, $key:literal, $value:literal) => {
        #[tokio::test]
        async fn $name() {
            let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
                return;
            };
            run_case(&runner, $label, $source_index, $key, $value);
        }
    };
}

parity_case!(
    numeric_prefix_overflow_percent_prefix,
    "overflow-percent-prefix",
    1,
    "small_support_perimeter_speed",
    "1e999%"
);
parity_case!(
    numeric_prefix_nbsp_prefix,
    "nbsp-prefix",
    1,
    "small_support_perimeter_speed",
    "\u{a0}1.25\u{a0}%"
);

// `preferred_orientation` is excluded because its load-settings CLI path is an
// existing separate mismatch (Native 1.25, Ares 0), independent of this slice.
parity_case!(
    numeric_prefix_float_control,
    "control-float",
    1,
    "layer_height",
    "0.21"
);
parity_case!(
    numeric_prefix_floats_control,
    "control-floats",
    2,
    "filament_dev_ams_drying_time",
    "1.25"
);
parity_case!(
    numeric_prefix_percent_control,
    "control-percent",
    1,
    "ironing_flow",
    "1.25%"
);
parity_case!(
    numeric_prefix_percents_control,
    "control-percents",
    0,
    "retract_after_wipe",
    "1.25%"
);
parity_case!(
    numeric_prefix_float_or_percent_control,
    "control-float-or-percent",
    1,
    "max_travel_detour_distance",
    "1.25%"
);
parity_case!(
    numeric_prefix_floats_or_percents_control,
    "control-floats-or-percents",
    1,
    "small_support_perimeter_speed",
    "1.25%"
);

#[tokio::test]
async fn numeric_prefix_float_overflow_rejects_preset() {
    compare_failed_outcome(1, "layer_height", "1e999", -5, None);
}

#[tokio::test]
async fn numeric_prefix_float_or_percent_overflow_rejects_preset() {
    compare_failed_outcome(1, "max_travel_detour_distance", "1e999%", -5, None);
}

#[tokio::test]
async fn numeric_prefix_nullable_percent_overflow_reaches_range_validation() {
    // Config.hpp:941–953 keeps the bound. Unlike the checked cases, this
    // preset is admitted and the saturated percentage reaches the range loop.
    compare_failed_outcome(
        2,
        "filament_ironing_flow",
        "1e999%",
        -18,
        Some("1.79769e+308%"),
    );
}

fn compare_failed_outcome(
    source_index: usize,
    key: &str,
    value: &str,
    return_code: i32,
    native_stderr_token: Option<&str>,
) {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (directory, machine_process, filaments) = fixture(key, source_index, key, value);
    let native_dir = directory.join("native-output");
    let ares_dir = directory.join("ares-output");
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();
    let model = directory.join("cube10.stl");
    let parameters = [
        "--load-settings",
        &machine_process,
        "--load-filaments",
        &filaments,
    ];
    let native = stages::run_live(
        runner.bin(),
        [
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            native_dir.to_str().unwrap(),
        ]
        .into_iter()
        .chain(parameters)
        .chain([model.to_str().unwrap()])
        .map(str::to_owned),
        stages::Stage::Slice,
        &directory,
    )
    .expect_err("Native must report a config error");
    assert_eq!(native.kind, stages::FailureKind::Process, "{native}");
    let native = native.captured.unwrap();
    if let Some(token) = native_stderr_token {
        assert!(
            String::from_utf8_lossy(&native.stderr).contains(token),
            "{directory:?}"
        );
    }
    let ares = crate::runner::application::cli_command()
        .current_dir(&directory)
        .arg("slice")
        .args(parameters)
        .arg("-o")
        .arg(ares_dir.join("plate_1.gcode"))
        .arg(model)
        .output()
        .unwrap();
    fs::write(directory.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(directory.join("ares.stderr"), &ares.stderr).unwrap();
    let native_files = output_names(&native_dir);
    let ares_files = output_names(&ares_dir);
    let native_report = fs::read(native_dir.join("result.json")).unwrap();
    let ares_report = if ares_dir.join("result.json").exists() {
        Some(fs::read(ares_dir.join("result.json")).unwrap())
    } else {
        None
    };
    let code = serde_json::from_slice::<Value>(&native_report).unwrap()["return_code"].clone();
    assert_eq!(code, return_code, "{directory:?}");
    assert_eq!(
        native_files,
        [PathBuf::from("result.json")],
        "{directory:?}"
    );
    let report_matches = ares_report.is_some_and(|report| {
        use crate::native_wall_clock::result_comparison_bytes;
        result_comparison_bytes(&report) == result_comparison_bytes(&native_report)
    });
    let matches = [
        ("exit code", ares.status.code() == native.code),
        ("stdout", ares.stdout == native.stdout),
        ("stderr", ares.stderr == native.stderr),
        ("result.json", report_matches),
        ("output files", ares_files == native_files),
    ];
    let mismatches = matches
        .into_iter()
        .filter_map(|(field, equal)| (!equal).then_some(field))
        .collect::<Vec<_>>();
    assert!(
        mismatches.is_empty(),
        "{key}: differing {mismatches:?}; Native exit {:?}, Ares exit {:?}; artifacts {directory:?}",
        native.code,
        ares.status.code()
    );
}

fn output_names(directory: &Path) -> Vec<PathBuf> {
    let mut names = fs::read_dir(directory)
        .unwrap()
        .map(|entry| PathBuf::from(entry.unwrap().file_name()))
        .collect::<Vec<_>>();
    names.sort_unstable();
    names
}

fn fixture(label: &str, source_index: usize, key: &str, value: &str) -> (PathBuf, String, String) {
    let directory = tempfile::Builder::new()
        .prefix(&format!("numeric-prefix-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = super::preset_files(&directory, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut source: Value =
        serde_json::from_slice(&fs::read(&presets[source_index]).unwrap()).unwrap();
    let encoded = match key {
        "filament_dev_ams_drying_time" => json!([value]),
        _ => json!(value),
    };
    source[key] = encoded;
    fs::write(
        &presets[source_index],
        serde_json::to_vec_pretty(&source).unwrap(),
    )
    .unwrap();
    fs::write(
        directory.join("cube10.stl"),
        fs::read(
            crate::runner::repo_root()
                .join("tests/parity/counterbore-partiallybridge/solid-plate.stl"),
        )
        .unwrap(),
    )
    .unwrap();

    let machine_process = format!("{};{}", presets[0], presets[1]);
    let filaments = presets[2..].join(";");
    (directory, machine_process, filaments)
}

fn run_case(
    runner: &crate::runner::OrcaRunner,
    label: &str,
    source_index: usize,
    key: &str,
    value: &str,
) {
    let (directory, machine_process, filaments) = fixture(label, source_index, key, value);
    let native_output = directory.join("native-output");
    fs::create_dir(&native_output).unwrap();
    stages::run(
        runner.bin(),
        [
            "--slice".to_owned(),
            "0".to_owned(),
            "--load-settings".to_owned(),
            machine_process.clone(),
            "--load-filaments".to_owned(),
            filaments.clone(),
            "--arrange".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            native_output.to_str().unwrap().to_owned(),
            directory.join("cube10.stl").to_str().unwrap().to_owned(),
        ],
        stages::Stage::Slice,
        &directory,
    )
    .unwrap();

    let ares_output = directory.join("ares-output.gcode");
    let ares = crate::runner::application::cli_command()
        .current_dir(&directory)
        .args([
            "slice",
            "--load-settings",
            &machine_process,
            "--load-filaments",
            &filaments,
            "-o",
        ])
        .arg(&ares_output)
        .arg(directory.join("cube10.stl"))
        .output()
        .unwrap();
    fs::write(directory.join("ares.stdout"), &ares.stdout).unwrap();
    fs::write(directory.join("ares.stderr"), &ares.stderr).unwrap();
    assert!(
        ares.status.success(),
        "{label}: Ares failed: {}; artifacts {}",
        String::from_utf8_lossy(&ares.stderr),
        directory.display()
    );

    let native = fs::read_to_string(native_output.join("plate_1.gcode")).unwrap();
    let ares = fs::read_to_string(ares_output).unwrap();
    let native_line = serialized_line(&native, key);
    let ares_line = serialized_line(&ares, key);
    assert_eq!(
        ares_line,
        native_line,
        "{label}: serialized {key} differs; native={native_line:?}, ares={ares_line:?}; artifacts {}",
        directory.display()
    );
}

fn serialized_line(gcode: &str, key: &str) -> Option<String> {
    let prefix = format!("; {key} = ");
    let lines = gcode
        .lines()
        .filter(|line| line.starts_with(&prefix))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 1, "expected one serialized line for {key}");
    lines.into_iter().next()
}
