#![cfg(unix)]
//! `OrcaSlicer.cpp:3374-3395`: the default replaces machine and unnamed-project values;
//! `:1865` reads the printer name only from projects of the Bambu family.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    os::unix::fs::symlink,
};

use crate::{OrcaRunner, case_support::cli_no_check::gcode, runner::repo_root};

use super::{Case, compare_header, joined};

const CUBE: &str = "tests/parity/cube10.stl";
const PROJECT: &str = "tests/parity/3mf-import-attribute-defaults/control.3mf";

#[test]
fn default_bed_type_replaces_machine_and_unnamed_project_plate() {
    if OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let profiles = repo_root().join("OrcaSlicer/resources/profiles");
    let process = profiles.join("BBL/process/0.20mm Standard @BBL X1C.json");
    let filament = profiles.join("BBL/filament/Bambu PLA Basic @BBL X1C.json");
    let mut complete =
        super::bed_bundle::flatten_machine(&profiles, "Bambu Lab X1 Carbon 0.4 nozzle");
    complete["curr_bed_type"] = serde_json::json!("Engineering Plate");
    for (label, machine_json, expected) in [
        ("machine-file", Some(complete), None),
        ("project-no-printer-name", None, Some("Cool Plate")),
        ("project-of-another-program", None, Some("Cool Plate")),
    ] {
        let case = Case::new("bed-order");
        let input = match label {
            "machine-file" => repo_root().join(CUBE),
            _ => rewrite_project(&case.root, label == "project-of-another-program"),
        };
        let system = case.root.join("datadir/system");
        fs::create_dir_all(&system).unwrap();
        for vendor in ["BBL", "OrcaFilamentLibrary"] {
            symlink(profiles.join(vendor), system.join(vendor)).unwrap();
            symlink(
                profiles.join(format!("{vendor}.json")),
                system.join(format!("{vendor}.json")),
            )
            .unwrap();
        }
        let machine = match machine_json {
            Some(json) => case.write_json("machine.json", &json),
            None => profiles.join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json"),
        };
        let argv: Vec<OsString> = vec![
            "--datadir".into(),
            case.root.join("datadir").into_os_string(),
            "--load-settings".into(),
            joined(&[machine, process.clone()]),
            "--load-filaments".into(),
            filament.clone().into_os_string(),
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            input.into_os_string(),
        ];
        let (native_cwd, ares_cwd) = case.compare(&argv, true);
        let native = gcode(&native_cwd);
        compare_header(&native, &gcode(&ares_cwd), "curr_bed_type", &case.root);
        if let Some(expected) = expected {
            assert!(
                String::from_utf8_lossy(&native)
                    .contains(&format!("; curr_bed_type = {expected}\n")),
                "{label}: {:?}",
                case.root
            );
        }
    }
}

fn rewrite_project(root: &std::path::Path, another_program: bool) -> std::path::PathBuf {
    let input = fs::read(repo_root().join(PROJECT)).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if member.name() == "Metadata/project_settings.config" {
            let mut value: serde_json::Value = serde_json::from_slice(&data).unwrap();
            if !another_program {
                value.as_object_mut().unwrap().remove("printer_settings_id");
            }
            value["curr_bed_type"] = serde_json::json!("Engineering Plate");
            data = serde_json::to_vec(&value).unwrap();
        } else if another_program && member.name() == "3D/3dmodel.model" {
            let mut model = String::from_utf8(data).unwrap();
            for (family, other) in [
                (">BambuStudio-", ">AnotherProgram-"),
                ("name=\"OrcaSlicer\"", "name=\"AnotherProgram\""),
            ] {
                assert_eq!(model.matches(family).count(), 1);
                model = model.replace(family, other);
            }
            data = model.into_bytes();
        }
        output
            .start_file(member.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&data).unwrap();
    }
    let path = root.join("project.3mf");
    fs::write(&path, output.finish().unwrap().into_inner()).unwrap();
    path
}
