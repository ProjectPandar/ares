//! Native reads positional models in order (`OrcaSlicer.cpp:1724-1809`):
//! an earlier input's read or post_process error beats a later project's
//! invalid-order refusal.
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
};

use super::export_route_edges::{Observed, compare_file, damaged_with_script, signal};
use super::{CONTROL, project};
use crate::runner::{OrcaRunner, repo_root};

const SCRIPT: &str = "echo post-process-store-only";

fn pair(
    case: &str,
    argv: &[&str],
    files: &[(&str, Vec<u8>)],
    precreate_out: bool,
) -> (Observed, Observed, PathBuf) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        panic!("Native parity environment is required for {case}");
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-postprocess-order-{case}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut observed = Vec::new();
    for (engine, bin) in [
        ("native", runner.bin().clone()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares")).to_owned()),
    ] {
        let artifacts = root.join(engine);
        let cwd = artifacts.join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        if precreate_out {
            fs::create_dir_all(cwd.join("out")).unwrap();
        }
        for (name, bytes) in files {
            fs::write(cwd.join(name), bytes).unwrap();
        }
        let result = signal(&bin, &cwd, &artifacts.join("tmp"), argv);
        for (label, bytes) in [("stdout", &result.stdout), ("stderr", &result.stderr)] {
            fs::write(artifacts.join(format!("{label}.log")), bytes).unwrap();
        }
        observed.push(result);
    }
    let (native, ares) = (observed.remove(0), observed.remove(0));
    assert_eq!(ares.code, native.code, "exit code for {case}");
    assert_eq!(ares.stdout, native.stdout, "stdout for {case}");
    let normalize = |bytes: &[u8], cwd: &Path| {
        String::from_utf8_lossy(bytes)
            .replace(cwd.to_string_lossy().as_ref(), "")
            .into_bytes()
    };
    assert_eq!(
        normalize(&ares.stderr, &root.join("ares/cwd")),
        normalize(&native.stderr, &root.join("native/cwd")),
        "stderr for {case}"
    );
    assert_eq!(
        ares.files.keys().collect::<Vec<_>>(),
        native.files.keys().collect::<Vec<_>>(),
        "files for {case}"
    );
    for (path, native_bytes) in &native.files {
        compare_file(native_bytes, &ares.files[path], path);
    }
    (native, ares, root)
}

fn assert_code(result: &Observed, code: i32, return_code: i32) {
    assert_eq!(result.code, Some(code));
    let report: serde_json::Value = serde_json::from_slice(
        result
            .files
            .iter()
            .find(|(path, _)| path.ends_with("result.json"))
            .map(|(_, bytes)| bytes.as_slice())
            .expect("result.json"),
    )
    .unwrap();
    assert_eq!(report["return_code"], return_code);
}

#[test]
fn earlier_input_error_beats_later_invalid_order() {
    let script = project(CONTROL, &[SCRIPT]);
    let damaged = damaged_with_script();
    let broken_stl = b"solid x\nbroken".to_vec();
    for (case, argv, precreate, first, second, code) in [
        (
            "script-script-stl",
            vec!["--debug", "0", "--outputdir", "out", "--export-stl"],
            true,
            ("a.3mf", script.clone()),
            ("b.3mf", script.clone()),
            237,
        ),
        (
            "script-script-3mf",
            vec!["--debug", "0", "--export-3mf", "exported.3mf"],
            false,
            ("a.3mf", script.clone()),
            ("b.3mf", script.clone()),
            237,
        ),
        (
            "script-script-sliced",
            vec![
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-3mf",
                "exported.3mf",
            ],
            true,
            ("a.3mf", script.clone()),
            ("b.3mf", script.clone()),
            237,
        ),
        (
            "damaged-script-stl",
            vec!["--debug", "0", "--outputdir", "out", "--export-stl"],
            true,
            ("a.3mf", damaged.clone()),
            ("b.3mf", script.clone()),
            250,
        ),
        (
            "damaged-script-3mf",
            vec!["--debug", "0", "--export-3mf", "exported.3mf"],
            false,
            ("a.3mf", damaged.clone()),
            ("b.3mf", script.clone()),
            250,
        ),
        (
            "damaged-script-sliced",
            vec![
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-3mf",
                "exported.3mf",
            ],
            true,
            ("a.3mf", damaged.clone()),
            ("b.3mf", script.clone()),
            250,
        ),
        (
            "broken-stl-script-stl",
            vec!["--debug", "0", "--outputdir", "out", "--export-stl"],
            true,
            ("a.stl", broken_stl.clone()),
            ("b.3mf", script.clone()),
            250,
        ),
        (
            "broken-stl-script-3mf",
            vec!["--debug", "0", "--export-3mf", "exported.3mf"],
            false,
            ("a.stl", broken_stl.clone()),
            ("b.3mf", script.clone()),
            250,
        ),
        (
            "broken-stl-script-sliced",
            vec![
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-3mf",
                "exported.3mf",
            ],
            true,
            ("a.stl", broken_stl.clone()),
            ("b.3mf", script.clone()),
            250,
        ),
    ] {
        let mut full: Vec<&str> = argv.clone();
        full.push(first.0);
        full.push(second.0);
        let (native, _, _root) = pair(case, &full, &[first, second], precreate);
        assert_code(&native, code, if code == 237 { -19 } else { -6 });
    }
}

#[test]
fn first_project_script_beats_later_stl_input_count() {
    let script = project(CONTROL, &[SCRIPT]);
    let cube = fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap();
    for (case, argv, precreate) in [
        (
            "script-stl-3mf",
            vec!["--debug", "0", "--export-3mf", "exported.3mf"],
            false,
        ),
        (
            "script-stl-sliced",
            vec![
                "--debug",
                "0",
                "--slice",
                "1",
                "--outputdir",
                "out",
                "--export-3mf",
                "exported.3mf",
            ],
            true,
        ),
    ] {
        let mut full = argv;
        full.extend(["a.3mf", "b.stl"]);
        let (native, _, _root) = pair(
            case,
            &full,
            &[("a.3mf", script.clone()), ("b.stl", cube.clone())],
            precreate,
        );
        assert_code(&native, 237, -19);
    }
}
