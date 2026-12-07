use std::path::PathBuf;

use super::*;

#[test]
fn omitted_downward_check_matches_native() {
    compare(false);
}

#[test]
fn disabled_downward_check_matches_omission() {
    compare(true);
}

#[test]
fn missing_downward_target_matches_native() {
    compare_failure(
        false,
        253,
        -3,
        "The input files to the slicer are not found.",
    );
}

#[test]
fn malformed_downward_target_matches_native() {
    compare_failure(
        true,
        251,
        -5,
        "The input preset file is invalid and can not be parsed.",
    );
}

fn fixture() -> PathBuf {
    tempfile::Builder::new()
        .prefix("direct-stl-downward-settings-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn compare(disabled: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture();
    let args = fixture_arguments(&root, "0");
    let target = root.join("missing.json");
    let argv = if disabled {
        args(&[
            "--downward-check=0",
            "--downward-settings",
            target.to_str().unwrap(),
        ])
    } else {
        args(&[])
    };
    let native = slice(runner.bin(), &root, "native", &argv);
    assert!(
        native.0.get("downward_compatible_machine").is_none(),
        "{root:?}"
    );
    if disabled {
        let control = slice(runner.bin(), &root, "native-control", &args(&[]));
        assert_eq!(native.0, control.0, "{root:?}");
        assert!(native.1 == control.1, "Native omission at {root:?}");
    }
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.0, native.0, "normalized report at {root:?}");
    assert!(
        ares.1 == native.1,
        "complete ordered G-code differs at {root:?}"
    );
}

fn compare_failure(malformed: bool, status: i32, code: i32, message: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = fixture();
    let target = root.join("target.json");
    let stderr = if malformed {
        fs::write(&target, b"{\n").unwrap();
        String::new()
    } else {
        format!(
            "operator(): can not find setting file: {}\n",
            target.display()
        )
    };
    let argv = fixture_arguments(&root, "0")(&[
        "--downward-check",
        "--downward-settings",
        target.to_str().unwrap(),
    ]);
    let expected = json!({ "return_code": code, "plate_index": 0, "error_string": message });
    for (engine, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let output = run(bin, &root, engine, &argv);
        assert_eq!(
            output.status.code(),
            Some(status),
            "{engine} downward target exit at {root:?}"
        );
        assert_eq!(output.stderr, stderr.as_bytes(), "{engine} at {root:?}");
        let out = root.join(engine).join("cwd/out");
        assert_eq!(inventory(&out), ["result.json"], "{out:?}");
        let report = normalized_report(&out);
        for (key, value) in expected.as_object().unwrap() {
            assert_eq!(&report[key], value, "{key} at {out:?}");
        }
    }
}
