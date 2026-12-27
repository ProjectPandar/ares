use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

#[path = "failure_report_settings/support.rs"]
mod support;

use super::{OrcaRunner, root};
use crate::{case_support::cli_no_check::run, native_wall_clock::result_comparison_bytes};
use support::{Case, cases};

fn verify(runner: &OrcaRunner, case: &Case, selection: &str) {
    let base = root(&format!("failure-report-{}-{selection}-", case.label));
    let input = base.join("project.3mf");
    fs::write(&input, &case.project).unwrap();
    let mut argv: Vec<OsString> = case.flags.iter().map(OsString::from).collect();
    argv.extend(
        ["--slice", selection, "--outputdir", "out"]
            .into_iter()
            .map(OsString::from),
    );
    argv.push(input.into_os_string());
    let native = run(runner.bin(), &base, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(case.code.rem_euclid(256)),
        "{} native at {base:?}: {}",
        case.label,
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &base, "ares", &argv);
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{} ares at {base:?}: {}",
        case.label,
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(
        ares.stdout, native.stdout,
        "{} stdout at {base:?}",
        case.label
    );
    assert_eq!(
        ares.stderr, native.stderr,
        "{} stderr at {base:?}",
        case.label
    );
    let native_out = base.join("native/cwd/out");
    let ares_out = base.join("ares/cwd/out");
    let output_names = |directory: &Path| {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        output_names(&native_out),
        ["result.json".to_owned()],
        "{} native output at {base:?}",
        case.label
    );
    assert_eq!(
        output_names(&ares_out),
        ["result.json".to_owned()],
        "{} ares output at {base:?}",
        case.label
    );
    let native_report = fs::read(native_out.join("result.json")).unwrap();
    let ares_report = fs::read(ares_out.join("result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(
        report["return_code"], case.code,
        "{} return_code at {base:?}: {report}",
        case.label
    );
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "{} result.json at {base:?}",
        case.label
    );
}

#[test]
fn failure_report_settings_match_native_for_every_early_refusal() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for case in cases() {
        for selection in case.selections {
            verify(&runner, &case, selection);
        }
    }
}
