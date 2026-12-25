//! Selected 3MF importer projection -> Model.cpp:500-501 read exception.
use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::runner::{OrcaRunner, stages};

const MESSAGE: &str = "The supplied file couldn't be read because it's empty.";
const INPUT: &[u8] =
    include_bytes!("../../../../tests/parity/validation/print-bed-two-plates-min.3mf");
const ORIGINAL: &[u8] =
    include_bytes!("../../../../tests/parity/validation/print-bed-two-plates.3mf");

#[cfg(target_os = "linux")]
pub(crate) mod cli {
    use super::{INPUT, MESSAGE, ORIGINAL, OrcaRunner, fs, stages};
    use std::path::Path;

    #[test]
    fn empty_first_plate_of_a_native_save_reports_a_model_read_error() {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let root = runner.work_dir();
        fs::write(
            root.join("plain.3mf"),
            include_bytes!("../../../../tests/parity/export-stl-plain-raw/plain.3mf"),
        )
        .unwrap();
        stages::run_exact_with_env(
            runner.bin(),
            ["--arrange", "0", "--export-3mf", "saved.3mf", "plain.3mf"].map(str::to_owned),
            &[],
            stages::Stage::Export,
            root,
        )
        .unwrap();
        compare_rejection(&runner, &fs::read(root.join("saved.3mf")).unwrap(), "1", -6);
    }

    #[test]
    fn empty_first_plate_of_a_two_plate_project_fails_before_slicing() {
        if let Some(runner) = OrcaRunner::from_env().unwrap() {
            compare_rejection(&runner, INPUT, "1", -6);
        }
    }

    #[test]
    fn empty_import_fails_before_reporting_compatible_machines() {
        if let Some(runner) = OrcaRunner::from_env().unwrap() {
            compare_rejection(&runner, ORIGINAL, "1", -6);
        }
    }

