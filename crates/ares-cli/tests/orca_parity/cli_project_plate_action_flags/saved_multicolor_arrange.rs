use std::{ffi::OsString, fs, path::Path};

use serde_json::Value;

use super::{OrcaRunner, compare_ordered_bytes_generator_only};
use crate::{
    artifacts,
    case_support::{cli_no_check::run, direct_stl_slice::inventory},
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

#[test]
fn saved_multicolor_arrangement_policy_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-multicolor-arrange-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::copy(
        repo_root().join(
            "tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_two_filaments_no_tower.3mf",
        ),
        root.join("project.3mf"),
    )
    .unwrap();

    let native_allowed = run_case(&runner, &root, "native-allowed", "1");
    let native_rejected = run_case(&runner, &root, "native-rejected", "0");
    assert_success(&native_allowed, &root.join("native-allowed"));
    assert_failure(&native_rejected, &root.join("native-rejected"));

    let ares_allowed = run_case_with_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares-allowed",
        "1",
    );
    assert_cli_parity(
        &native_allowed,
        &ares_allowed,
        &root.join("native-allowed"),
        &root.join("ares-allowed"),
    );
    assert_success(&ares_allowed, &root.join("ares-allowed"));
    compare_gcode(&root.join("native-allowed"), &root.join("ares-allowed"));

    let ares_rejected = run_case_with_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares-rejected",
        "0",
    );
    assert_cli_parity(
        &native_rejected,
        &ares_rejected,
        &root.join("native-rejected"),
        &root.join("ares-rejected"),
    );
    assert_failure(&ares_rejected, &root.join("ares-rejected"));
}

fn run_case(runner: &OrcaRunner, root: &Path, label: &str, policy: &str) -> std::process::Output {
    run_case_with_bin(runner.bin(), root, label, policy)
}

fn run_case_with_bin(bin: &Path, root: &Path, label: &str, policy: &str) -> std::process::Output {
    let work = root.join(label);
    fs::create_dir_all(work.join("out")).unwrap();
    let argv: Vec<OsString> = [
        "--slice",
        "1",
        "--arrange",
        "1",
        &format!("--allow-multicolor-oneplate={policy}"),
        "--outputdir",
        "out",
    ]
    .into_iter()
    .map(OsString::from)
    .chain([work.parent().unwrap().join("project.3mf").into_os_string()])
    .collect();
    fs::write(work.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let output = run(bin, root, label, &argv);
    fs::write(work.join("stdout"), &output.stdout).unwrap();
    fs::write(work.join("stderr"), &output.stderr).unwrap();
    fs::write(work.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
    output
}

fn assert_cli_parity(
    native: &std::process::Output,
    ares: &std::process::Output,
    native_work: &Path,
    ares_work: &Path,
) {
    assert_eq!(ares.status, native.status, "{ares_work:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout: {ares_work:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr: {ares_work:?}");
    assert_eq!(
        inventory(&ares_work.join("cwd/out")),
        inventory(&native_work.join("cwd/out")),
        "inventory: {ares_work:?}"
    );
    let native_report = fs::read(native_work.join("cwd/out/result.json")).unwrap();
    let ares_report = fs::read(ares_work.join("cwd/out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "result.json: {ares_work:?}"
    );
}

fn assert_success(output: &std::process::Output, work: &Path) {
    assert_eq!(output.status.code(), Some(0), "{work:?}");
    assert_eq!(
        inventory(&work.join("cwd/out")),
        ["plate_1.gcode", "result.json"]
    );
    let report: Value =
        serde_json::from_slice(&fs::read(work.join("cwd/out/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{work:?}");
}

fn assert_failure(output: &std::process::Output, work: &Path) {
    assert_eq!(output.status.code(), Some(235), "{work:?}");
    assert_eq!(inventory(&work.join("cwd/out")), ["result.json"]);
    let report: Value =
        serde_json::from_slice(&fs::read(work.join("cwd/out/result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], -21, "{work:?}");
    assert_eq!(
        report["error_string"], "An error occurred when auto-arranging object(s).",
        "{work:?}"
    );
}

fn compare_gcode(native: &Path, ares: &Path) {
    let native = fs::read(native.join("cwd/out/plate_1.gcode")).unwrap();
    let ares = fs::read(ares.join("cwd/out/plate_1.gcode")).unwrap();
    compare_ordered_bytes_generator_only(&native, &ares).unwrap();
}
