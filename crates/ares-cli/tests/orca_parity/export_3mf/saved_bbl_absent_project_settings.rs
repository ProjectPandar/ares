use std::fs;
use std::io::{Cursor, Write};
use std::path::Path;
use std::process::Command;

use super::{archive_members, compare_archive_members};
use crate::{OrcaRunner, runner::repo_root};

#[test]
fn unsliced_saved_bambu_model_config_without_project_settings_matches_native() {
    check_saved_model_config(&[]);
}

#[test]
fn unsliced_saved_bambu_model_config_without_project_settings_repaired_matches_native() {
    check_saved_model_config(&["--repair"]);
}

const MODEL: &str = r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><metadata name="Application">BambuStudio-2.4.0</metadata><resources><object id="1" type="model"><mesh><vertices><vertex x="-5" y="-5" z="-5"/><vertex x="5" y="-5" z="-5"/><vertex x="-5" y="5" z="-5"/><vertex x="-5" y="-5" z="5"/></vertices><triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/></triangles></mesh></object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 60 60 5"/></build></model>"#;
const AREA: &str = r#"{"version":"2.4.0.0","printable_area":["0x0","256x0","256x256","0x256"],"printable_height":"250"}"#;
const PLATE: &str = r#"<config><object id="1"><metadata key="name" value="part"/></object><plate><metadata key="plater_id" value="1"/><model_instance><metadata key="object_id" value="1"/><metadata key="instance_id" value="0"/><metadata key="identify_id" value="1"/></model_instance></plate></config>"#;

/// Native recenters a changed bed only for plates of the file. A `bed_exclude_area` missing
/// from the file differs from its later default (`OrcaSlicer.cpp:187-191,1900,4351,4433,4699`).
#[test]
fn unsliced_saved_projects_move_only_with_plate_data() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let settings = "Metadata/project_settings.config";
    let plate = ("Metadata/model_settings.config", PLATE);
    let exclusion = ["--bed-exclude-area", "0x0,18x0,18x28,0x28"];
    for (name, members, options) in [
        ("no settings", &[][..], &[][..]),
        ("empty settings", &[(settings, "{}")], &[]),
        ("no plate", &[(settings, AREA)], &exclusion),
        ("plate", &[(settings, AREA), plate], &[]),
    ] {
        let dir = runner.work_dir().join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("in.3mf"), project(members)).unwrap();
        let run = |bin: &Path, action: [&str; 2]| {
            let output = crate::runner::native_command::output(
                Command::new(bin)
                    .current_dir(&dir)
                    .env_remove("DISPLAY")
                    .env_remove("WAYLAND_DISPLAY")
                    .args(options)
                    .args(action)
                    .arg("in.3mf"),
            );
            assert!(output.status.success(), "{name} {action:?}: {output:?}");
        };
        let [native, ares] = [
            runner.bin().as_path(),
            Path::new(env!("CARGO_BIN_EXE_ares")),
        ]
        .map(|bin| {
            run(bin, ["--export-3mf", "out.3mf"]);
            run(bin, ["--export-settings", "out.json"]);
            let archive = archive_members(&dir.join("out.3mf"));
            fs::remove_file(dir.join("out.3mf")).unwrap();
            (archive, fs::read_to_string(dir.join("out.json")).unwrap())
        });
        assert!(
            ares.1 == native.1,
            "{name}: exported settings differ in {}",
            dir.display()
        );
        compare_archive_members(&native.0, &ares.0, &dir);
    }
}

fn project(settings: &[(&str, &str)]) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let package = [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel-1" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>"#,
        ),
        ("3D/3dmodel.model", MODEL),
    ];
    for (name, text) in package.iter().chain(settings) {
        let options = zip::write::SimpleFileOptions::default();
        archive.start_file(*name, options).unwrap();
        archive.write_all(text.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

fn check_saved_model_config(flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    const FILE: &str = "bambu-model-config.3mf";
    let dir = runner.work_dir();
    fs::copy(
        repo_root()
            .join("tests/parity/three-mf-geometry-import")
            .join(FILE),
        dir.join(FILE),
    )
    .unwrap();
    let path = dir.join("export.3mf");
    let invoke = |bin: &Path| {
        crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(dir)
                .env_remove("DISPLAY")
                .env_remove("WAYLAND_DISPLAY")
                .args(flags)
                .args(["--export-3mf", "export.3mf", FILE]),
        )
    };
    let native = invoke(runner.bin());
    assert!(
        native.status.success(),
        "Native export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&native.stderr)
    );
    let expected = archive_members(&path);
    fs::remove_file(&path).unwrap();
    let ares = invoke(Path::new(env!("CARGO_BIN_EXE_ares")));
    assert!(
        ares.status.success(),
        "export failed in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&ares.stderr)
    );
    compare_archive_members(&expected, &archive_members(&path), &path);
}
