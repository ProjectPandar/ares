use super::*;

fn fixture(case: &str) -> Option<(OrcaRunner, std::path::PathBuf)> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let root = tempfile::Builder::new()
        .prefix(&format!("direct-stl-clone-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    Some((runner, root))
}

#[test]
fn omitted_clone_keeps_forced_arrangement_like_native() {
    let Some((runner, root)) = fixture("omitted") else {
        return;
    };
    let argv = fixture_arguments(&root, "1")(&[]);
    assert_eq!(
        slice(runner.bin(), &root, "native", &argv),
        ares_slice(&root, &argv)
    );
}

#[test]
fn clone_count_one_keeps_imported_pose_like_native() {
    compare_one("0");
}

#[test]
fn clone_count_one_keeps_forced_arrangement_like_native() {
    compare_one("1");
}

fn compare_one(arrange: &str) {
    let Some((runner, root)) = fixture(arrange) else {
        return;
    };
    let args = fixture_arguments(&root, arrange);
    let argv = args(&["--clone-objects", "1"]);
    let native = slice(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native,
        slice(runner.bin(), &root, "native-control", &args(&[]))
    );
    assert_eq!(native, ares_slice(&root, &argv));
}

#[test]
fn clone_count_two_arranges_distinct_objects_like_native() {
    let Some((runner, root)) = fixture("two") else {
        return;
    };
    let argv = fixture_arguments(&root, "1")(&["--clone-objects", "2"]);
    let (native_report, native_gcode) = slice(runner.bin(), &root, "native", &argv);
    let gcode = std::str::from_utf8(&native_gcode).unwrap();
    assert!(gcode.contains("; printing object first.stl_1 id:0 copy 0"));
    assert!(gcode.contains("; printing object first.stl_2 id:1 copy 0"));
    let (ares_report, ares_gcode) = ares_slice(&root, &argv);
    assert_eq!(ares_report, native_report, "normalized report at {root:?}");
    assert!(
        ares_gcode == native_gcode,
        "complete ordered G-code differs at {root:?}"
    );
}

#[test]
fn repeated_clone_counts_apply_per_input_like_native() {
    let Some((runner, root)) = fixture("multi") else {
        return;
    };
    let args = fixture_arguments(&root, "1");
    let second = root.join("second.stl");
    fs::copy(root.join("first.stl"), &second).unwrap();
    let mut argv = args(&["--clone-objects", "2", "--clone-objects=-1"]);
    argv.push(second.into_os_string());
    let (native_report, native_gcode) = slice(runner.bin(), &root, "native", &argv);
    let gcode = std::str::from_utf8(&native_gcode).unwrap();
    assert!(gcode.contains("; printing object first.stl_1 id:0 copy 0"));
    assert!(gcode.contains("; printing object first.stl_2 id:1 copy 0"));
    assert!(gcode.contains("; printing object second.stl id:2 copy 0"));
    let (ares_report, ares_gcode) = ares_slice(&root, &argv);
    assert_eq!(ares_report, native_report, "normalized report at {root:?}");
    assert!(
        ares_gcode == native_gcode,
        "complete ordered G-code differs at {root:?}"
    );
}

#[test]
fn clone_count_list_must_match_input_count_like_native() {
    compare_rejection("invalid-cardinality", "1,1", true);
}

#[test]
fn clone_count_requires_loaded_filaments_like_native() {
    compare_rejection("missing-filaments", "1", false);
}

#[test]
fn clone_count_above_native_limit_is_rejected_like_native() {
    compare_rejection("over-limit", "513", true);
}

fn compare_rejection(case: &str, count: &str, load_filaments: bool) {
    let Some((runner, root)) = fixture(case) else {
        return;
    };
    let mut argv = fixture_arguments(&root, "0")(&["--clone-objects", count]);
    if !load_filaments {
        let index = argv
            .iter()
            .position(|arg| arg == "--load-filaments")
            .unwrap();
        argv.drain(index..index + 2);
    }
    let failure = |bin: &Path, engine: &str| {
        let output = run(bin, &root, engine, &argv);
        assert_eq!(
            output.status.code(),
            Some(254),
            "{engine} at {root:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let out = root.join(engine).join("cwd/out");
        assert_eq!(inventory(&out), ["result.json"], "{out:?}");
        let mut report: Value =
            serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
        assert_eq!(report["return_code"], -2);
        assert_eq!(report["plate_index"], 0);
        assert_eq!(report["error_string"], "Invalid parameters to the slicer.");
        let report = report.as_object_mut().unwrap();
        // Native exits before initializing the timing fields.
        report.remove("prepare_time");
        report.remove("export_time");
        report.clone()
    };
    let native = failure(runner.bin(), "native");
    let ares = failure(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(ares, native, "{root:?}");
}

fn ares_slice(root: &Path, argv: &[OsString]) -> (Value, Vec<u8>) {
    slice(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv)
}
