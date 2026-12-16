#![cfg(target_os = "linux")]
//! ParameterUtils.cpp:11-35 short `other_layers_print_sequence` items.

use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use serde_json::Value;

use crate::{
    case_support::{cli_inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const BASE: &[u8] = include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const MAX_SIZE_ERROR: &[u8] = b"cannot create std::vector larger than max_size()\n";

fn artifact_dir() -> PathBuf {
    tempfile::Builder::new()
        .prefix("other-layers-print-sequence-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn with_sequence(sequence: &[i32], count: i32) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(&mut file).unwrap();
            settings["other_layers_print_sequence"] = Value::Array(
                sequence
                    .iter()
                    .map(|id| Value::String(id.to_string()))
                    .collect(),
            );
            settings["other_layers_print_sequence_nums"] = Value::String(count.to_string());
            output
                .start_file(
                    file.name(),
                    zip::write::SimpleFileOptions::default().compression_method(file.compression()),
                )
                .unwrap();
            serde_json::to_writer(&mut output, &settings).unwrap();
        } else {
            output.raw_copy_file(file).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn invoke_pair(
    input: &[u8],
    options: &[&str],
    create_output: bool,
) -> Option<(PathBuf, Option<i32>, Option<i32>)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = artifact_dir();
    let mut argv = vec!["--slice", "1", "--outputdir", "out"];
    argv.extend_from_slice(options);
    argv.push("input.3mf");
    let mut codes = [None, None];
    for (index, (engine, bin)) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .into_iter()
    .enumerate()
    {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        if create_output {
            fs::create_dir(cwd.join("out")).unwrap();
        }
        fs::write(cwd.join("input.3mf"), input).unwrap();
        codes[index] = invoke_cli(bin, &cwd, &argv);
    }
    Some((root, codes[0], codes[1]))
}

fn compare_failure(
    name: &str,
    input: &[u8],
    options: &[&str],
    create_output: bool,
    expected_stderr: &[u8],
) {
    let Some((root, native_code, ares_code)) = invoke_pair(input, options, create_output) else {
        return;
    };
    let native = root.join("native");
    let ares = root.join("ares");
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    assert_eq!(native_code, Some(156), "{name}: Native exit; {root:?}");
    assert_eq!(ares_code, native_code, "{name}: Ares exit; {root:?}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{name}: {channel}; {root:?}"
        );
    }
    assert_eq!(
        fs::read(native.join("stdout.log")).unwrap(),
        b"run found error, return -100, exit...\n",
        "{name}: Native stdout; {root:?}"
    );
    assert_eq!(
        fs::read(native.join("stderr.log")).unwrap(),
        expected_stderr,
        "{name}: Native stderr; {root:?}"
    );
    let log = fs::read(native_cwd.join("00000.log")).unwrap();
    assert_eq!(
        log, b"found slicing or export error for partplate 1\n",
        "{name}: Native log; {root:?}"
    );
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        Some(log),
        "{name}: Ares log; {root:?}"
    );
    if create_output {
        let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
        let report: Value = serde_json::from_slice(&native_report).unwrap();
        assert_eq!(report["return_code"], -100, "{name}: {root:?}");
        assert_eq!(report["plate_index"], 1, "{name}: {root:?}");
        assert_eq!(
            report["error_string"],
            "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.",
            "{name}: {root:?}"
        );
        assert_eq!(
            report["layer_height"].as_f64(),
            Some(0.20000000298023224),
            "{name}: {root:?}"
        );
        assert_eq!(report["wall_loops"], 3, "{name}: {root:?}");
        assert_eq!(
            report["sparse_infill_density"].as_f64(),
            Some(15.0),
            "{name}: {root:?}"
        );
        let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
        assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "{name}: result.json; {root:?}"
        );
        assert!(
            !native_cwd.join("out/plate_1.gcode").exists(),
            "{name}: {root:?}"
        );
        assert!(
            !ares_cwd.join("out/plate_1.gcode").exists(),
            "{name}: {root:?}"
        );
    } else {
        assert!(!native_cwd.join("out").exists(), "{name}: {root:?}");
        assert!(!ares_cwd.join("out").exists(), "{name}: {root:?}");
    }
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "{name}: inventory; {root:?}"
    );
}

