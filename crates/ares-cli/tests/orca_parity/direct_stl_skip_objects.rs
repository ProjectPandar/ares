use super::*;

#[test]
fn omitted_skip_all_plates_matches_native() {
    compare("0", None);
}

#[test]
fn omitted_skip_selected_plate_matches_native() {
    compare("1", None);
}

#[test]
fn unmatched_skip_all_plates_matches_native() {
    compare("0", Some("22"));
}

#[test]
fn unmatched_skip_selected_plate_matches_native() {
    compare("1", Some("22"));
}

#[test]
fn matching_skip_all_plates_matches_native() {
    compare("0", Some("0"));
}

#[test]
fn matching_skip_selected_plate_matches_native() {
    compare("1", Some("0"));
}

fn compare(selection: &str, skip: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("direct-stl-skip-objects-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let args = fixture_arguments(&root, "0");
    let select = |mut argv: Vec<OsString>| {
        let index = argv.iter().position(|arg| arg == "--slice").unwrap();
        argv[index + 1] = selection.into();
        argv
    };
    let flags = skip.map(|id| ["--skip-objects", id]);
    let argv = select(args(flags.as_ref().map_or(&[], |flags| flags.as_slice())));
    let ares = Path::new(env!("CARGO_BIN_EXE_ares"));
    if skip == Some("0") {
        let native = skip_report(runner.bin(), &root, "native", &argv);
        assert_eq!(skip_report(ares, &root, "ares", &argv), native, "{root:?}");
    } else {
        let native = slice(runner.bin(), &root, "native", &argv);
        if skip.is_some() {
            let omission = slice(runner.bin(), &root, "native-control", &select(args(&[])));
            assert_eq!(native.0, omission.0, "{root:?}");
            assert!(
                native.1 == omission.1,
                "Native omission control at {root:?}"
            );
        }
        let ares = slice(ares, &root, "ares", &argv);
        assert_eq!(ares.0, native.0, "normalized report at {root:?}");
        assert!(
            ares.1 == native.1,
            "complete ordered G-code differs at {root:?}"
        );
    }
}

fn skip_report(bin: &Path, root: &Path, engine: &str, argv: &[OsString]) -> Value {
    let output = run(bin, root, engine, argv);
    assert_eq!(
        output.status.code(),
        Some(196),
        "{engine} at {root:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = root.join(engine).join("cwd/out");
    assert_eq!(inventory(&out), ["result.json"], "{out:?}");
    let report = normalized_report(&out);
    assert_eq!(report["return_code"], -60, "{out:?}");
    assert_eq!(report["plate_index"], 1, "{out:?}");
    assert_eq!(
        report["error_string"], "No printable objects to slice after skipping.",
        "{out:?}"
    );
    report
}
