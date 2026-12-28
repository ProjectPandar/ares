//! `--skip-modified-gcodes` and `--load-custom-gcodes` on `--slice N --export-3mf`
//! (`OrcaSlicer.cpp:4102-4134,8383-8405`, `bbs_3mf.cpp:9079-9132`).
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde_json::json;

use super::options_support::{
    ARCHIVE, TWO, X1C, args, compare_case, edit_project_settings, stl_inputs,
};
use crate::runner::{OrcaRunner, repo_root};

const ARCHIVED_ONE: &str = "M117 archived plate1 custom";
const ARCHIVED_TWO: &str = "M117 archived plate2 custom";
const LOADED_CUSTOM: &str = "M117 loaded json custom";
const DIRTY_FILAMENT: &str = "M117 dirty filament start";
const CUSTOM_XML_PATH: &str = "Metadata/custom_gcode_per_layer.xml";

#[test]
fn saved_one_plate_skip_modified_gcodes_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("skip-one");
    fs::create_dir_all(&root).unwrap();
    let dirty_cfg = edit_project_settings(&repo_root().join(X1C), &root.join("cfg.3mf"), |cfg| {
        cfg.insert("filament_start_gcode".into(), json!([DIRTY_FILAMENT]));
        cfg.insert(
            "different_settings_to_system".into(),
            json!(["", "filament_density;filament_start_gcode", ""]),
        );
    });
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<custom_gcodes_per_layer>\n\
         <plate>\n<plate_info id=\"1\"/>\n\
         <layer top_z=\"0.6\" type=\"1\" extruder=\"1\" color=\"\" extra=\"Pause\"/>\n\
         <layer top_z=\"1\" type=\"4\" extruder=\"1\" color=\"\" extra=\"{ARCHIVED_ONE}\"/>\n\
         <mode value=\"SingleExtruder\"/>\n</plate>\n</custom_gcodes_per_layer>"
    );
    let input = add_custom_xml(&dirty_cfg, &root.join("dirty.3mf"), &xml);
    for (label, selector, uptodate) in [
        ("s0", "0", false),
        ("s1", "1", false),
        ("s0-up", "0", true),
        ("s1-up", "1", true),
    ] {
        let case = root.join(label);
        let mut extra = vec!["--skip-modified-gcodes", "--export-3mf", ARCHIVE];
        if uptodate {
            extra.insert(0, "--uptodate");
        }
        compare_case(
            &runner,
            &case,
            &args(
                &["--debug", "0", "--slice", selector, "--outputdir", "out"],
                &extra,
                &input,
            ),
            (0, &[1], true),
        );
        let gcode = fs::read_to_string(case.join("ares/cwd/out/plate_1.gcode")).unwrap();
        assert!(
            !gcode.contains(ARCHIVED_ONE),
            "{label} kept archived custom"
        );
        assert!(
            !gcode.contains(DIRTY_FILAMENT),
            "{label} kept dirty filament"
        );
        let xml_out = read_zip_member(&case.join("ares/cwd/out").join(ARCHIVE), CUSTOM_XML_PATH);
        assert!(xml_out.contains("type=\"1\""), "{label} lost pause in xml");
        assert!(
            !xml_out.contains(ARCHIVED_ONE),
            "{label} kept custom in xml"
        );
    }
}

