#![cfg(target_os = "linux")]

#[path = "cli_new_options_support.rs"]
mod support;

use support::{assert_diagnostic, run_pair};

const CUBE10: &[u8] = include_bytes!("../../../../tests/parity/cube10.stl");
const CUBE08: &[u8] = include_bytes!("../../../../tests/parity/cube08.stl");
const TWO_3MF: &[u8] =
    include_bytes!("../../../../tests/parity/spiral-vase-admission/two-object-by-object-apart.3mf");
const SEAM_REAR: &[u8] = include_bytes!("../../../../tests/parity/seam-paint/k1-rear.3mf");

#[test]
fn cli_strict_only_applies_transforms_and_logs_ground_errors() {
    let files = [("cube10.stl", CUBE10)];
    run_pair(
        "strict-plain",
        &["--strict", "--outputdir", "out", "../shared/cube10.stl"],
        &files,
        0,
    );
    run_pair(
        "strict-false",
        &[
            "--strict=false",
            "--outputdir",
            "out",
            "../shared/cube10.stl",
        ],
        &files,
        0,
    );
    run_pair(
        "strict-whitespace",
        &[
            "--strict",
            "--ground-face-normal",
            " 1, 0, 0",
            "--outputdir",
            "out",
            "../shared/cube10.stl",
        ],
        &files,
        0,
    );
    for (name, value) in [
        ("trailing-ws", "1,0,0 "),
        ("trailing-comma", "1,0,0,"),
        ("tiny-normal", "1e-9,0,0"),
        ("zero-normal", "0,0,0"),
    ] {
        let root = run_pair(
            &format!("strict-{name}"),
            &[
                "--strict",
                "--ground-face-normal",
                value,
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            &files,
            254,
        );
        if name == "tiny-normal" {
            assert_diagnostic(
                &root,
                "Invalid params: ground_face_normal expects three comma-separated numbers",
            );
        }
    }
    let point_miss = run_pair(
        "strict-point-miss",
        &[
            "--strict",
            "--ground-face-point",
            "200,200,200",
            "--outputdir",
            "out",
            "../shared/cube10.stl",
        ],
        &files,
        254,
    );
    assert_diagnostic(
        &point_miss,
        "Invalid params: ground_face_point: no face of any object contains the point",
    );
}

#[test]
fn cli_strict_and_inspect_admission_conflicts_match_native() {
    let files = [("cube10.stl", CUBE10), ("k1-rear.3mf", SEAM_REAR)];
    let cases: [(&str, &[&str], i32); 6] = [
        (
            "inspect-strict",
            &[
                "--inspect-mesh",
                "--strict",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            254,
        ),
        (
            "inspect-strict-false",
            &[
                "--inspect-mesh",
                "--strict=false",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            254,
        ),
        (
            "paint-strict",
            &[
                "--inspect-paint",
                "--strict",
                "--outputdir",
                "out",
                "../shared/k1-rear.3mf",
            ],
            254,
        ),
        (
            "strict-on-inspect",
            &[
                "--strict",
                "--inspect-mesh",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            254,
        ),
        (
            "strict-no-check-inspect",
            &[
                "--strict",
                "--no-check",
                "--inspect-mesh",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            254,
        ),
        (
            "strict-no-check-paint",
            &[
                "--strict=false",
                "--no-check",
                "--inspect-paint",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            254,
        ),
    ];
    for (name, args, expected) in cases {
        run_pair(name, args, &files, expected);
    }
}

#[test]
fn cli_inspect_bool_and_admitted_actions_match_native() {
    let files = [
        ("cube10.stl", CUBE10),
        ("cube08.stl", CUBE08),
        ("two.3mf", TWO_3MF),
    ];
    let cases: [(&str, &[&str], i32); 8] = [
        (
            "inspect-eq-false",
            &[
                "--inspect-mesh=false",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            0,
        ),
        (
            "inspect-eq-empty",
            &[
                "--inspect-mesh=",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            0,
        ),
        (
            "inspect-statistics",
            &[
                "--inspect-mesh",
                "--export-statistics",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            0,
        ),
        (
            "inspect-pipe",
            &[
                "--inspect-mesh",
                "--pipe",
                "fifo",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            0,
        ),
        (
            "inspect-transforms",
            &[
                "--inspect-mesh",
                "--scale",
                "2",
                "--rotate",
                "45",
                "--convert-unit",
                "--arrange",
                "1",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            0,
        ),
        (
            "inspect-multi-stl",
            &[
                "--inspect-mesh",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
                "../shared/cube08.stl",
            ],
            0,
        ),
        (
            "inspect-multi-mixed",
            &[
                "--inspect-mesh",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
                "../shared/two.3mf",
            ],
            252,
        ),
        (
            "inspect-reject-info",
            &[
                "--inspect-mesh",
                "--info",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            254,
        ),
    ];
    for (name, args, expected) in cases {
        run_pair(name, args, &files, expected);
    }
}

#[test]
fn cli_inspect_paint_multi_and_admitted_actions_match_native() {
    let files = [
        ("cube10.stl", CUBE10),
        ("cube08.stl", CUBE08),
        ("k1-rear.3mf", SEAM_REAR),
        ("two.3mf", TWO_3MF),
    ];
    let cases: [(&str, &[&str], i32); 5] = [
        (
            "paint-eq-false",
            &[
                "--inspect-paint=false",
                "--outputdir",
                "out",
                "../shared/k1-rear.3mf",
            ],
            0,
        ),
        (
            "paint-convert-unit",
            &[
                "--inspect-paint",
                "--convert-unit",
                "--arrange",
                "1",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
            0,
        ),
        (
            "paint-multi-stl",
            &[
                "--inspect-paint",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
                "../shared/cube08.stl",
            ],
            0,
        ),
        (
            "paint-mixed",
            &[
                "--inspect-paint",
                "--outputdir",
                "out",
                "../shared/k1-rear.3mf",
                "../shared/cube10.stl",
            ],
            0,
        ),
        (
            "paint-order",
            &[
                "--inspect-paint",
                "--outputdir",
                "out",
                "../shared/k1-rear.3mf",
                "../shared/two.3mf",
            ],
            252,
        ),
    ];
    for (name, args, expected) in cases {
        run_pair(name, args, &files, expected);
    }
}

#[test]
fn cli_inspect_ordered_ground_transforms_match_native() {
    let files = [("cube10.stl", CUBE10)];
    for (name, args) in [
        (
            "ground-on-inspect",
            vec![
                "--inspect-mesh",
                "--ground-largest-face",
                "--ground-face-normal",
                "1,0,0",
                "--scale",
                "2",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
        ),
        (
            "ground-false-inspect",
            vec![
                "--inspect-mesh",
                "--ground-largest-face=false",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
        ),
        (
            "ground-on-paint",
            vec![
                "--inspect-paint",
                "--ground-largest-face",
                "--outputdir",
                "out",
                "../shared/cube10.stl",
            ],
        ),
    ] {
        run_pair(name, &args, &files, 0);
    }
}

#[test]
fn cli_strict_missing_relative_input_matches_native() {
    support::run_missing_relative_pair(
        "strict-missing-relative",
        &["--strict", "--outputdir", "out", "missing.stl"],
        253,
    );
}
