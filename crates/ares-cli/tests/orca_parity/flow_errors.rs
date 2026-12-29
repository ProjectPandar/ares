//! `Flow.cpp:147-164`: processing errors are not hidden Print validation.
use std::fs;

use ares_core::{ConfigOverrides, FlowSpacingError, GenerationMetadata, SliceError, SlicerContext};
use serde_json::json;
use sha2::{Digest, Sha256};

const INPUT: &[u8] = include_bytes!(
    "../../../../.generated-fixtures/tests/parity/validation/minimum-width-ender3s1plus-0.2.3mf"
);
const HASH: &str = "4de8e901f28ab9512a95f553ef2c8e6e082bcf09776a2775f2a171f42906b506";

#[test]
fn s1plus_pure_processing_generates_gcode() {
    let directory = tempfile::Builder::new()
        .prefix("flow-s1plus-red-")
        .tempdir()
        .unwrap()
        .keep();
    fs::write(directory.join("input.3mf"), INPUT).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let processed = runtime
        .block_on(crate::runner::application::slice_project_plate_processed(
            INPUT,
            GenerationMetadata::default(),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
        .unwrap_or_else(|error| panic!("pure processing generates gcode: {error:?}"));
    assert!(!processed.gcode.is_empty());
    fs::write(directory.join("ares.gcode"), &processed.gcode).unwrap();
    fs::write(
        directory.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "input_sha256": HASH, "status": "GENERATED", "bytes": processed.gcode.len()
        }))
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn narrow_width_returns_negative_spacing() {
    verify_error(
        "flow-negative-spacing-",
        br#"{"inner_wall_line_width":"0.01"}"#,
        "Flow::spacing() produced negative spacing. Did you set some extrusion width too small?",
        |error| {
            matches!(
                error,
                SliceError::FlowSpacing(FlowSpacingError::NegativeSpacing)
            )
        },
    );
}

#[test]
fn zero_bridge_ratio_keeps_preflight_first_error() {
    verify_error(
        "flow-negative-volume-",
        br#"{"bridge_flow":"0","thick_bridges":"0"}"#,
        "invalid Orca option bridge_flow",
        |error| matches!(error, SliceError::InvalidInput(message) if message == "invalid Orca option bridge_flow"),
    );
}

#[test]
fn positive_spacing_and_flow_generate_complete_gcode() {
    let overrides = ConfigOverrides::from_json(
        br#"{
        "line_width":"0.4", "inner_wall_line_width":"0.4", "outer_wall_line_width":"0.4",
        "sparse_infill_line_width":"0.4", "internal_solid_infill_line_width":"0.4",
        "top_surface_line_width":"0.4", "skin_infill_line_width":"0.4",
        "skeleton_infill_line_width":"0.4", "bridge_flow":"1", "thick_bridges":"0"
    }"#,
    )
    .unwrap();
    let directory = tempfile::Builder::new()
        .prefix("flow-positive-")
        .tempdir()
        .unwrap()
        .keep();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let processed = runtime
        .block_on(crate::runner::application::slice_project_plate_processed(
            INPUT,
            GenerationMetadata::default(),
            None,
            &overrides,
            SlicerContext::new(0),
        ))
        .unwrap();
    fs::write(directory.join("ares.gcode"), &processed.gcode).unwrap();
    assert!(!processed.gcode.is_empty());
    // Beta `GCode.cpp:4882-4935` tail order for non-BBL machines: the config
    // block is written after the executable block and ends with
    // `; CONFIG_BLOCK_END\n\n` (:4902); the filament stats follow via
    // `update_print_stats_and_format_filament_stats` (:4906-4918), then the
    // `; total filament used [g] = ` / `; total filament cost = ` /
    // `; total layers count = ` lines and the estimated-printing-time
    // placeholder (:4919-4931) that the processor expands into the two
    // `; estimated ... printing time (normal mode) = ` lines. The file ends
    // with the two `file.write("\n")` calls at :4933-4934.
    let marker = b"; CONFIG_BLOCK_END\n\n";
    let tail = &processed.gcode[processed
        .gcode
        .windows(marker.len())
        .rposition(|window| window == marker)
        .expect("config block end marker")
        + marker.len()..];
    let lines: Vec<&[u8]> = tail.split_inclusive(|byte| *byte == b'\n').collect();
    let prefixes = [
        "; filament used [mm] = ",
        "; filament used [cm3] = ",
        "; filament used [g] = ",
        "; filament cost = ",
        "; total filament used [g] = ",
        "; total filament cost = ",
        "; total layers count = ",
        "; estimated printing time (normal mode) = ",
        "; estimated first layer printing time (normal mode) = ",
    ];
    assert_eq!(lines.len(), prefixes.len() + 2);
    for (line, prefix) in lines.iter().zip(prefixes) {
        assert!(line.starts_with(prefix.as_bytes()));
    }
    assert_eq!(lines[prefixes.len()], b"\n");
    assert_eq!(lines[prefixes.len() + 1], b"\n");
    fs::write(
        directory.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "input_sha256": HASH, "status": "GENERATED", "bytes": processed.gcode.len()
        }))
        .unwrap(),
    )
    .unwrap();
}

