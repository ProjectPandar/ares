use std::{
    ffi::OsString,
    fs,
    io::{Read, Write},
    path::Path,
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{compare_slice, temp_root};
use crate::{
    case_support::{cli_no_check::run, direct_stl_slice::square_stl},
    runner::{OrcaRunner, repo_root},
};

fn build_timelapse_project(
    runner: &OrcaRunner,
    root: &Path,
    [machine, process, filament]: [&str; 3],
    overrides: &[(&str, Value)],
) -> std::path::PathBuf {
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let stl = root.join("block.stl");
    fs::write(&stl, square_stl([0.0, 0.0], 10.0, 2.0)).unwrap();
    let settings = format!(
        "{};{}",
        profiles.join(machine).display(),
        profiles.join(process).display()
    );
    let export = [
        "--debug".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--arrange".into(),
        "1".into(),
        "--load-settings".into(),
        settings.into(),
        "--load-filaments".into(),
        profiles.join(filament).into_os_string(),
        "--export-3mf".into(),
        "base.3mf".into(),
        stl.into_os_string(),
    ];
    let output = run(runner.bin(), root, "export", &export);
    assert!(output.status.success(), "{root:?}");
    let dst = root.join("project.3mf");
    let src_file = fs::File::open(root.join("export/cwd/out/base.3mf")).unwrap();
    let mut archive = ZipArchive::new(src_file).unwrap();
    let mut writer = ZipWriter::new(fs::File::create(&dst).unwrap());
    for idx in 0..archive.len() {
        let mut entry = archive.by_index(idx).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in overrides {
                config[*key] = value.clone();
            }
            bytes = serde_json::to_vec_pretty(&config).unwrap();
        }
        writer
            .start_file(&name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap();
    dst
}

#[test]
fn qidi_q1_pro_smooth_timelapse_keeps_prepare_stage_across_prime_tower() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-role-tag-qidi-q1-");
    let project = build_timelapse_project(
        &runner,
        &root,
        [
            "Qidi/machine/Qidi Q1 Pro 0.4 nozzle.json",
            "Qidi/process/0.20mm Standard @Qidi Q1 Pro.json",
            "Qidi/filament/Generic PLA @Qidi Q1 Pro 0.4 nozzle.json",
        ],
        &[("timelapse_type", json!("1"))],
    );
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        project.into_os_string(),
    ]
    .map(OsString::from);
    let (native, _) = compare_slice(&runner, &root, &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let gcode = fs::read_to_string(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    assert!(gcode.contains(";TYPE:Custom\n"), "{root:?}");
    assert!(gcode.contains("; FEATURE: Prime tower\n"), "{root:?}");
    assert!(
        gcode.contains("; estimated first layer printing time (normal mode) = "),
        "{root:?}"
    );
}

#[test]
fn qidi_plus4_smooth_timelapse_keeps_prepare_stage_across_prime_tower() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-role-tag-qidi-plus4-");
    let project = build_timelapse_project(
        &runner,
        &root,
        [
            "Qidi/machine/Qidi X-Plus 4 0.4 nozzle.json",
            "Qidi/process/0.20mm Standard @Qidi XPlus4.json",
            "Qidi/filament/Generic PLA @Qidi X-Plus 4 0.4 nozzle.json",
        ],
        &[("timelapse_type", json!("1"))],
    );
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        project.into_os_string(),
    ]
    .map(OsString::from);
    let (native, _) = compare_slice(&runner, &root, &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let gcode = fs::read_to_string(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    assert!(gcode.contains(";TYPE:Custom\n"), "{root:?}");
    assert!(gcode.contains("; FEATURE: Prime tower\n"), "{root:?}");
}

#[test]
fn bbl_a1_smooth_timelapse_exits_prepare_stage_at_prime_tower() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("sweep-role-tag-bbl-a1-");
    let project = build_timelapse_project(
        &runner,
        &root,
        [
            "BBL/machine/Bambu Lab A1 0.4 nozzle.json",
            "BBL/process/0.20mm Standard @BBL A1.json",
            "BBL/filament/Bambu PLA Basic @BBL A1.json",
        ],
        &[
            ("timelapse_type", json!("1")),
            ("curr_bed_type", json!("Textured PEI Plate")),
        ],
    );
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        project.into_os_string(),
    ]
    .map(OsString::from);
    let (native, _) = compare_slice(&runner, &root, &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let gcode = fs::read_to_string(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    assert!(gcode.contains("; FEATURE: Custom\n"), "{root:?}");
    assert!(gcode.contains("; FEATURE: Prime tower\n"), "{root:?}");
    assert!(gcode.contains("; model printing time: "), "{root:?}");
}
