use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::Value;

use super::temp_root;
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn with_tower_settings(input: &[u8]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            config["timelapse_type"] = Value::String("1".to_owned());
            config["enable_prime_tower"] = Value::String("1".to_owned());
            bytes = serde_json::to_vec(&config).unwrap();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn assert_refusal_report_matches(runner: &OrcaRunner, relative: &str) {
    let root = temp_root("refusal-warnings-");
    let input =
        with_tower_settings(&fs::read(repo_root().join("tests/parity").join(relative)).unwrap());
    let input_path = root.join("input.3mf");
    fs::write(&input_path, &input).unwrap();
    let argv: Vec<OsString> = [
        OsString::from("--slice"),
        OsString::from("0"),
        OsString::from("--outputdir"),
        OsString::from("out"),
        input_path.into_os_string(),
    ]
    .to_vec();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(156), "{relative}: Native");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{relative}: {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "{relative}: stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "{relative}: stderr at {root:?}");
    let native_out = root.join("native/cwd/out");
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(
        inventory(&ares_out),
        inventory(&native_out),
        "{relative}: {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "{relative}: result at {root:?}"
    );
}

#[test]
fn refused_slice_reports_drop_warnings_before_recording() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for name in [
        "pre-external-wipe/single-off-threshold02.3mf",
        "pre-external-wipe/single-wipe-threshold02.3mf",
        "zero-area-orientation/fuzzy-external-target.3mf",
        "zero-area-orientation/fuzzy-none-control.3mf",
        "placeholder-double-render/small-double-target.3mf",
        "placeholder-double-render/integral-double-target.3mf",
        "placeholder-double-render/half-double-control.3mf",
        "interlocking-base/same-extruder-beam0.3mf",
        "interlocking-base/same-extruder-beam1.3mf",
        "interlocking-base/single.3mf",
        "closest-lines/single.3mf",
    ] {
        assert_refusal_report_matches(&runner, name);
    }
}
