use std::fs;

use serde_json::{Value, json};

use crate::runner::{OrcaRunner, application, native_api_cli::sha, native_stream_case, stages};

const UPSTREAM: &[&str] = &["Print.cpp:5488–5489,5628–5640,7234–7243"];
const SQUARE_CORNERS: &[u8] =
    include_bytes!("../../../../../tests/parity/type1-generated-footprint/fillet-off.3mf");
const DIAGNOSTIC: &[u8] =
    b"Prime tower is partially outside the printable area, and it cannot be printed.\n\n";
const RESULT_MESSAGE: &str = "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.";

#[test]
fn square_corners_outside_printable_area_rejects_like_native() {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let input_sha = sha(SQUARE_CORNERS);
    assert_eq!(
        input_sha,
        "e965d128aa2bad62671e792664988e3c4d3bc5516a26f9314002e5ddb6d67b12"
    );
    let root = tempfile::Builder::new()
        .prefix("type1-generated-footprint-fillet-off-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, SQUARE_CORNERS).unwrap();
    let native = root.join("native");
    fs::create_dir(&native).unwrap();
    let error = stages::run_live(
        runner.bin(),
        [
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            native.to_str().unwrap().into(),
            input.to_str().unwrap().into(),
        ],
        stages::Stage::Slice,
        &root,
    )
    .unwrap_err();
    assert_eq!(error.kind, stages::FailureKind::Process);
    let captured = error.captured.unwrap();
    fs::write(root.join("native.stderr"), &captured.stderr).unwrap();
    let expected_exit = if cfg!(unix) { 156 } else { -100 };
    assert_eq!(captured.code, Some(expected_exit));
    assert_eq!(captured.stderr, DIAGNOSTIC);
    let native_result: Value =
        serde_json::from_slice(&fs::read(native.join("result.json")).unwrap()).unwrap();
    assert_eq!(native_result["return_code"], -100);
    assert_eq!(native_result["error_string"], RESULT_MESSAGE);
    assert!(!native.join("plate_1.gcode").exists());

    let ares = root.join("ares");
    fs::create_dir(&ares).unwrap();
    let output = ares.join("plate_1.gcode");
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(&input)
        .output()
        .unwrap();
    fs::write(ares.join("stdout"), &cli.stdout).unwrap();
    fs::write(ares.join("stderr"), &cli.stderr).unwrap();
    let comparison = json!({
        "input_sha256": input_sha,
        "upstream": UPSTREAM,
        "native_exit": captured.code,
        "ares_exit": cli.status.code(),
        "stderr_equal": captured.stderr == cli.stderr,
        "ares_gcode_exists": output.exists(),
    });
    fs::write(
        root.join("comparison.json"),
        serde_json::to_vec_pretty(&comparison).unwrap(),
    )
    .unwrap();
    assert_eq!(cli.status.code(), captured.code, "{root:?} {comparison}");
    assert_eq!(cli.stderr, captured.stderr, "{root:?}");
    assert!(!output.exists(), "{root:?}");
    #[cfg(target_os = "linux")]
    {
        let result: Value =
            serde_json::from_slice(&fs::read(ares.join("result.json")).unwrap()).unwrap();
        assert_eq!(result["return_code"], native_result["return_code"]);
        assert_eq!(result["error_string"], native_result["error_string"]);
    }
}

#[test]
fn rounded_corners_match_native() {
    control(
        "rounded",
        include_bytes!("../../../../../tests/parity/bbl-type1-tower/support-short.3mf"),
        "41e99a69ada93e5f0e4ce7aaf494536c4f1ce593c0c3ceb8c650627529f8475e",
    );
}

#[test]
fn inset_square_corners_match_native() {
    control(
        "inset-y",
        include_bytes!("../../../../../tests/parity/type1-generated-footprint/inset-y.3mf"),
        "bf42de227fd75e7dacd94b0cbbdd5d5bb45c80454f2b97ca2393d7486541bbe4",
    );
}

#[test]
fn square_corners_without_brim_match_native() {
    control(
        "brim-off",
        include_bytes!("../../../../../tests/parity/type1-generated-footprint/brim-off.3mf"),
        "0564acc6e4054318e498e7c58b99d3aae1bf6c40a6959322f19008cc72d2f4b8",
    );
}

fn control(label: &str, project: &[u8], expected_sha: &str) {
    native_stream_case::check(
        ("type1-generated-footprint", UPSTREAM),
        label,
        project,
        expected_sha,
        (true, |_, _| {}),
    );
}
