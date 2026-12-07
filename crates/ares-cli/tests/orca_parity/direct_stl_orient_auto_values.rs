use super::{OrcaRunner, OsString, Path, artifacts, fixture_arguments, fs, inventory, run, slice};

#[test]
fn canonical_auto() {
    compare(&["--orient", "2"], false);
}

#[test]
fn three_before_slice_is_auto() {
    compare(&["--orient", "3"], true);
}

#[test]
fn three_after_slice_is_auto() {
    compare(&["--orient", "3"], false);
}

#[test]
fn byte_max_before_slice_is_auto() {
    compare(&["--orient", "255"], true);
}

#[test]
fn byte_max_after_slice_is_auto() {
    compare(&["--orient", "255"], false);
}

#[test]
fn negative_value_is_auto() {
    compare(&["--orient", "-1"], true);
}

#[test]
fn negative_value_with_equals_is_auto() {
    compare(&["--orient=-1"], true);
}

#[test]
fn value_above_byte_max_is_auto() {
    compare(&["--orient", "256"], true);
}

#[test]
fn int_min_is_auto() {
    compare(&["--orient", "-2147483648"], true);
}

#[test]
fn int_max_is_auto() {
    compare(&["--orient", "2147483647"], true);
}

#[test]
fn overflowing_value_is_rejected_without_artifacts() {
    rejects("2147483648");
}

#[test]
fn nonnumeric_value_is_rejected_without_artifacts() {
    rejects("nonsense");
}

fn compare(orient: &[&str], before_slice: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_root();
    let arguments = fixture_arguments(&root, "0");
    let argv = if before_slice {
        orient
            .iter()
            .map(OsString::from)
            .chain(arguments(&[]))
            .collect()
    } else {
        arguments(orient)
    };
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let (native_report, native_gcode) = slice(runner.bin(), &root, "native", &argv);
    let (auto_report, auto_gcode) = slice(
        runner.bin(),
        &root,
        "native-auto",
        &arguments(&["--orient", "2"]),
    );
    assert_eq!(native_report, auto_report, "Native auto report: {root:?}");
    assert!(native_gcode == auto_gcode, "Native auto G-code: {root:?}");

    let (ares_report, ares_gcode) =
        slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares_report, native_report, "complete report: {root:?}");
    assert!(ares_gcode == native_gcode, "complete G-code: {root:?}");
}

fn rejects(value: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_root();
    let argv = fixture_arguments(&root, "0")(&["--orient", value]);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    // Exact CLI parse error status and diagnostics are intentionally deferred.
    for (engine, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let output = run(bin, &root, engine, &argv);
        assert!(
            output.status.code().is_some_and(|code| code != 0),
            "{engine}: {root:?}"
        );
        let cwd = root.join(engine).join("cwd");
        assert!(inventory(&cwd.join("out")).is_empty(), "{cwd:?}");
        assert!(!cwd.join("result.json").exists(), "{cwd:?}");
    }
}

fn artifacts_root() -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix("direct-stl-orient-auto-values-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}
