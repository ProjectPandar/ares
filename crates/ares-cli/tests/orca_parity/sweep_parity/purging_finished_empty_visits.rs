//! GCode.cpp:7598-7602: emit `; PURGING FINISHED\n` at the start of the
//! normal pass even when the current tool has zero `instance_visits`.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_entry(name: &str, data: Vec<u8>, flush_obj3: bool) -> Vec<u8> {
    if name == "Metadata/project_settings.config" {
        let mut cfg: serde_json::Value = serde_json::from_slice(&data).unwrap();
        let obj = cfg.as_object_mut().unwrap();
        obj.insert("enable_prime_tower".to_owned(), serde_json::json!("1"));
        obj.insert("wipe_tower_filament".to_owned(), serde_json::json!("3"));
        return serde_json::to_vec_pretty(&cfg).unwrap();
    }
    if name == "Metadata/model_settings.config" && flush_obj3 {
        let xml = String::from_utf8(data).unwrap();
        return xml
            .replacen(
                "<metadata key=\"extruder\" value=\"1\"/>",
                "<metadata key=\"extruder\" value=\"1\"/>\n    <metadata key=\"flush_into_infill\" value=\"1\"/>",
                1,
            )
            .into_bytes();
    }
    data
}

fn build_project(flush_obj3: bool) -> Vec<u8> {
    let base = fs::read(
        repo_root().join("tests/parity/by-object-first-layer-order/pool-flip-by-layer.3mf"),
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
            let data = patch_entry(&name, data, flush_obj3);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, flush_obj3: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("purging-finished-empty-visits-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, build_project(flush_obj3)).unwrap();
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
fn purging_finished_zero_visit_tower_tool_matches_native() {
    check_case("zero-visit-tower-tool", true);
}

#[test]
fn purging_finished_without_wiping_control_matches_native() {
    check_case("no-wiping-control", false);
}