    pub(crate) fn compare_rejection(runner: &OrcaRunner, input: &[u8], plate: &str, code: i32) {
        let root = runner.work_dir();
        let path = root.join("input.3mf");
        fs::write(&path, input).unwrap();
        let run = |bin: &Path, side: &str| {
            let out = root.join(side);
            fs::create_dir(&out).unwrap();
            let error = stages::run_exact_with_env(
                bin,
                ["--slice", plate, "--outputdir", side, "input.3mf"].map(str::to_owned),
                &[],
                stages::Stage::Slice,
                root,
            )
            .unwrap_err();
            let captured = error.captured.unwrap();
            let files: Vec<_> = fs::read_dir(&out)
                .unwrap()
                .map(|entry| entry.unwrap().file_name())
                .collect();
            assert_eq!(files, ["result.json"], "{out:?}");
            let mut report: serde_json::Value =
                serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
            // OrcaSlicer.cpp:6294,8127 assigns these times after import.
            let fields = report.as_object_mut().unwrap();
            fields.remove("prepare_time");
            fields.remove("export_time");
            (captured, report)
        };
        let (native, expected) = run(runner.bin(), "native");
        let (ares, actual) = run(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
        assert_eq!(native.code, Some(code.rem_euclid(256)));
        assert_eq!(expected["return_code"], code);
        if code == -6 {
            let absolute = std::path::absolute(&path).unwrap();
            assert_eq!(
                native.stderr,
                format!("{}: {MESSAGE}\n", absolute.display()).as_bytes()
            );
            assert_eq!(expected["plate_index"], 0);
            assert_eq!(
                expected["error_string"],
                "The input model file to the slicer can not be parsed."
            );
        } else {
            assert!(native.stderr.is_empty());
            assert_eq!(expected["plate_index"], 1);
        }
        assert_eq!(ares.code, native.code, "{root:?}");
        assert_eq!(ares.stdout, native.stdout, "{root:?}");
        assert_eq!(ares.stderr, native.stderr, "{root:?}");
        assert_eq!(actual, expected, "{root:?}");
    }
}

#[derive(Clone, Copy)]
enum Entry {
    Validate,
    Slice,
    Validated,
    Processed,
}

#[test]
fn empty_selected_plate_validation_matches_native_model_read_error() {
    verify("empty-selected-plate/validate", INPUT, Entry::Validate);
}

#[test]
fn empty_selected_plate_slice_matches_native_model_read_error() {
    verify("empty-selected-plate/slice", INPUT, Entry::Slice);
}

#[test]
fn empty_selected_plate_validated_original_matches_native_model_read_error() {
    verify(
        "empty-selected-plate/validated-original",
        ORIGINAL,
        Entry::Validated,
    );
}

#[test]
fn empty_selected_plate_processed_matches_native_model_read_error() {
    verify("empty-selected-plate/processed", INPUT, Entry::Processed);
}

fn verify(label: &str, input: &[u8], entry: Entry) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = crate::artifacts::root_from_env().unwrap();
    let directory = tempfile::Builder::new()
        .prefix("empty-selected-plate-")
        .tempdir_in(root)
        .unwrap()
        .keep();
    let path = directory.join("input.3mf");
    let output = directory.join("native");
    fs::write(&path, input).unwrap();
    fs::create_dir(&output).unwrap();
    let error = stages::run(
        runner.bin(),
        [
            "--slice",
            "1",
            "--outputdir",
            output.to_str().unwrap(),
            path.to_str().unwrap(),
        ]
        .into_iter()
        .map(str::to_owned),
        stages::Stage::Slice,
        &directory,
    )
    .unwrap_err();
    let captured = error.captured.as_ref().unwrap();
    assert_eq!(captured.code, Some(if cfg!(unix) { 250 } else { -6 }));
    assert_eq!(
        captured.stderr,
        format!("{}: {MESSAGE}\n", path.display()).as_bytes()
    );
    let native: serde_json::Value =
        serde_json::from_slice(&fs::read(output.join("result.json")).unwrap()).unwrap();
    assert_eq!(native["return_code"], -6);
    assert_eq!(
        native["error_string"],
        "The input model file to the slicer can not be parsed."
    );
    assert!(fs::read_dir(&output).unwrap().all(|file| {
        file.unwrap()
            .path()
            .extension()
            .is_none_or(|extension| extension != "gcode")
    }));
    let overrides = ConfigOverrides::default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let actual = match entry {
        Entry::Validate => ares_core::validate_project_plate(input, Some(1), &overrides),
        Entry::Slice => runtime
            .block_on(crate::runner::application::slice_project_plate(
                input,
                GenerationMetadata::default(),
                Some(1),
                &overrides,
                SlicerContext::new(0),
            ))
            .map(|_| ()),
        Entry::Validated => runtime
            .block_on(crate::runner::application::slice_project_plate_validated(
                input,
                GenerationMetadata::default(),
                Some(1),
                &overrides,
                SlicerContext::new(0),
            ))
            .map(|_| ()),
        Entry::Processed => runtime
            .block_on(
                crate::runner::application::slice_project_plate_processed_validated(
                    input,
                    GenerationMetadata::default(),
                    Some(1),
                    &overrides,
                    SlicerContext::new(0),
                ),
            )
            .map(|_| ()),
    };
    let hash = Sha256::digest(input)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let matched = matches!(&actual, Err(SliceError::EmptySelectedPlate))
        && actual.as_ref().unwrap_err().to_string() == MESSAGE;
    fs::write(directory.join("result.json"), serde_json::to_vec_pretty(&json!({
        "label": label, "input_sha256": hash,
        "source": "bbs_3mf.cpp:2059-2080,2351-2363; Model.cpp:500-501; OrcaSlicer.cpp:1874-1877",
        "status": if matched { "PASS" } else { "DIVERGENT_MODEL_READ_ERROR" },
        "native": native, "native_stderr": String::from_utf8_lossy(&captured.stderr),
        "native_command_evidence": error.evidence, "expected_model_message": MESSAGE,
        "ares_error": actual.as_ref().err().map(ToString::to_string),
        "ares_debug": format!("{actual:?}"), "ares_error_kind_required": "InvalidInput",
        "native_cli_category_not_reimplemented": "CLI_DATA_FILE_ERROR=-6; POSIX250",
    })).unwrap()).unwrap();
    assert!(
        matched,
        "{label}: observed {actual:?}; artifact {directory:?}"
    );
}
