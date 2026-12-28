#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Write},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};
use zip::{ZipWriter, write::SimpleFileOptions};

use super::cli_non_bbl_3mf::without_generator_tags;
use crate::{
    artifacts,
    load_settings_cli::banner_normalized,
    runner::{
        OrcaRunner,
        stages::{self, Stage},
    },
};

const CUBE: &[u8] = include_bytes!("../../../../tests/parity/cube10.stl");
const PRESETS: [(&str, &[u8]); 4] = [
    (
        "machine.json",
        include_bytes!("../../../../tests/parity/cli-saved-project-family/machine.json"),
    ),
    (
        "process.json",
        include_bytes!("../../../../tests/parity/cli-saved-project-family/process.json"),
    ),
    (
        "pla.json",
        include_bytes!("../../../../tests/parity/cli-saved-project-family/pla.json"),
    ),
    (
        "petg.json",
        include_bytes!("../../../../tests/parity/cli-saved-project-family/petg.json"),
    ),
];

#[test]
fn saved_cli_bbl_project_composes_retained_filament_slots() {
    compare_saved_project(true);
}

#[test]
fn saved_cli_non_bbl_project_keeps_embedded_filament_slots() {
    compare_saved_project(false);
}

#[test]
fn saved_export_settings_refreshes_retained_filament_from_orca_version_tag() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let ares = stage_installed_ares(root);
    let mut native_control = None;
    for (case, application) in [
        ("application", "OrcaSlicer-2.5.0"),
        ("version-tag", "Generic Writer"),
    ] {
        let input = retained_filament_project(application);
        let work = root.join(case);
        let native = export_settings(runner.bin(), &work.join("native"), &input);
        let actual = export_settings(&ares, &work.join("ares"), &input);
        let projection = ["filament_extruder_variant", "filament_max_volumetric_speed"]
            .map(|key| (key, native[key].clone()));
        assert!(projection[0].1.as_array().unwrap().len() > 1, "{work:?}");
        if let Some(control) = &native_control {
            assert_eq!(control, &projection, "Native Application control: {work:?}");
        } else {
            native_control = Some(projection.clone());
        }
        for (key, expected) in projection {
            assert_eq!(actual[key], expected, "{case}: {key}: {work:?}");
        }
    }
}

fn compare_saved_project(bbl_family: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-saved-project-family-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = export_cube(&root, &runner);
    let project = if bbl_family {
        project
    } else {
        without_generator_tags(&project)
    };
    fs::write(root.join("project.3mf"), project).unwrap();

    let ares = stage_installed_ares(&root);
    let expected = slice(runner.bin(), &root, "native");
    let actual = slice(&ares, &root, "ares");
    let first_difference = expected
        .split(|&byte| byte == b'\n')
        .zip(actual.split(|&byte| byte == b'\n'))
        .position(|(native, ares)| native != ares)
        .map(|index| index + 1);
    assert!(
        actual == expected,
        "whole G-code differs at line {first_difference:?} in {root:?}"
    );
}

fn stage_installed_ares(root: &Path) -> PathBuf {
    let installation = root.join("installation");
    let ares = installation.join("bin/ares");
    fs::create_dir_all(ares.parent().unwrap()).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_ares"), &ares).unwrap();
    symlink(
        crate::runner::repo_root().join("OrcaSlicer/resources"),
        installation.join("resources"),
    )
    .unwrap();
    ares
}

fn export_settings(bin: &Path, work: &Path, input: &[u8]) -> Value {
    let args = ["--export-settings", "settings.json", "input.3mf"];
    fs::create_dir_all(work).unwrap();
    fs::write(work.join("input.3mf"), input).unwrap();
    fs::write(work.join("argv.json"), serde_json::to_vec(&args).unwrap()).unwrap();
    let appdir = crate::orca_job_appdir::job_appdir(work.join("app"));
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(work)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .env("ORCA_JOB_APPDIR", &appdir)
            .args(args),
    );
    fs::write(work.join("stdout"), &output.stdout).unwrap();
    fs::write(work.join("stderr"), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "export settings failed in {work:?}"
    );
    serde_json::from_slice(&fs::read(work.join("settings.json")).unwrap()).unwrap()
}

fn retained_filament_project(application: &str) -> Vec<u8> {
    let model = format!(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
<metadata name="Application">{application}</metadata><metadata name="OrcaSlicer">2.5.0</metadata>
<resources><object id="1" type="model"><mesh>
<vertices><vertex x="0" y="0" z="0"/><vertex x="8" y="0" z="0"/><vertex x="0" y="8" z="0"/><vertex x="0" y="0" z="4"/></vertices>
<triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/></triangles>
</mesh></object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 90 100 0"/></build></model>"#
    );
    let settings = json!({
        "printer_technology": "FFF", "printer_model": "Bambu Lab X1 Carbon",
        "printer_settings_id": "Bambu Lab X1 Carbon 0.4 nozzle",
        "print_settings_id": "0.20mm Standard @BBL X1C",
        "filament_settings_id": ["Bambu PLA Basic @BBL X1C"],
        "nozzle_diameter": ["0.4"], "filament_type": ["PLA"], "filament_colour": ["#DDAA66"],
        "printable_height": "250", "printable_area": ["0x0", "256x0", "256x256", "0x256"],
        "print_compatible_printers": ["Bambu Lab X1 Carbon 0.4 nozzle"],
        "different_settings_to_system": ["layer_height", "", ""], "layer_height": "0.24",
    });
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in [
        ("[Content_Types].xml", br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/><Default Extension="png" ContentType="image/png"/></Types>"#.as_slice()),
        ("_rels/.rels", br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#.as_slice()),
        ("3D/3dmodel.model", model.as_bytes()),
        ("Metadata/project_settings.config", settings.to_string().as_bytes()),
    ] {
        archive.start_file(name, SimpleFileOptions::default()).unwrap();
        archive.write_all(bytes).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

fn export_cube(root: &Path, runner: &OrcaRunner) -> Vec<u8> {
    let export = root.join("export");
    fs::create_dir(&export).unwrap();
    fs::write(export.join("cube.stl"), CUBE).unwrap();
    for (name, preset) in PRESETS {
        fs::write(export.join(name), preset).unwrap();
    }
    stages::run(
        runner.bin(),
        [
            "--debug",
            "0",
            "--export-3mf",
            "cube.3mf",
            "--load-settings",
            "machine.json;process.json",
            "--load-filaments",
            "pla.json;petg.json",
            "cube.stl",
        ]
        .map(str::to_owned),
        Stage::Export,
        &export,
    )
    .unwrap_or_else(|error| panic!("Native export: {error}; {export:?}"));
    fs::read(export.join("cube.3mf")).unwrap()
}

fn slice(bin: &Path, root: &Path, engine: &str) -> Vec<u8> {
    let dir = root.join(engine);
    fs::create_dir_all(dir.join("out")).unwrap();
    let output = crate::runner::native_command::output(
        Command::new(bin)
            .current_dir(&dir)
            .args([
                "--debug",
                "0",
                "--slice",
                "1",
                "--arrange",
                "0",
                "--outputdir",
                "out",
            ])
            .arg(root.join("project.3mf")),
    );
    fs::write(dir.join("stdout"), &output.stdout).unwrap();
    fs::write(dir.join("stderr"), &output.stderr).unwrap();
    assert!(output.status.success(), "slice failed in {dir:?}");
    banner_normalized(&fs::read(dir.join("out/plate_1.gcode")).unwrap())
}
