use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};

use super::temp_root;
use crate::runner::{OrcaRunner, repo_root};

fn patched_project_settings(input: &[u8], mut patch: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut value: Value = serde_json::from_slice(&bytes).unwrap();
            patch(&mut value);
            bytes = serde_json::to_vec(&value).unwrap();
        }
        output
            .start_file(
                member.name(),
                zip::write::SimpleFileOptions::default().compression_method(member.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn profiles(relative: &[&str]) -> Vec<String> {
    relative
        .iter()
        .map(|path| {
            repo_root()
                .join("OrcaSlicer/resources/profiles")
                .join(path)
                .display()
                .to_string()
        })
        .collect()
}

const MODEL: &str = "tests/parity/stl-exact-repeated-corners/repeat-chain.stl";

#[test]
fn nil_flow_ratio_first_filament_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-fix1-nil-first-");
    let [machine, process]: [String; 2] = profiles(&[
        "Creality/machine/Creality Ender-3 0.4 nozzle.json",
        "Creality/process/0.20mm Standard @Creality Ender3 0.4.json",
    ])
    .try_into()
    .unwrap();
    let [filament]: [String; 1] = profiles(&["Creality/filament/Generic PLA @Creality.json"])
        .try_into()
        .unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament}").into(),
        "--filament-flow-ratio=nil,1".into(),
        repo_root().join(MODEL).into_os_string(),
    ]
    .map(OsString::from);
    super::compare_refusal(&runner, &root, &argv, 205);
}

#[test]
fn nil_flow_ratio_x1c_first_filament_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-fix1-nil-x1c-first-");
    let [machine, process]: [String; 2] = profiles(&[
        "BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json",
        "BBL/process/0.20mm Standard @BBL X1C.json",
    ])
    .try_into()
    .unwrap();
    let [filament]: [String; 1] = profiles(&["BBL/filament/Bambu PLA Basic @BBL X1C.json"])
        .try_into()
        .unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament}").into(),
        "--filament-flow-ratio=nil,1".into(),
        repo_root().join(MODEL).into_os_string(),
    ]
    .map(OsString::from);
    super::compare_refusal(&runner, &root, &argv, 205);
}

#[test]
fn nil_flow_ratio_second_used_filament_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-fix1-nil-second-");
    let [machine, process]: [String; 2] = profiles(&[
        "Creality/machine/Creality Ender-3 0.4 nozzle.json",
        "Creality/process/0.20mm Standard @Creality Ender3 0.4.json",
    ])
    .try_into()
    .unwrap();
    let [filament]: [String; 1] = profiles(&["Creality/filament/Generic PLA @Creality.json"])
        .try_into()
        .unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament}").into(),
        "--filament-flow-ratio=1,nil".into(),
        "--enable-support=1".into(),
        "--support-filament=2".into(),
        repo_root().join(MODEL).into_os_string(),
    ]
    .map(OsString::from);
    super::compare_refusal(&runner, &root, &argv, 205);
}

#[test]
fn nil_flow_ratio_x1c_unused_second_column_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-fix1-nil-x1c-");
    let [machine, process]: [String; 2] = profiles(&[
        "BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json",
        "BBL/process/0.20mm Standard @BBL X1C.json",
    ])
    .try_into()
    .unwrap();
    let [filament]: [String; 1] = profiles(&["BBL/filament/Bambu PLA Basic @BBL X1C.json"])
        .try_into()
        .unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{machine};{process}").into(),
        "--load-filaments".into(),
        format!("{filament};{filament}").into(),
        "--filament-flow-ratio=1,nil".into(),
        "--sparse-infill-filament-id=2".into(),
        "--enable-prime-tower=1".into(),
        repo_root().join(MODEL).into_os_string(),
    ]
    .map(OsString::from);
    let native = crate::case_support::cli_no_check::run(runner.bin(), &root, "native", &argv);
    let ares = crate::case_support::cli_no_check::run(
        std::path::Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &argv,
    );
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(
        crate::native_wall_clock::result_comparison_bytes(
            &fs::read(root.join("ares/cwd/out/result.json")).unwrap()
        ),
        crate::native_wall_clock::result_comparison_bytes(
            &fs::read(root.join("native/cwd/out/result.json")).unwrap()
        ),
        "{root:?}"
    );
    assert!(root.join("ares/cwd/out/plate_1.gcode").exists(), "{root:?}");
    assert!(
        root.join("native/cwd/out/plate_1.gcode").exists(),
        "{root:?}"
    );
}

#[test]
fn nil_flow_ratio_project_settings_refuses_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-fix1-nil-project-");
    let input = root.join("nil-flow.3mf");
    let bytes = patched_project_settings(
        include_bytes!("../../../../../tests/parity/mixed-filament-runtime/gradient-tower.3mf"),
        |value| {
            value["filament_flow_ratio"] = json!(["nil", "nil", "nil"]);
        },
    );
    fs::write(&input, bytes).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    super::compare_refusal(&runner, &root, &argv, 205);
}
