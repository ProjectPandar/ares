//! `OrcaSlicer.cpp:3035-3042`: the single `CLI_PROCESS_NOT_COMPATIBLE` exit logs
//! `run 3039: process not compatible with printer.` at error level before
//! recording the report (spec: docs/architecture/cli-process-incompatible-log.md).

use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_environment,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const RECORD: &str = "run 3039: process not compatible with printer.\n";

fn stock(model: &str) -> String {
    repo_root()
        .join(format!(
            "tests/parity/adaptive-cubic-bodies/{model}-stock.3mf"
        ))
        .to_str()
        .unwrap()
        .to_owned()
}

fn compat(name: &str) -> String {
    super::fixture(name).to_str().unwrap().to_owned()
}

fn excluding_process() -> [String; 2] {
    [
        "--load-settings".to_owned(),
        compat("process-compatible-excluding.json"),
    ]
}

fn slice(args: &[String]) -> Vec<String> {
    ["--slice".to_owned(), "1".to_owned()]
        .into_iter()
        .chain(args.iter().cloned())
        .collect()
}

/// Runs the same argv in both engines and compares every observable product;
/// `log` names the file Native must end with the record, or `None` for no log.
fn compare(case: &str, args: &[String], input: &str, log: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("process-incompatible log Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("process-incompatible-log-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let argv: Vec<OsString> = args
        .iter()
        .map(String::as_str)
        .chain(["--outputdir", "out", input])
        .map(OsString::from)
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");

    assert_eq!(native.status.code(), Some(239), "{root:?}");
    assert_eq!(
        native.stdout, b"run found error, return -17, exit...\n",
        "{root:?}"
    );
    let logs = inventory(&native_cwd)
        .into_iter()
        .filter(|path| path.ends_with(".log"))
        .collect::<Vec<_>>();
    match log {
        Some(name) => {
            assert_eq!(logs, [name], "{root:?}");
            let text = fs::read_to_string(native_cwd.join(name)).unwrap();
            assert!(text.ends_with(RECORD), "{root:?}");
        }
        None => assert!(logs.is_empty(), "{root:?}"),
    }

    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    assert!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap())
            == result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "complete report differs: {root:?}"
    );
    for name in logs {
        assert_eq!(
            fs::read(ares_cwd.join(&name)).unwrap(),
            fs::read(native_cwd.join(&name)).unwrap(),
            "{name}: {root:?}"
        );
    }
}

#[test]
fn x1c_project_with_excluding_loaded_process_logs_incompatibility() {
    compare(
        "x1c",
        &slice(&excluding_process()),
        &stock("x1c"),
        Some("00000.log"),
    );
}

#[test]
fn mk4_project_with_excluding_loaded_process_logs_incompatibility() {
    compare(
        "mk4",
        &slice(&excluding_process()),
        &stock("mk4"),
        Some("00000.log"),
    );
}

#[test]
fn embedded_incompatible_process_logs_after_vendor_record() {
    compare(
        "embedded",
        &slice(&[]),
        &compat("process-not-compatible.3mf"),
        Some("00000.log"),
    );
}

#[test]
fn stl_with_excluding_loaded_process_logs_incompatibility() {
    let settings = format!(
        "{};{}",
        compat("machine-different-name.json"),
        compat("process-compatible-excluding.json")
    );
    let stl = repo_root().join("tests/parity/stl-exact-repeated-corners/clean.stl");
    compare(
        "stl",
        &slice(&[
            "--load-settings".to_owned(),
            settings,
            "--load-filaments".to_owned(),
            compat("filament-generic-pla.json"),
        ]),
        stl.to_str().unwrap(),
        Some("00000.log"),
    );
}

#[test]
fn slice_export_3mf_with_excluding_loaded_process_omits_early_upward_report() {
    let mut args = vec![
        "--slice".to_owned(),
        "0".to_owned(),
        "--arrange".to_owned(),
        "1".to_owned(),
        "--export-3mf".to_owned(),
        "re.3mf".to_owned(),
    ];
    args.extend(excluding_process());
    compare(
        "slice-export-3mf-upward",
        &args,
        &stock("x1c"),
        Some("00000.log"),
    );
}

#[test]
fn export_3mf_with_excluding_loaded_process_logs_incompatibility() {
    let mut args = vec!["--export-3mf".to_owned(), "re.3mf".to_owned()];
    args.extend(excluding_process());
    compare("export-3mf", &args, &stock("x1c"), Some("00000.log"));
}

#[test]
fn export_settings_with_excluding_loaded_process_logs_incompatibility() {
    let mut args = vec!["--export-settings".to_owned(), "settings.json".to_owned()];
    args.extend(excluding_process());
    compare("export-settings", &args, &stock("x1c"), Some("00000.log"));
}

#[test]
fn logfile_receives_incompatibility_record() {
    let mut args = vec!["--logfile".to_owned(), "custom.log".to_owned()];
    args.extend(excluding_process());
    compare("logfile", &slice(&args), &stock("x1c"), Some("custom.log"));
}

#[test]
fn debug_level_zero_writes_no_incompatibility_log() {
    let mut args = vec!["--debug".to_owned(), "0".to_owned()];
    args.extend(excluding_process());
    compare("debug-zero", &slice(&args), &stock("x1c"), None);
}