fn compare_success(name: &str, input: &[u8], options: &[&str]) {
    let Some((root, native_code, ares_code)) = invoke_pair(input, options, true) else {
        return;
    };
    let native = root.join("native");
    let ares = root.join("ares");
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    assert_eq!(native_code, Some(0), "{name}: Native exit; {root:?}");
    assert_eq!(ares_code, native_code, "{name}: Ares exit; {root:?}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{name}: {channel}; {root:?}"
        );
    }
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["return_code"], 0, "{name}: {root:?}");
    assert_eq!(report["error_string"], "Success.", "{name}: {root:?}");
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "{name}: result.json; {root:?}"
    );
    compare_ordered_bytes_generator_only(
        &fs::read(native_cwd.join("out/plate_1.gcode")).unwrap(),
        &fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap(),
    )
    .unwrap_or_else(|error| panic!("{name}: {error}; {root:?}"));
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        fs::read(native_cwd.join("00000.log")).ok(),
        "{name}: log; {root:?}"
    );
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "{name}: inventory; {root:?}"
    );
}

#[test]
fn one_entry_sequence_item_matches_native_failure() {
    compare_failure(
        "one-entry",
        BASE,
        &["--other-layers-print-sequence-nums", "1"],
        true,
        MAX_SIZE_ERROR,
    );
}

#[test]
fn one_entry_sequence_item_with_remainder_matches_native_failure() {
    compare_failure(
        "one-entry-remainder",
        BASE,
        &[
            "--other-layers-print-sequence",
            "2,5,1",
            "--other-layers-print-sequence-nums",
            "2",
        ],
        true,
        MAX_SIZE_ERROR,
    );
}

#[test]
fn negative_sequence_count_matches_native_failure() {
    compare_failure(
        "negative-count",
        BASE,
        &["--other-layers-print-sequence-nums", "-1"],
        false,
        b"vector::reserve\n",
    );
}

#[test]
fn zero_width_sequence_returns_structured_slicing_failure() {
    let root = artifact_dir();
    let cwd = root.join("ares/cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("input.3mf"), BASE).unwrap();
    let argv = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--other-layers-print-sequence-nums",
        "2",
        "input.3mf",
    ];
    assert_eq!(
        invoke_cli(Path::new(env!("CARGO_BIN_EXE_ares")), &cwd, &argv),
        Some(156),
        "{root:?}"
    );
    assert_eq!(
        fs::read(root.join("ares/stderr.log")).unwrap(),
        MAX_SIZE_ERROR,
        "{root:?}"
    );
    assert_eq!(
        fs::read(root.join("ares/stdout.log")).unwrap(),
        b"run found error, return -100, exit...\n",
        "{root:?}"
    );
    assert_eq!(
        fs::read(cwd.join("00000.log")).unwrap(),
        b"found slicing or export error for partplate 1\n",
        "{root:?}"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(cwd.join("out/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -100, "{root:?}");
    assert_eq!(report["plate_index"], 1, "{root:?}");
    assert_eq!(
        report["error_string"],
        "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.",
        "{root:?}"
    );
    assert!(!cwd.join("out/plate_1.gcode").exists(), "{root:?}");
}

#[test]
fn two_entry_sequence_items_match_native_success() {
    for (name, sequence, count) in [
        ("two-entry-single-row", "2,5", "1"),
        ("two-entry-two-rows", "2,5,1,2", "2"),
        ("two-entry-two-rows-remainder", "2,5,1,2,9", "2"),
    ] {
        compare_success(
            name,
            BASE,
            &[
                "--other-layers-print-sequence",
                sequence,
                "--other-layers-print-sequence-nums",
                count,
            ],
        );
    }
}

#[test]
fn three_and_four_entry_sequence_rows_match_native_success() {
    for (name, sequence, count) in [
        ("three-entry-row", "2,5,1", "1"),
        ("four-entry-row", "2,5,1,2", "1"),
        ("two-three-entry-rows", "2,5,1,6,8,1", "2"),
    ] {
        compare_success(
            name,
            BASE,
            &[
                "--other-layers-print-sequence",
                sequence,
                "--other-layers-print-sequence-nums",
                count,
            ],
        );
    }
}

#[test]
fn inactive_sequence_controls_match_native_success() {
    compare_success(
        "zero-count-default-sequence",
        BASE,
        &["--other-layers-print-sequence-nums", "0"],
    );
    compare_success(
        "zero-count-nonempty-sequence",
        BASE,
        &[
            "--other-layers-print-sequence-nums",
            "0",
            "--other-layers-print-sequence",
            "4,5,2,1",
        ],
    );
    let empty = with_sequence(&[], 1);
    compare_success("empty-sequence", &empty, &[]);
    compare_success(
        "empty-sequence-negative-count",
        &empty,
        &["--other-layers-print-sequence-nums", "-1"],
    );
}
