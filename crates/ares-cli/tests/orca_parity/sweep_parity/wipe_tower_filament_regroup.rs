//! ToolOrdering.cpp:468-475,2858-3095: inserting `wipe_tower_filament`
//! triggers a second filament-grouping, map-writeback, and reorder pass.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

#[derive(Clone, Copy)]
struct Case {
    wipe_tower_filament: &'static str,
    flush_extruder: &'static str,
    manual_mode: bool,
}

fn patch_entry(name: &str, data: Vec<u8>, case: Case) -> Vec<u8> {
    if name == "Metadata/project_settings.config" {
        let mut cfg: serde_json::Value = serde_json::from_slice(&data).unwrap();
        let obj = cfg.as_object_mut().unwrap();
        obj.insert("enable_prime_tower".to_owned(), serde_json::json!("1"));
        obj.insert(
            "wipe_tower_filament".to_owned(),
            serde_json::json!(case.wipe_tower_filament),
        );
        return serde_json::to_vec_pretty(&cfg).unwrap();
    }
    if name == "Metadata/model_settings.config" {
        let mut xml = String::from_utf8(data).unwrap();
        let needle = format!(
            "<metadata key=\"extruder\" value=\"{}\" />",
            case.flush_extruder
        );
        let replacement =
            format!("{needle}\n    <metadata key=\"flush_into_objects\" value=\"1\" />");
        assert!(xml.contains(&needle), "missing {needle}");
        xml = xml.replacen(&needle, &replacement, 1);
        if case.manual_mode {
            let mode_needle = "<metadata key=\"filament_map_mode\" value=\"Auto For Flush\" />";
            assert!(xml.contains(mode_needle), "missing {mode_needle}");
            xml = xml.replacen(
                mode_needle,
                "<metadata key=\"filament_map_mode\" value=\"Manual\" />",
                1,
            );
        }
        return xml.into_bytes();
    }
    data
}

fn build_project(case: Case) -> Vec<u8> {
    let base = fs::read(
        repo_root()
            .join("tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_three_pla.3mf"),
    )
    .unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let data = patch_entry(&name, data, case);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, case: Case) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("wipe-tower-filament-regroup-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, build_project(case)).unwrap();
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

#[test]
fn auto_flush_wipe_tower_filament1_regroups_matches_native() {
    check_case(
        "auto-flush-wt1",
        Case {
            wipe_tower_filament: "1",
            flush_extruder: "1",
            manual_mode: false,
        },
    );
}

#[test]
fn auto_flush_wipe_tower_filament2_regroups_matches_native() {
    check_case(
        "auto-flush-wt2",
        Case {
            wipe_tower_filament: "2",
            flush_extruder: "2",
            manual_mode: false,
        },
    );
}

#[test]
fn manual_mode_wipe_tower_filament2_regroups_matches_native() {
    check_case(
        "manual-wt2",
        Case {
            wipe_tower_filament: "2",
            flush_extruder: "2",
            manual_mode: true,
        },
    );
}

#[test]
fn auto_flush_no_wipe_tower_filament_control_matches_native() {
    check_case(
        "auto-flush-wt0-control",
        Case {
            wipe_tower_filament: "0",
            flush_extruder: "1",
            manual_mode: false,
        },
    );
}
