//! Print.cpp:1667,5211-5234: estimated prime-tower validation expands mixed
//! filament slots via `filament_is_mixed` and `filament_mixed_components`.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_settings(data: &[u8], wipe_tower_y: &str, mixed: bool) -> Vec<u8> {
    let mut cfg: serde_json::Value = serde_json::from_slice(data).unwrap();
    let obj = cfg.as_object_mut().unwrap();
    obj.insert("wipe_tower_y".to_owned(), serde_json::json!([wipe_tower_y]));
    if !mixed {
        obj.insert(
            "filament_is_mixed".to_owned(),
            serde_json::json!(["0", "0", "0"]),
        );
        obj.insert(
            "filament_mixed_components".to_owned(),
            serde_json::json!(["", "", ""]),
        );
        obj.insert(
            "filament_mixed_sublayer_ratios".to_owned(),
            serde_json::json!(["", "", ""]),
        );
    }
    serde_json::to_vec_pretty(&cfg).unwrap()
}

fn patch_project(base: &[u8], wipe_tower_y: &str, mixed: bool) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if name == "Metadata/project_settings.config" {
                data = patch_settings(&data, wipe_tower_y, mixed);
            } else if name == "Metadata/model_settings.config" {
                let xml = String::from_utf8(data).unwrap();
                let injected = "<object id=\"2\">\n    <metadata key=\"enable_support\" value=\"1\"/>\n    <metadata key=\"support_filament\" value=\"1\"/>\n    <metadata key=\"support_interface_filament\" value=\"2\"/>";
                data = xml.replacen("<object id=\"2\">", injected, 1).into_bytes();
            }
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, wipe_tower_y: &str, mixed: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("estimated-tower-mixed-{label}-"));
    let base =
        fs::read(repo_root().join("tests/parity/mixed-filament-runtime/fixed-split-tower.3mf"))
            .unwrap();
    let project = patch_project(&base, wipe_tower_y, mixed);
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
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
fn estimated_tower_mixed_slot_expansion_near_bed_edge_matches_native() {
    check_case("mixed-edge", "225", true);
}

#[test]
fn estimated_tower_ordinary_three_slots_near_bed_edge_matches_native() {
    check_case("ordinary-edge", "225", false);
}