#[test]
fn saved_two_plates_skip_modified_gcodes_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("skip-two");
    fs::create_dir_all(&root).unwrap();
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<custom_gcodes_per_layer>\n\
         <plate>\n<plate_info id=\"1\"/>\n\
         <layer top_z=\"0.6\" type=\"1\" extruder=\"1\" color=\"\" extra=\"Pause\"/>\n\
         <layer top_z=\"1\" type=\"4\" extruder=\"1\" color=\"\" extra=\"{ARCHIVED_ONE}\"/>\n\
         <mode value=\"SingleExtruder\"/>\n</plate>\n\
         <plate>\n<plate_info id=\"2\"/>\n\
         <layer top_z=\"0.6\" type=\"1\" extruder=\"1\" color=\"\" extra=\"Pause\"/>\n\
         <layer top_z=\"1\" type=\"4\" extruder=\"1\" color=\"\" extra=\"{ARCHIVED_TWO}\"/>\n\
         <mode value=\"SingleExtruder\"/>\n</plate>\n</custom_gcodes_per_layer>"
    );
    let input = add_custom_xml(&repo_root().join(TWO), &root.join("two.3mf"), &xml);
    for (selector, plates) in [("0", &[1, 2][..]), ("1", &[1][..]), ("2", &[2][..])] {
        let case = root.join(format!("s{selector}"));
        compare_case(
            &runner,
            &case,
            &args(
                &["--debug", "0", "--slice", selector, "--outputdir", "out"],
                &["--skip-modified-gcodes", "--export-3mf", ARCHIVE],
                &input,
            ),
            (0, plates, true),
        );
        for plate in plates {
            let gcode =
                fs::read_to_string(case.join(format!("ares/cwd/out/plate_{plate}.gcode"))).unwrap();
            assert!(
                !gcode.contains(ARCHIVED_ONE),
                "s{selector} p{plate} kept p1"
            );
            assert!(
                !gcode.contains(ARCHIVED_TWO),
                "s{selector} p{plate} kept p2"
            );
        }
        let xml_out = read_zip_member(&case.join("ares/cwd/out").join(ARCHIVE), CUSTOM_XML_PATH);
        assert!(
            xml_out.contains("type=\"1\""),
            "s{selector} lost pause in xml"
        );
        assert!(
            !xml_out.contains(ARCHIVED_ONE),
            "s{selector} kept p1 in xml"
        );
        assert!(
            !xml_out.contains(ARCHIVED_TWO),
            "s{selector} kept p2 in xml"
        );
    }
}

#[test]
fn saved_one_and_two_plates_load_custom_gcodes_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("load-saved");
    fs::create_dir_all(&root).unwrap();
    let events = write_events_json(&root);
    let bad = root.join("bad.json");
    fs::write(&bad, b"").unwrap();
    let missing = root.join("missing.json");

    let one = repo_root().join(X1C);
    for (label, selector, skip) in [
        ("one-s0", "0", false),
        ("one-s1", "1", false),
        ("one-s1-skip", "1", true),
    ] {
        let case = root.join(label);
        let mut extra = vec![
            "--load-custom-gcodes",
            events.to_str().unwrap(),
            "--export-3mf",
            ARCHIVE,
        ];
        if skip {
            extra.push("--skip-modified-gcodes");
        }
        compare_case(
            &runner,
            &case,
            &args(
                &["--debug", "0", "--slice", selector, "--outputdir", "out"],
                &extra,
                &one,
            ),
            (0, &[1], true),
        );
        let gcode = fs::read_to_string(case.join("ares/cwd/out/plate_1.gcode")).unwrap();
        let xml_out = read_zip_member(&case.join("ares/cwd/out").join(ARCHIVE), CUSTOM_XML_PATH);
        assert!(xml_out.contains("plate_info id=\"1\""), "{label} xml id");
        assert!(xml_out.contains("type=\"1\""), "{label} xml pause");
        assert_eq!(gcode.contains(LOADED_CUSTOM), !skip, "{label} gcode custom");
        assert_eq!(xml_out.contains(LOADED_CUSTOM), !skip, "{label} xml custom");
    }

    for (label, path, exit) in [("one-missing", &missing, 253), ("one-bad", &bad, 251)] {
        let report = compare_case(
            &runner,
            &root.join(label),
            &args(
                &["--debug", "0", "--slice", "1", "--outputdir", "out"],
                &[
                    "--load-custom-gcodes",
                    path.to_str().unwrap(),
                    "--export-3mf",
                    ARCHIVE,
                ],
                &one,
            ),
            (exit, &[], false),
        );
        assert!(
            report.get("upward_compatible_machine").is_none(),
            "{label} leaked upward_compatible_machine"
        );
    }

    let two = repo_root().join(TWO);
    for (label, selector, plates, expected_plate_id, skip) in [
        ("two-s0", "0", &[1, 2][..], 1, false),
        ("two-s1", "1", &[1][..], 1, false),
        ("two-s2", "2", &[2][..], 2, false),
        ("two-s2-skip", "2", &[2][..], 2, true),
    ] {
        let case = root.join(label);
        let mut extra = vec![
            "--load-custom-gcodes",
            events.to_str().unwrap(),
            "--export-3mf",
            ARCHIVE,
        ];
        if skip {
            extra.push("--skip-modified-gcodes");
        }
        compare_case(
            &runner,
            &case,
            &args(
                &["--debug", "0", "--slice", selector, "--outputdir", "out"],
                &extra,
                &two,
            ),
            (0, plates, true),
        );
        let gcode =
            fs::read_to_string(case.join(format!("ares/cwd/out/plate_{expected_plate_id}.gcode")))
                .unwrap();
        let xml_out = read_zip_member(&case.join("ares/cwd/out").join(ARCHIVE), CUSTOM_XML_PATH);
        assert!(
            xml_out.contains(&format!("plate_info id=\"{expected_plate_id}\"")),
            "{label} xml plate id"
        );
        assert!(xml_out.contains("type=\"1\""), "{label} xml pause");
        assert_eq!(gcode.contains(LOADED_CUSTOM), !skip, "{label} gcode custom");
        assert_eq!(xml_out.contains(LOADED_CUSTOM), !skip, "{label} xml custom");
    }
}