#[test]
fn validated_s1plus_keeps_minimum_width_first_error() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let result = runtime.block_on(crate::runner::application::slice_project_plate_validated(
        INPUT,
        GenerationMetadata::default(),
        None,
        &ConfigOverrides::default(),
        SlicerContext::new(0),
    ));
    assert!(
        matches!(result, Err(SliceError::Validate { ref message, .. }) if message == "Line width too small")
    );
}

#[cfg(target_os = "linux")]
#[test]
fn lockedzag_percent_zero_width_matches_native_flow_exception() {
    use std::{ffi::OsString, path::Path};

    use crate::{
        artifacts,
        case_support::{cli_inventory, cli_run},
        native_wall_clock::result_comparison_bytes,
        runner::OrcaRunner,
    };

    const LOCKED: &[u8] =
        include_bytes!("../../../../tests/parity/sparse-pattern-solid-anchor/mk4-lockedzag.3mf");
    const LOCKED_HASH: &str = "771fdc9fd6de5a094f1b2476b8e27e61e968efaeaa03de8a2ae471e4b7f7f39e";
    let hash = Sha256::digest(LOCKED)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(hash, LOCKED_HASH);
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("flow-lockedzag-zero-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, LOCKED).unwrap();
    let mut argv: Vec<OsString> = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--skin-infill-line-width",
        "0%",
        "--skeleton-infill-line-width",
        "0%",
        "--sparse-infill-density",
        "40%",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    argv.push(input.into_os_string());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = cli_run(runner.bin(), &root, "native", &argv);
    let ares = cli_run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    assert_eq!(
        native.stdout, b"run found error, return -100, exit...\n",
        "{root:?}"
    );
    assert_eq!(
        native.stderr,
        b"Flow::spacing() produced negative spacing. Did you set some extrusion width too small?\n",
        "{root:?}"
    );
    let expected_inventory = ["00000.log", "out/", "out/result.json"];
    assert_eq!(cli_inventory(&native_cwd), expected_inventory, "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: serde_json::Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["return_code"], -100, "{root:?}");
    assert_eq!(report["plate_index"], 1, "{root:?}");
    assert_eq!(report["layer_height"], 0.20000000298023224, "{root:?}");
    assert_eq!(report["wall_loops"], 3, "{root:?}");
    assert_eq!(report["sparse_infill_density"], 40.0, "{root:?}");
    assert_eq!(
        report["error_string"],
        "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.",
        "{root:?}"
    );
    assert_eq!(
        fs::read_to_string(native_cwd.join("00000.log")).unwrap(),
        "found slicing or export error for partplate 1\n",
        "{root:?}"
    );

    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(cli_inventory(&ares_cwd), expected_inventory, "{root:?}");
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
        "complete report differs: {root:?}"
    );
    assert_eq!(
        fs::read_to_string(ares_cwd.join("00000.log")).unwrap(),
        "found slicing or export error for partplate 1\n",
        "{root:?}"
    );
}

fn verify_error(
    prefix: &str,
    overrides_json: &[u8],
    expected: &str,
    expected_error: impl Fn(&SliceError) -> bool,
) {
    let overrides = ConfigOverrides::from_json(overrides_json).unwrap();
    let hash = Sha256::digest(INPUT)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(hash, HASH);
    let directory = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir()
        .unwrap()
        .keep();
    fs::write(directory.join("input.3mf"), INPUT).unwrap();
    fs::write(
        directory.join("invocation.json"),
        serde_json::to_vec_pretty(&json!({
            "input_sha256": hash,
            "api": "slice_project_plate_processed",
            "overrides": serde_json::from_slice::<serde_json::Value>(overrides_json).unwrap(),
            "expected_error": expected,
        }))
        .unwrap(),
    )
    .unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let result = runtime.block_on(crate::runner::application::slice_project_plate_processed(
        INPUT,
        GenerationMetadata::default(),
        None,
        &overrides,
        SlicerContext::new(0),
    ));
    let outcome = match &result {
        Ok(processed) => {
            fs::write(directory.join("ares.gcode"), &processed.gcode).unwrap();
            json!({"status": "GENERATED", "bytes": processed.gcode.len()})
        }
        Err(error) => json!({"status": "ERROR", "error": error.to_string()}),
    };
    fs::write(
        directory.join("result.json"),
        serde_json::to_vec_pretty(&outcome).unwrap(),
    )
    .unwrap();
    let error = match &result {
        Ok(_) => panic!(
            "pure processing must fail; evidence: {}",
            directory.display()
        ),
        Err(error) => error,
    };
    assert_eq!(error.to_string(), expected, "{}", directory.display());
    assert!(
        expected_error(error),
        "pure processing must return the source Flow exception; evidence: {}",
        directory.display()
    );
    assert!(!directory.join("ares.gcode").exists());
}
