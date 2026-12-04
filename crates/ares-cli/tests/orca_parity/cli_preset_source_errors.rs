#![cfg(target_os = "linux")]

use std::{fs, process::Command};

use serde_json::Value;

use super::direct_stl_slice::square_stl;
use crate::{
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root, stages},
};

const PET_CF: &str = "OrcaFilamentLibrary/filament/3D-Fuel/3D-Fuel PET CF @System.json";

#[test]
fn unsupported_flashforge_process_source_reports_config_file_error() {
    assert_source_rejection(
        [
            "Flashforge/machine/Flashforge Adventurer 4 Series 0.3 nozzle.json",
            "Flashforge/process/0.13mm Standard @Flashforge AD4 0.3 Nozzle.json",
            PET_CF,
        ],
        (1, "System"),
    );
}

#[test]
fn unsupported_seemecnc_machine_source_reports_config_file_error() {
    assert_source_rejection(
        [
            "SeeMeCNC/machine/SeeMeCNC_Artemis_0_4mm.json",
            "SeeMeCNC/process/0.20mm Standard @SeeMeCNC Artemis 0.4.json",
            "SeeMeCNC/filament/SeeMeCNC_PLA.json",
        ],
        (0, "System"),
    );
}

#[test]
fn empty_thinker_process_source_reports_config_file_error() {
    assert_source_rejection(
        [
            "Eryone/machine/Thinker X400 0.4 nozzle.json",
            "Eryone/process/0.20mm Standard @Thinker X400.json",
            PET_CF,
        ],
        (1, ""),
    );
}

fn assert_source_rejection(profiles: [&str; 3], (rejected, source): (usize, &str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("preset source errors require Native OrcaSlicer");
        return;
    };
    let profiles_root = repo_root().join("OrcaSlicer/resources/profiles");
    let profiles = profiles.map(|profile| profiles_root.join(profile));
    let [machine, process, filament] = profiles.each_ref().map(|path| path.to_str().unwrap());
    let rejected_file = profiles[rejected].display();
    let diagnostic = format!("file {rejected_file}'s from {source} unsupported");
    let root = runner.work_dir();
    let input = root.join("cube.stl");
    fs::write(&input, square_stl([0.0, 0.0], 20.0, 20.0)).unwrap();
    let args = [
        "--slice".to_owned(),
        "1".to_owned(),
        "--outputdir".to_owned(),
        "out".to_owned(),
        "--load-settings".to_owned(),
        format!("{machine};{process}"),
        "--load-filaments".to_owned(),
        filament.to_owned(),
        input.to_str().unwrap().to_owned(),
    ];
    let native_dir = root.join("native");
    let ares_dir = root.join("ares");
    for dir in [&native_dir, &ares_dir] {
        fs::create_dir_all(dir.join("out")).unwrap();
    }
    let native = stages::run_exact_with_env(
        runner.bin(),
        args.clone(),
        &[],
        stages::Stage::Slice,
        &native_dir,
    )
    .expect_err("Native must reject the preset source");
    assert_eq!(native.kind, stages::FailureKind::Process, "{native}");
    let native = native.captured.unwrap();
    let ares = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args(&args)
        .current_dir(&ares_dir)
        .output()
        .unwrap();
    fs::write(ares_dir.join("stdout"), &ares.stdout).unwrap();
    fs::write(ares_dir.join("stderr"), &ares.stderr).unwrap();
    fs::write(ares_dir.join("exit"), format!("{:?}\n", ares.status.code())).unwrap();
    for stderr in [&native.stderr, &ares.stderr] {
        let stderr = std::str::from_utf8(stderr).unwrap();
        assert!(
            stderr.lines().any(|line| line.ends_with(&diagnostic)),
            "wrong preset source rejection in {root:?}: {stderr:?}"
        );
    }
    for dir in [&native_dir, &ares_dir] {
        assert!(!dir.join("out/plate_1.gcode").exists(), "{dir:?}");
    }
    let native_bytes = fs::read(native_dir.join("out/result.json")).unwrap();
    let report: Value = serde_json::from_slice(&native_bytes).unwrap();
    assert_eq!(native.code, Some(251), "{root:?}");
    assert_eq!(report["return_code"], -5, "{root:?}");
    assert_eq!(report["plate_index"], 0, "{root:?}");
    assert!(
        report["sliced_plates"].as_array().unwrap().is_empty(),
        "{root:?}"
    );
    assert_eq!(
        report["error_string"], "The input preset file is invalid and can not be parsed.",
        "{root:?}"
    );
    assert_eq!(
        ares.status.code(),
        native.code,
        "preset source error exit differs in {root:?}"
    );
    let ares_bytes = fs::read(ares_dir.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_bytes),
        result_comparison_bytes(&native_bytes),
        "config-file error result differs in {root:?}"
    );
}
