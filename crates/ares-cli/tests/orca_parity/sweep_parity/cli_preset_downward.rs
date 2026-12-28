//! CLI `--downward-settings` preset resolution and geometry checks
//! (`OrcaSlicer.cpp:4723-4895`).

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::{compare_slice, temp_root};
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

pub(super) fn profiles() -> PathBuf {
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
    let (ares_result, native_result) =
        (ares_out.join("result.json"), native_out.join("result.json"));
    assert_eq!(
        ares_result.exists(),
        native_result.exists(),
        "result.json existence at {root:?}"
    );
    if ares_result.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(ares_result).unwrap()),
            result_comparison_bytes(&fs::read(native_result).unwrap()),
            "result.json at {root:?}"
        );
    }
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

pub(super) const STOCK: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";

pub(super) fn flat(root: &Path, name: &str, changes: Value) -> PathBuf {
    let mut document = json!({
        "type": "machine", "from": "system", "name": name,
        "printable_area": ["0x0", "100x0", "100x100", "0x100"],
        "printable_height": "120"
    });
    let fields = document.as_object_mut().unwrap();
    for (key, value) in changes.as_object().unwrap() {
        if value.is_null() {
            fields.remove(key);
        } else {
            fields.insert(key.clone(), value.clone());
        }
    }
    let path = root.join(format!("{name}.json"));
    fs::write(&path, document.to_string()).unwrap();
    path
}

pub(super) fn compare_case(
    runner: &OrcaRunner,
    label: &str,
    prepare: impl FnOnce(&Path) -> (PathBuf, Vec<PathBuf>),
) {
    let root = temp_root(&format!("downward-{label}-"));
    let (input, settings) = prepare(&root);
    let list = settings
        .iter()
        .map(|path| path.to_str().unwrap())
        .collect::<Vec<_>>()
        .join(";");
    let args: Vec<String> = [
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--downward-check",
        "--downward-settings",
        &list,
        "--slice",
        "1",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    let (native, ares) = run_pair(runner, &root, &args, &input);
    assert_pair_parity(&root, &native, &ares);
}

pub(super) fn compare_settings(
    runner: &OrcaRunner,
    label: &str,
    files: impl FnOnce(&Path) -> Vec<PathBuf>,
) {
    compare_case(runner, label, move |root| {
        let input = root.join("input.3mf");
        fs::copy(repo_root().join(STOCK), &input).unwrap();
        (input, files(root))
    });
}

pub(super) fn bad_json(root: &Path) -> PathBuf {
    let path = root.join("bad.json");
    fs::write(&path, r#"{"type": "machine", "from": "system", "#).unwrap();
    path
}
