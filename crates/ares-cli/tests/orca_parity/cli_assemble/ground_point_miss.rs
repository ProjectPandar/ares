use std::fs;

use super::route_harness::{assert_equal_outputs, parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

#[test]
fn ground_face_point_miss_exits_invalid_params_on_every_route() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let tmp = tempfile::Builder::new()
        .prefix("ground-point-miss-")
        .tempdir()
        .unwrap();
    let hole = parity_fixture("cli-info/cube10-open.stl");
    let cube = parity_fixture("cube10.stl");
    let hole = hole.display().to_string();
    let cube = cube.display().to_string();
    let cases: Vec<(&str, Vec<&str>)> = vec![
        (
            "assemble-3mf",
            vec![
                "--assemble",
                "--ground-face-point",
                "6,6,6",
                "--export-3mf",
                "out.3mf",
                &hole,
                &cube,
            ],
        ),
        (
            "plain-3mf",
            vec![
                "--ground-face-point",
                "6,6,6",
                "--export-3mf",
                "out.3mf",
                &hole,
            ],
        ),
        (
            "info",
            vec!["--ground-face-point", "6,6,6", "--info", &hole],
        ),
        (
            "export-stl",
            vec!["--ground-face-point", "6,6,6", "--export-stl", &hole],
        ),
        (
            "assemble-info",
            vec![
                "--assemble",
                "--ground-face-point",
                "6,6,6",
                "--info",
                &hole,
                &cube,
            ],
        ),
    ];
    for (label, args) in cases {
        let root = tmp.path().join(label);
        let (native_dir, ares_dir) = (root.join("native"), root.join("ares"));
        for dir in [&native_dir, &ares_dir] {
            fs::create_dir_all(dir).unwrap();
        }
        let native = run_native(&runner, &native_dir, &args);
        let ares = run_ares(&ares_dir, None, &args);
        assert_eq!(native.code, Some(254), "{label}: native");
        assert_equal_outputs(label, &native, &ares);
    }
}
