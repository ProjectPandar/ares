use std::{fs, path::Path};

use super::route_harness::{
    assert_equal_outputs, parity_fixture, preset_paths, run_ares, run_native,
};
use crate::runner::OrcaRunner;

fn pair_dirs(name: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("assemble-mixed-info-{name}-"))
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
fn assemble_info_mixed_3mf_and_stl_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let saved = fs::read(parity_fixture("export-stl-saved-project/saved.3mf")).unwrap();
    let plain = fs::read(parity_fixture("export-stl-plain-raw/plain.3mf")).unwrap();
    let cube = fs::read(parity_fixture("cube10.stl")).unwrap();
    let (settings, filament) = preset_paths();

    for (arr_tag, arr_flags) in [
        ("absent", &[][..]),
        ("arr0", &["--arrange", "0"][..]),
        ("arr1", &["--arrange", "1"][..]),
    ] {
        let label = format!("saved-plus-stl-{arr_tag}");
        let (_tmp, n, a) = pair_dirs(&label);
        write_pair(&n, &a, "in/saved.3mf", &saved);
        write_pair(&n, &a, "in/a.stl", &cube);
        let mut args = vec!["--assemble", "--info"];
        args.extend_from_slice(arr_flags);
        args.extend_from_slice(&["in/saved.3mf", "in/a.stl"]);
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{label}");
        assert_equal_outputs(&label, &native, &ares);
        assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log");
        assert!(
            ares.stdout.contains("number_of_facets = 24\n"),
            "{label}: expected merged assembly facets, got:\n{}",
            ares.stdout
        );

        let label = format!("plain-plus-stl-{arr_tag}");
        let (_tmp, n, a) = pair_dirs(&label);
        write_pair(&n, &a, "in/plain.3mf", &plain);
        write_pair(&n, &a, "in/a.stl", &cube);
        let mut args = vec![
            "--assemble",
            "--info",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
        ];
        args.extend_from_slice(arr_flags);
        args.extend_from_slice(&["in/plain.3mf", "in/a.stl"]);
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{label}");
        assert_equal_outputs(&label, &native, &ares);
        assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log");
        assert!(
            ares.stdout.contains("number_of_facets = 24\n"),
            "{label}: expected merged assembly facets, got:\n{}",
            ares.stdout
        );
    }

    let label = "saved-plus-stl-uptodate";
    let (_tmp, n, a) = pair_dirs(label);
    write_pair(&n, &a, "in/saved.3mf", &saved);
    write_pair(&n, &a, "in/a.stl", &cube);
    let args = [
        "--assemble",
        "--uptodate",
        "--info",
        "in/saved.3mf",
        "in/a.stl",
    ];
    let native = run_native(&runner, &n, &args);
    let ares = run_ares(&a, None, &args);
    assert_eq!(native.code, Some(0), "{label}");
    assert_equal_outputs(label, &native, &ares);
    assert_eq!(ares.log_lines, native.log_lines, "{label}: run.log");
}

#[test]
fn assemble_accepts_step_input() {
    let (_tmp, _n, a) = pair_dirs("step-input");
    let step = fs::read(parity_fixture("export-stl-direct/cube.step")).unwrap();
    let (settings, filament) = preset_paths();
    let path = a.join("in/cube.step");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, &step).unwrap();

    let ares = run_ares(
        &a,
        None,
        &[
            "--assemble",
            "--slice",
            "0",
            "--load-settings",
            settings.as_str(),
            "--load-filaments",
            filament.as_str(),
            "in/cube.step",
        ],
    );
    assert_eq!(ares.code, Some(0), "STEP input stderr: {}", ares.stderr);
    assert!(ares.files.contains_key("plate_1.gcode"));
    let report: serde_json::Value = serde_json::from_slice(&ares.files["result.json"]).unwrap();
    assert_eq!(report["return_code"], 0);
}

#[test]
fn info_volume_matches_native_for_centered_saved_meshes() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for fixture in [
        "pressure-equalizer-real-geometry/pe-high-precision.3mf",
        "auto-brim-first-instance-height/first-instance-z-scaled.3mf",
        "auto-brim-first-instance-height/second-instance-z-scaled.3mf",
        "hole-to-polyhole/twisted-43-sincos.3mf",
        "hole-to-polyhole/untwisted-fine-radius.3mf",
    ] {
        let bytes = fs::read(parity_fixture(fixture)).unwrap();
        let (_tmp, n, a) = pair_dirs("mesh-volume");
        write_pair(&n, &a, "input.3mf", &bytes);
        let args = ["--info", "input.3mf"];
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{fixture}");
        assert_equal_outputs(fixture, &native, &ares);
    }
}

#[test]
fn inspect_mesh_grounds_non_bambu_geometry_imports() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for fixture in [
        "three-mf-geometry-import/prusa-nonempty.3mf",
        "three-mf-geometry-import/prusa-empty.3mf",
        "three-mf-geometry-import/other-unknown-project-config.3mf",
        "three-mf-geometry-import/other-empty.3mf",
        "three-mf-geometry-import/malformed-project-config.3mf",
        "three-mf-geometry-import/other-nonempty.3mf",
    ] {
        let bytes = fs::read(parity_fixture(fixture)).unwrap();
        let (_tmp, n, a) = pair_dirs("inspect-mesh-ground");
        write_pair(&n, &a, "input.3mf", &bytes);
        let args = ["--inspect-mesh", "input.3mf"];
        let native = run_native(&runner, &n, &args);
        let ares = run_ares(&a, None, &args);
        assert_eq!(native.code, Some(0), "{fixture}");
        assert_eq!(ares.code, native.code, "{fixture}: exit code");
        assert_eq!(ares.stderr, native.stderr, "{fixture}: stderr");
        let mut native_json: serde_json::Value = serde_json::from_str(&native.stdout).unwrap();
        let mut ares_json: serde_json::Value = serde_json::from_str(&ares.stdout).unwrap();
        native_json.as_object_mut().unwrap().remove("sources");
        ares_json.as_object_mut().unwrap().remove("sources");
        assert_eq!(ares_json, native_json, "{fixture}: inspect output");
    }
}
