use std::{ffi::OsString, fs, path::Path};

use super::super::cli_no_check::{inventory, run};
use super::{CUBE10, IRREGULAR_TETRAHEDRON, assert_multi_summary, root};
use crate::{native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const A1M_MACHINE: &[u8] =
    include_bytes!("../../../../tests/parity/cli-explicit-machine-limits/machine.json");
const A1M_PROCESS: &[u8] =
    include_bytes!("../../../../tests/parity/cli-explicit-machine-limits/process.json");
const A1M_FILAMENT: &[u8] =
    include_bytes!("../../../../tests/parity/cli-explicit-machine-limits/filament.json");
const CORE_MACHINE: &[u8] =
    include_bytes!("../../../../tests/parity/direct-stl-process-compatibility/machine.json");
const CORE_PROCESS: &[u8] =
    include_bytes!("../../../../tests/parity/direct-stl-process-compatibility/process.json");
const CORE_FILAMENT: &[u8] =
    include_bytes!("../../../../tests/parity/direct-stl-process-compatibility/filament.json");
#[test]
fn cli_inspect_mesh_reports_loaded_a1m_single() {
    compare_preset_summary(
        "loaded-a1m-single",
        &[("cube10.stl", CUBE10)],
        [A1M_MACHINE, A1M_PROCESS, A1M_FILAMENT],
        &["cube10.stl"],
    );
}

#[test]
fn cli_inspect_mesh_reports_loaded_a1m_two() {
    compare_preset_summary(
        "loaded-a1m-two",
        &[
            ("cube10.stl", CUBE10),
            ("irregular-tetrahedron.stl", IRREGULAR_TETRAHEDRON),
        ],
        [A1M_MACHINE, A1M_PROCESS, A1M_FILAMENT],
        &["irregular-tetrahedron.stl", "cube10.stl"],
    );
}

#[test]
fn cli_inspect_mesh_reports_loaded_core_one_single() {
    compare_preset_summary(
        "loaded-core-single",
        &[("cube10.stl", CUBE10)],
        [CORE_MACHINE, CORE_PROCESS, CORE_FILAMENT],
        &["cube10.stl"],
    );
}

#[test]
fn cli_inspect_mesh_reports_loaded_core_one_two() {
    compare_preset_summary(
        "loaded-core-two",
        &[
            ("cube10.stl", CUBE10),
            ("irregular-tetrahedron.stl", IRREGULAR_TETRAHEDRON),
        ],
        [CORE_MACHINE, CORE_PROCESS, CORE_FILAMENT],
        &["irregular-tetrahedron.stl", "cube10.stl"],
    );
}

fn compare_preset_summary(
    name: &str,
    inputs: &[(&str, &[u8])],
    presets: [&[u8]; 3],
    object_names: &[&str],
) {
    let [machine, process, filament] = presets;
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = root(name);
    let machine_path = root.join("machine.json");
    let process_path = root.join("process.json");
    let filament_path = root.join("filament.json");
    fs::write(&machine_path, machine).unwrap();
    fs::write(&process_path, process).unwrap();
    fs::write(&filament_path, filament).unwrap();
    let settings = format!("{};{}", machine_path.display(), process_path.display());
    let mut args: Vec<OsString> = vec![
        "--inspect-mesh".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        filament_path.as_os_str().to_owned(),
    ];
    for (filename, input) in inputs {
        let input_path = root.join(filename);
        fs::write(&input_path, input).unwrap();
        args.push(input_path.into_os_string());
    }
    let native = run(runner.bin(), &root, "native", &args);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);

    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(inventory(&root.join("native/cwd")), ["out/", "result.json"]);
    assert_multi_summary(&native.stdout, inputs, object_names, &root);
    assert_eq!(native.stderr, b"", "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "inspect JSON differs: {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs: {root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd")),
        ["out/", "result.json"],
        "{root:?}"
    );
    assert_eq!(
        result_comparison_bytes(&fs::read(root.join("ares/cwd/result.json")).unwrap()),
        result_comparison_bytes(&fs::read(root.join("native/cwd/result.json")).unwrap()),
        "result.json differs: {root:?}"
    );
}
