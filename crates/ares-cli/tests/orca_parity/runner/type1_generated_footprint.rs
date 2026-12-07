use std::fs;

use serde_json::{Value, json};

use crate::runner::{OrcaRunner, application, native_api_cli::sha, native_stream_case, stages};

const UPSTREAM: &[&str] = &["Print.cpp:5488–5489,5628–5644,7234–7243"];
const SQUARE_CORNERS: &[u8] =
    include_bytes!("../../../../../tests/parity/type1-generated-footprint/fillet-off.3mf");
const EXPLICIT_WEST_LOW: &[u8] =
    include_bytes!("../../../../../tests/parity/type1-generated-footprint/explicit-west-low.3mf");
const EXPLICIT_WEST_HIGH: &[u8] =
    include_bytes!("../../../../../tests/parity/type1-generated-footprint/explicit-west-high.3mf");
const AUTO_NEAR_SOUTH: &[u8] =
    include_bytes!("../../../../../tests/parity/type1-generated-footprint/auto-near-south.3mf");
const AUTO_NEAR_WEST_HIGH: &[u8] =
    include_bytes!("../../../../../tests/parity/type1-generated-footprint/auto-near-west-high.3mf");
const OUTSIDE_PRINTABLE_AREA: &[u8] =
    b"Prime tower is partially outside the printable area, and it cannot be printed.\n\n";
const INTERSECTS_EXCLUSION: &[u8] =
    b"Prime tower is too close to an exclusion area, and collisions will be caused.\n\n";
const RESULT_MESSAGE: &str = "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading.";

#[test]
fn square_corners_outside_printable_area_rejects_like_native() {
    rejects_like_native(
        "fillet-off",
        SQUARE_CORNERS,
        "e965d128aa2bad62671e792664988e3c4d3bc5516a26f9314002e5ddb6d67b12",
        OUTSIDE_PRINTABLE_AREA,
    );
}

#[test]
fn explicit_brim_front_rib_intersects_exclusion() {
    rejects_like_native(
        "explicit-west-low",
        EXPLICIT_WEST_LOW,
        "0c8983744743308347b8ba99571f27a1dd8a0942cd7200bfb166e86effd5804c",
        INTERSECTS_EXCLUSION,
    );
}

#[test]
fn explicit_brim_rear_rib_intersects_exclusion() {
    rejects_like_native(
        "explicit-west-high",
        EXPLICIT_WEST_HIGH,
        "9bdb863b1cb3561e3f69e56539f3e8c905b83fce03aaa53af2ef9f6811069524",
        INTERSECTS_EXCLUSION,
    );
}

#[test]
fn auto_brim_front_edge_intersects_exclusion() {
    rejects_like_native(
        "auto-near-south",
        AUTO_NEAR_SOUTH,
        "a40c1772d33adea70d34bfddb4b87ef84f5ac8bee3a8730defee22b704f3b367",
        INTERSECTS_EXCLUSION,
    );
}

#[test]
fn auto_brim_rear_rib_intersects_exclusion() {
    rejects_like_native(
        "auto-near-west-high",
        AUTO_NEAR_WEST_HIGH,
        "3b4d08d3725fd95ea50252f2c93f19156420e302a194799362396f363d27dba9",
        INTERSECTS_EXCLUSION,
    );
}

fn rejects_like_native(label: &str, project: &[u8], expected_sha: &str, diagnostic: &[u8]) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let input_sha = sha(project);
    assert_eq!(input_sha, expected_sha);
    let root = tempfile::Builder::new()
        .prefix(&format!("type1-generated-footprint-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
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
    assert_eq!(captured.stderr, diagnostic);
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

#[test]
fn moved_exclusion_misses_brim() {
    control(
        "explicit-west-control",
        include_bytes!(
            "../../../../../tests/parity/type1-generated-footprint/explicit-west-control.3mf"
        ),
        "924fa423c2efb29467569613d8ac7adc8a588462192c6bc4bdb14736431fcec9",
    );
}

#[test]
fn disabling_brim_clears_exclusion() {
    control(
        "explicit-west-no-brim",
        include_bytes!(
            "../../../../../tests/parity/type1-generated-footprint/explicit-west-no-brim.3mf"
        ),
        "2678a5c1a0a3cc132316f4745696cdeaf9273ce5f14f4267e8d0130d39f4abe9",
    );
}

#[test]
fn filleted_rib_clears_exclusion() {
    control(
        "explicit-west-rounded",
        include_bytes!(
            "../../../../../tests/parity/type1-generated-footprint/explicit-west-rounded.3mf"
        ),
        "3681bdce2f032a581b57d0fd69cb9004e9e8ac949d238a99d037ece7da0a696a",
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
