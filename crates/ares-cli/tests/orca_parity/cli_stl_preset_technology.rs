//! `OrcaSlicer.cpp:1355,2418-2443,2922-3003,3925-3934,4246-4262`: loaded
//! preset stages and the technology state on the non-slice STL routes
//! (spec: docs/architecture/cli-stl-printer-technology.md).

use std::{ffi::OsString, fs, path::Path};

use crate::{
    artifacts,
    case_support::{cli_inventory as inventory, cli_run as run},
    native_environment,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

enum Log<'a> {
    Absent,
    Exact(&'a str),
    Filament(u8, &'a str),
}

fn compat(name: &str) -> String {
    path(&format!("tests/parity/validation/cli-exit/compat17/{name}"))
}

fn path(relative: &str) -> String {
    repo_root().join(relative).to_str().unwrap().to_owned()
}

/// The compat17 generic PLA filament with `printer_technology` set to `technology`.
fn tagged(root: &Path, name: &str, technology: &str) {
    let text = fs::read_to_string(compat("filament-generic-pla.json")).unwrap();
    let body = text.trim_end().strip_suffix('}').unwrap().trim_end();
    let tagged = format!("{body},\n    \"printer_technology\": \"{technology}\"\n}}\n");
    fs::write(root.join(name), tagged).unwrap();
}

fn loaded(machine: &str, process: &str, filament: &str) -> Vec<String> {
    let settings = format!("{machine};{process}");
    ["--load-settings", &settings, "--load-filaments", filament]
        .map(str::to_owned)
        .to_vec()
}

fn presets(filament: &str) -> Vec<String> {
    loaded(
        &compat("machine-same-name.json"),
        &compat("process-compatible-including.json"),
        filament,
    )
}

fn incompatible(filament: &str) -> Vec<String> {
    loaded(
        &compat("machine-same-name.json"),
        &compat("process-compatible-excluding.json"),
        filament,
    )
}

fn generic() -> String {
    compat("filament-generic-pla.json")
}

fn with(technology: &str, action: &[&str], presets: &[String]) -> Vec<String> {
    ["--printer-technology", technology]
        .iter()
        .chain(action)
        .map(|arg| (*arg).to_owned())
        .chain(presets.iter().cloned())
        .collect()
}

fn plain(action: &[&str], presets: &[String]) -> Vec<String> {
    action
        .iter()
        .map(|arg| (*arg).to_owned())
        .chain(presets.iter().cloned())
        .collect()
}

/// Runs the same argv with `clean.stl` in both engines from `root/cwd` and expects Native to
/// exit `code`. `@ROOT` names the case directory. The log variant checks Native's log shape and
/// Ares's byte-identical log when one is written.
fn compare(case: &str, args: &[String], code: i32, log: Log<'_>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        native_environment::skipped("STL preset technology Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("stl-preset-technology-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    tagged(&root, "filament-sla.json", "SLA");
    tagged(&root, "filament-fff.json", "FFF");
    let root_text = root.to_str().unwrap();
    let input = path("tests/parity/stl-exact-repeated-corners/clean.stl");
    let argv: Vec<OsString> = args
        .iter()
        .map(|arg| arg.replace("@ROOT", root_text))
        .chain(["--outputdir".into(), "out".into(), input])
        .map(OsString::from)
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");

    assert_eq!(native.status.code(), Some(code), "{root:?}");
    let native_inventory = inventory(&native_cwd);
    match log {
        Log::Absent => {
            assert_eq!(native_inventory, ["out/", "out/result.json"], "{root:?}");
            if code == 249 {
                assert_eq!(native.stderr, b"invalid printer_technology \n", "{root:?}");
            }
        }
        Log::Exact(line) => {
            assert_eq!(
                native_inventory,
                ["00000.log", "out/", "out/result.json"],
                "{root:?}"
            );
            assert_eq!(native.stderr, b"", "{root:?}");
            let log = format!("{line}\n");
            assert_eq!(
                fs::read(native_cwd.join("00000.log")).unwrap(),
                log.as_bytes(),
                "{root:?}"
            );
            assert_eq!(
                fs::read(ares_cwd.join("00000.log")).unwrap(),
                log.as_bytes(),
                "{root:?}"
            );
        }
        Log::Filament(byte, name) => {
            assert_eq!(
                native_inventory,
                ["00000.log", "out/", "out/result.json"],
                "{root:?}"
            );
            assert_eq!(native.stderr, b"", "{root:?}");
            let file = name.replace("@ROOT", root_text);
            let mut line = b"invalid printer_technology ".to_vec();
            line.push(byte);
            line.extend_from_slice(format!(", from filament file {file}\n").as_bytes());
            let native_log = fs::read(native_cwd.join("00000.log")).unwrap();
            assert!(native_log.ends_with(&line), "{root:?}");
            assert_eq!(
                fs::read(ares_cwd.join("00000.log")).unwrap(),
                native_log,
                "{root:?}"
            );
        }
    }

    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(inventory(&ares_cwd), native_inventory, "{root:?}");
    assert!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap())
            == result_comparison_bytes(&fs::read(native_cwd.join("out/result.json")).unwrap()),
        "complete report differs: {root:?}"
    );
}

