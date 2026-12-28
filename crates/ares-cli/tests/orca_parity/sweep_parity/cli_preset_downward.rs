//! CLI `--downward-settings` preset resolution and geometry checks
//! (`OrcaSlicer.cpp:4723-4895`).

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use super::{compare_slice, temp_root};
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn profiles() -> PathBuf {
    repo_root().join("OrcaSlicer/resources/profiles")
}

fn run_pair(
    runner: &OrcaRunner,
    root: &Path,
    args: &[String],
    input: &Path,
) -> (std::process::Output, std::process::Output) {
    let argv: Vec<OsString> = args
        .iter()
        .map(|arg| arg.as_str().into())
        .chain([input.into()])
        .collect();
    let native = run(runner.bin(), root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    (native, ares)
}

fn assert_pair_parity(root: &Path, native: &std::process::Output, ares: &std::process::Output) {
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "status at {root:?}"
    );
    assert_eq!(ares.stdout, native.stdout, "stdout at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr at {root:?}");
    let native_out = root.join("native/cwd/out");
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(
        inventory(&ares_out),
        inventory(&native_out),
        "inventory at {root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_out.join("result.json")).unwrap()),
        result_comparison_bytes(&fs::read(native_out.join("result.json")).unwrap()),
        "result.json at {root:?}"
    );
}

#[test]
fn saved_inherited_machine_downward_settings_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("saved-downward-inherited-");
    let input = root.join("input.3mf");
    fs::copy(
        repo_root().join("tests/parity/saved-seam-painted/seamgap.3mf"),
        &input,
    )
    .unwrap();
    let machine = profiles().join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let argv: Vec<OsString> = [
        "--downward-check".to_owned(),
        "--downward-settings".to_owned(),
        machine.to_string_lossy().into_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ]
    .into_iter()
    .map(OsString::from)
    .chain([input.into_os_string()])
    .collect();
    compare_slice(&runner, &root, &argv);
}

#[test]
fn saved_stock_inherited_machine_after_loaded_process_reports_downward_list() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("saved-downward-loaded-process-");
    let input = root.join("input.3mf");
    fs::copy(
        repo_root().join("tests/parity/type1-petg-switcher/pla-on.3mf"),
        &input,
    )
    .unwrap();
    let machine = profiles().join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = profiles().join("BBL/process/0.20mm Standard @BBL X1C.json");
    let filament = profiles().join("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let argv: Vec<OsString> = [
        "--load-settings".to_owned(),
        format!("{};{}", machine.display(), process.display()),
        "--load-filaments".to_owned(),
        filament.to_string_lossy().into_owned(),
        "--downward-check".to_owned(),
        "--downward-settings".to_owned(),
        machine.to_string_lossy().into_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ]
    .into_iter()
    .map(OsString::from)
    .chain([input.into_os_string()])
    .collect();
    compare_slice(&runner, &root, &argv);
}

#[test]
fn downward_settings_valid_process_reports_zero_return_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("saved-downward-wrong-type-");
    let input = root.join("input.3mf");
    fs::copy(
        repo_root().join("tests/parity/type1-petg-switcher/pla-on.3mf"),
        &input,
    )
    .unwrap();
    let process = profiles().join("BBL/process/0.20mm Standard @BBL X1C.json");
    let args: Vec<String> = [
        "--debug".to_owned(),
        "0".to_owned(),
        "--downward-check".to_owned(),
        "--downward-settings".to_owned(),
        process.to_string_lossy().into_owned(),
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
    ]
    .to_vec();
    let (native, ares) = run_pair(&runner, &root, &args, &input);
    assert_eq!(native.status.code(), Some(0));
    assert_pair_parity(&root, &native, &ares);
}
