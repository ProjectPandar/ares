use std::{fs, path::Path};

use super::route_harness::{assert_equal_outputs, parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

fn pair_dirs(name: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-saved-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

fn write_pair(n: &Path, a: &Path, rel: &str, bytes: &[u8]) {
    for root in [n, a] {
        let path = root.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }
}

#[test]
fn assemble_saved_two_plates_slice_2_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fs::read(parity_fixture("custom-gcode-overview/two-plates.3mf")).unwrap();
    let cases: &[(&str, &[&str], i32)] = &[
        ("default", &["--assemble", "--slice", "2", "in/p.3mf"], 206),
        (
            "arrange-0",
            &["--assemble", "--arrange", "0", "--slice", "2", "in/p.3mf"],
            206,
        ),
        (
            "arrange-1",
            &["--assemble", "--arrange", "1", "--slice", "2", "in/p.3mf"],
            0,
        ),
    ];
    for &(name, args, expected_code) in cases {
        let label = format!("d11-two-plates-s2-{name}");
        let (_tmp, n, a) = pair_dirs(&label);
        write_pair(&n, &a, "in/p.3mf", &fixture);
        let native = run_native(&runner, &n, args);
        let ares = run_ares(&a, None, args);
        assert_eq!(native.code, Some(expected_code), "{label}: native code");
        assert_equal_outputs(&label, &native, &ares, false);
        assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log lines");
    }
}

#[test]
fn assemble_saved_two_object_arrange_1_clamps_wipe_tower() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let fixture = fs::read(parity_fixture("bbl-layer-object-labels/two-object.3mf")).unwrap();
    let label = "d12-two-object-arr1-s1";
    let (_tmp, n, a) = pair_dirs(label);
    write_pair(&n, &a, "in/p.3mf", &fixture);
    let args = ["--assemble", "--arrange", "1", "--slice", "1", "in/p.3mf"];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(0), "{label}: native code");
    assert_equal_outputs(label, &native, &ares, false);
    assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log lines");
}
