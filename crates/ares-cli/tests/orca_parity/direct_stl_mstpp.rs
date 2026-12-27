use super::*;

#[test]
fn omitted_mstpp_matches_native() {
    compare("omitted", &[], &[], false);
}

#[test]
fn zero_mstpp_matches_omission() {
    compare("zero", &["--mstpp", "0"], &[], false);
}

#[test]
fn prefixed_mstpp_uses_the_integer_prefix_like_native() {
    compare("prefix", &["--mstpp", "0x"], &[], false);
}

#[test]
fn padded_mstpp_uses_the_integer_prefix_like_native() {
    compare("padded", &["--mstpp", " 0 "], &[], false);
}

#[test]
fn negative_mstpp_equals_after_slice_matches_omission() {
    compare("after-equals", &[], &["--mstpp=-1"], false);
}

#[test]
fn negative_mstpp_separate_after_slice_matches_omission() {
    compare("after-separate", &[], &["--mstpp", "-1"], false);
}

#[test]
fn negative_mstpp_equals_before_slice_retains_gcode() {
    compare("before-equals", &["--mstpp=-1"], &[], true);
}

#[test]
fn negative_mstpp_separate_before_slice_retains_gcode() {
    compare("before-separate", &["--mstpp", "-1"], &[], true);
}

fn compare(case: &str, before: &[&str], after: &[&str], limited: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("direct-stl-mstpp-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let args = fixture_arguments(&root, "0");
    let argv = before
        .iter()
        .map(OsString::from)
        .chain(args(after))
        .collect::<Vec<_>>();
    let native = observe(runner.bin(), &root, "native", &argv, limited);
    if case != "omitted" {
        let omission = observe(runner.bin(), &root, "native-control", &args(&[]), false);
        assert!(
            native.1 == omission.1,
            "Native omission control at {root:?}"
        );
        if !limited {
            assert_eq!(native.0, omission.0, "Native omission control at {root:?}");
        }
    }
    let ares = observe(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
        limited,
    );
    assert_eq!(native.0, ares.0, "normalized report at {root:?}");
    assert!(
        native.1 == ares.1,
        "complete ordered G-code differs at {root:?}"
    );
}

fn observe(
    bin: &Path,
    root: &Path,
    engine: &str,
    argv: &[OsString],
    limited: bool,
) -> (Value, Vec<u8>) {
    let output = run(bin, root, engine, argv);
    let cwd = root.join(engine).join("cwd");
    let out = cwd.join("out");
    assert_eq!(
        output.status.code(),
        Some(if limited { 198 } else { 0 }),
        "{engine} slice at {out:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "{out:?}");
    assert_eq!(inventory(&out), ["plate_1.gcode", "result.json"], "{out:?}");
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["warnings"], json!([]), "{out:?}");
    let plates = report["sliced_plates"].as_array().unwrap();
    assert_eq!(plates.len(), 1, "{out:?}");
    assert_eq!(plates[0]["id"], 1, "{out:?}");
    let normalized = if limited {
        assert_eq!(report["return_code"], -58, "{out:?}");
        assert_eq!(report["plate_index"], 1, "{out:?}");
        assert_eq!(
            report["error_string"],
            "Slicing time of a certain plate exceeds the limit. Please simplify the model or use a larger slicing layer height.",
            "{out:?}"
        );
        let seconds = plates[0]["sliced_time"].as_u64().unwrap();
        let warning = format!("plate 1's slice time {seconds} exceeds the limit -1, return error.");
        assert_eq!(plates[0]["warning_message"], warning, "{out:?}");
        assert_eq!(
            fs::read_to_string(cwd.join("00000.log")).unwrap(),
            format!("{warning}\n"),
            "{out:?}"
        );
        json!({ "code": report["return_code"], "plate": report["plate_index"],
            "error": report["error_string"], "triangles": plates[0]["triangle_count"] })
    } else {
        assert_eq!(report["return_code"], 0, "{out:?}");
        assert_eq!(plates[0]["warning_message"], "", "{out:?}");
        assert!(!cwd.join("00000.log").exists(), "{out:?}");
        normalized_report(&out)
    };
    (normalized, normalized_gcode(&out.join("plate_1.gcode")))
}