const COMPATIBLE_ERROR: &str = "run 3001: process not compatible with printer.";

fn sla_info() -> Vec<String> {
    with("SLA", &["--info"], &presets(&generic()))
}

#[test]
fn sla_printer_technology_reports_invalid_technology_on_info() {
    compare("sla-info", &sla_info(), 249, Log::Absent);
}

#[test]
fn sla_printer_technology_reports_invalid_technology_on_export_3mf() {
    let args = with("SLA", &["--export-3mf", "re.3mf"], &presets(&generic()));
    compare("sla-export-3mf", &args, 249, Log::Absent);
}

#[test]
fn sla_printer_technology_reports_invalid_technology_on_sliced_export_3mf() {
    let args = with(
        "SLA",
        &["--slice", "1", "--export-3mf", "re.3mf"],
        &presets(&generic()),
    );
    compare("sla-sliced-export-3mf", &args, 249, Log::Absent);
}

#[test]
fn sla_printer_technology_reports_invalid_technology_on_export_settings() {
    let args = with(
        "SLA",
        &["--export-settings", "s.json"],
        &presets(&generic()),
    );
    compare("sla-export-settings", &args, 249, Log::Absent);
}

#[test]
fn sla_printer_technology_reports_invalid_technology_on_export_stl() {
    let args = with("SLA", &["--export-stl"], &presets(&generic()));
    compare("sla-export-stl", &args, 249, Log::Absent);
}

#[test]
fn sla_printer_technology_reports_invalid_technology_on_unarranged_export_stl() {
    let args = with(
        "SLA",
        &["--export-stl", "--arrange", "0"],
        &presets(&generic()),
    );
    compare("sla-unarranged-export-stl", &args, 249, Log::Absent);
}

#[test]
fn sla_filament_reports_invalid_technology_on_info() {
    let args = plain(&["--info"], &presets("@ROOT/filament-sla.json"));
    compare("sla-filament-info", &args, 249, Log::Absent);
}

#[test]
fn sla_filament_reports_invalid_technology_on_export_3mf() {
    let args = plain(
        &["--export-3mf", "re.3mf"],
        &presets("@ROOT/filament-sla.json"),
    );
    compare("sla-filament-export-3mf", &args, 249, Log::Absent);
}

#[test]
fn sla_filament_reports_invalid_technology_on_export_settings() {
    let args = plain(
        &["--export-settings", "s.json"],
        &presets("@ROOT/filament-sla.json"),
    );
    compare("sla-filament-export-settings", &args, 249, Log::Absent);
}

#[test]
fn sla_filament_reports_invalid_technology_on_export_stl() {
    let args = plain(&["--export-stl"], &presets("@ROOT/filament-sla.json"));
    compare("sla-filament-export-stl", &args, 249, Log::Absent);
}

#[test]
fn sla_filament_reports_invalid_technology_on_unarranged_export_stl() {
    let args = plain(
        &["--export-stl", "--arrange", "0"],
        &presets("@ROOT/filament-sla.json"),
    );
    compare(
        "sla-filament-unarranged-export-stl",
        &args,
        249,
        Log::Absent,
    );
}

#[test]
fn sla_printer_technology_with_incompatible_process_fails_before_the_late_check() {
    let args = with(
        "SLA",
        &["--info"],
        &incompatible(&compat("filament-generic-pla.json")),
    );
    compare(
        "sla-incompatible-info",
        &args,
        239,
        Log::Exact(COMPATIBLE_ERROR),
    );
}

#[test]
fn sla_printer_technology_with_fff_filament_reports_the_filament_on_info() {
    let args = with("SLA", &["--info"], &presets("@ROOT/filament-fff.json"));
    compare(
        "sla-fff-filament-info",
        &args,
        249,
        Log::Filament(1, "@ROOT/filament-fff.json"),
    );
}