#[test]
fn direct_stl_load_custom_and_skip_modified_gcodes_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("load-stl");
    fs::create_dir_all(&root).unwrap();
    let (settings, filament, stl) = stl_inputs();
    let presets = [
        "--load-settings",
        settings.as_str(),
        "--load-filaments",
        filament.as_str(),
    ];
    let events = write_events_json(&root);
    let bad = root.join("bad.json");
    fs::write(&bad, b"").unwrap();
    let missing = root.join("missing.json");

    for (selector, plates) in [("0", &[1][..]), ("1", &[1][..]), ("2", &[][..])] {
        for skip in [false, true] {
            let label = if skip {
                format!("s{selector}-skip")
            } else {
                format!("s{selector}")
            };
            let case = root.join(&label);
            let mut extra = presets.to_vec();
            extra.extend([
                "--load-custom-gcodes",
                events.to_str().unwrap(),
                "--export-3mf",
                ARCHIVE,
            ]);
            if skip {
                extra.push("--skip-modified-gcodes");
            }
            compare_case(
                &runner,
                &case,
                &args(
                    &["--debug", "0", "--slice", selector, "--outputdir", "out"],
                    &extra,
                    &stl,
                ),
                (0, plates, true),
            );
            let xml_out =
                read_zip_member(&case.join("ares/cwd/out").join(ARCHIVE), CUSTOM_XML_PATH);
            assert!(xml_out.contains("plate_info id=\"1\""), "{label} xml id");
            assert!(xml_out.contains("type=\"1\""), "{label} xml pause");
            assert_eq!(xml_out.contains(LOADED_CUSTOM), !skip, "{label} xml custom");
            if !plates.is_empty() {
                let gcode = fs::read_to_string(case.join("ares/cwd/out/plate_1.gcode")).unwrap();
                assert_eq!(gcode.contains(LOADED_CUSTOM), !skip, "{label} gcode custom");
            }
        }
    }

    for (label, path, exit) in [("missing", &missing, 253), ("bad", &bad, 251)] {
        let mut extra = presets.to_vec();
        extra.extend([
            "--load-custom-gcodes",
            path.to_str().unwrap(),
            "--export-3mf",
            ARCHIVE,
        ]);
        compare_case(
            &runner,
            &root.join(label),
            &args(
                &["--debug", "0", "--slice", "1", "--outputdir", "out"],
                &extra,
                &stl,
            ),
            (exit, &[], false),
        );
    }
}

fn write_events_json(root: &Path) -> PathBuf {
    let path = root.join("events.json");
    let body = json!({
        "mode": "SingleExtruder",
        "gcodes": [
            {"type": "PausePrint", "print_z": 0.6, "color": "", "extruder": 1, "extra": "Pause"},
            {"type": "Custom", "print_z": 1.0, "color": "", "extruder": 1, "extra": LOADED_CUSTOM}
        ]
    });
    fs::write(&path, serde_json::to_vec(&body).unwrap()).unwrap();
    path
}

fn add_custom_xml(source: &Path, dest: &Path, xml: &str) -> PathBuf {
    let raw = fs::read(source).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(&raw)).unwrap();
    let mut writer = zip::ZipWriter::new(fs::File::create(dest).unwrap());
    for index in 0..archive.len() {
        let member = archive.by_index(index).unwrap();
        if member.name() != CUSTOM_XML_PATH {
            writer.raw_copy_file(member).unwrap();
        }
    }
    writer
        .start_file(CUSTOM_XML_PATH, zip::write::SimpleFileOptions::default())
        .unwrap();
    writer.write_all(xml.as_bytes()).unwrap();
    writer.finish().unwrap();
    dest.to_owned()
}

fn read_zip_member(path: &Path, member: &str) -> String {
    let raw = fs::read(path).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(&raw)).unwrap();
    let mut entry = archive.by_name(member).unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    text
}
