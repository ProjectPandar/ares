//! CLI `--downward-settings` ordering, diagnostics and document variants
//! (`OrcaSlicer.cpp:2205-2275,2263,4723-4895`).

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::json;

use super::cli_preset_downward::{STOCK, bad_json, compare_case, compare_settings, flat, profiles};
use crate::runner::{OrcaRunner, repo_root};

#[test]
fn downward_settings_file_order_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_settings(&runner, "bad-miss", |root| {
        vec![bad_json(root), root.join("missing.json")]
    });
    compare_settings(&runner, "miss-bad", |root| {
        let bad = bad_json(root);
        vec![root.join("missing.json"), bad]
    });
    compare_settings(&runner, "nofrom-miss", |root| {
        vec![
            flat(root, "nofrom", json!({"from": null})),
            root.join("missing.json"),
        ]
    });
    compare_settings(&runner, "badvalue-miss", |root| {
        vec![
            flat(root, "badvalue", json!({"printable_height": "abc"})),
            root.join("missing.json"),
        ]
    });
    compare_settings(&runner, "empty-miss", |root| {
        let path = root.join("empty.json");
        fs::write(&path, "").unwrap();
        vec![path, root.join("missing.json")]
    });
    compare_settings(&runner, "type-miss", |root| {
        vec![
            flat(root, "typeq", json!({"type": "printer"})),
            root.join("missing.json"),
        ]
    });
    compare_settings(&runner, "parent-miss", |root| {
        vec![
            flat(root, "inhq", json!({"inherits": "No such parent"})),
            root.join("missing.json"),
        ]
    });
    compare_settings(&runner, "user-miss", |root| {
        vec![
            flat(root, "fromuser", json!({"from": "User"})),
            root.join("missing.json"),
        ]
    });
    let profile = profiles();
    for (label, relative) in [
        ("process-miss", "BBL/process/0.20mm Standard @BBL X1C.json"),
        (
            "filament-miss",
            "BBL/filament/Bambu PLA Basic @BBL X1C.json",
        ),
    ] {
        let profile = profile.join(relative);
        compare_settings(&runner, label, |root| {
            vec![profile, root.join("missing.json")]
        });
    }
}

#[test]
fn downward_settings_resolution_errors_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_settings(&runner, "notype", |root| {
        vec![flat(root, "notype", json!({"type": null}))]
    });
    compare_settings(&runner, "nofrom", |root| {
        vec![flat(root, "nofrom", json!({"from": null}))]
    });
    compare_settings(&runner, "fromx", |root| {
        vec![flat(root, "fromx", json!({"from": "project"}))]
    });
    compare_settings(&runner, "typeq", |root| {
        vec![flat(root, "typeq", json!({"type": "printer"}))]
    });
    compare_settings(&runner, "inhq", |root| {
        vec![flat(root, "inhq", json!({"inherits": "No such parent"}))]
    });
    compare_settings(&runner, "notype-x1c", |root| {
        vec![
            flat(root, "notype", json!({"type": null})),
            profiles().join("BBL/machine/Bambu Lab X1 Carbon 0.4 nozzle.json"),
        ]
    });
    compare_settings(&runner, "fromx-proc", |root| {
        vec![
            flat(root, "fromx", json!({"from": "project"})),
            profiles().join("BBL/process/0.20mm Standard @BBL X1C.json"),
        ]
    });
    compare_settings(&runner, "directory", |root| vec![root.to_owned()]);
}

#[test]
fn downward_settings_nil_height_replaced_enum_and_missing_name_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let head_area = json!(["0x0,250x0,250x250,0x250", "40x0,300x0,300x300,40x300"]);
    for (label, heights) in [
        ("nil-height", json!(["200.9", "nil"])),
        ("all-nil-height", json!(["nil", "nil"])),
    ] {
        compare_settings(&runner, label, |root| {
            vec![flat(
                root,
                label,
                json!({
                    "printable_area": ["0x0", "300x0", "300x300", "0x300"],
                    "printable_height": "300",
                    "extruder_printable_area": head_area,
                    "extruder_printable_height": heights
                }),
            )]
        });
    }
    compare_settings(&runner, "replaced-enum", |root| {
        vec![flat(
            root,
            "subst",
            json!({"printer_structure": "nonsense"}),
        )]
    });
    compare_settings(&runner, "subst-miss", |root| {
        vec![
            flat(root, "subst", json!({"printer_structure": "nonsense"})),
            root.join("missing.json"),
        ]
    });
    compare_settings(&runner, "missing-name", |root| {
        vec![flat(root, "noname", json!({"name": null}))]
    });
}

#[test]
fn downward_settings_missing_or_numeric_printable_height_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_settings(&runner, "number-height", |root| {
        vec![flat(root, "number", json!({"printable_height": 120}))]
    });
    compare_settings(&runner, "no-height", |root| {
        vec![flat(root, "noheight", json!({"printable_height": null}))]
    });
}

#[test]
fn downward_head_area_rounds_bbox_coordinates_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare_case(&runner, "head-rounding", |root| {
        let input = root.join("input.3mf");
        let source = fs::read(repo_root().join(STOCK)).unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
        let mut output = zip::ZipWriter::new(fs::File::create(&input).unwrap());
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            if entry.name() == "3D/3dmodel.model" {
                let mut text = String::new();
                entry.read_to_string(&mut text).unwrap();
                let old = "transform=\"1 0 0 0 1 0 0 0 1 32.5 32 3.79999995\"";
                let new = "transform=\"0.323 0 0 0 0.323 0 0 0 0.323 32.5 32 1.2274\"";
                assert_eq!(text.matches(old).count(), 1);
                output
                    .start_file(entry.name(), zip::write::SimpleFileOptions::default())
                    .unwrap();
                output.write_all(text.replace(old, new).as_bytes()).unwrap();
            } else {
                output.raw_copy_file(entry).unwrap();
            }
        }
        output.finish().unwrap();
        let machine = flat(
            root,
            "hround",
            json!({
                "printable_height": "300",
                "extruder_printable_area": ["0x0,20.6x0,20.6x20.6,0x20.6"],
                "extruder_printable_height": ["100"]
            }),
        );
        (input, vec![machine])
    });
}
