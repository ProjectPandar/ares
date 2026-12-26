//! GCode.cpp:4753-4780,4806,5220-5238: Type 2 wipe tower priming writes
//! directly before process_layers(), outside the FanMover filter window.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_config(data: &[u8], overrides: &[(&str, &str)]) -> Vec<u8> {
    let mut config: serde_json::Value = serde_json::from_slice(data).unwrap();
    let map = config.as_object_mut().unwrap();
    for &(key, value) in overrides {
        map.insert(key.to_owned(), serde_json::Value::String(value.to_owned()));
    }
    serde_json::to_vec_pretty(&config).unwrap()
}

fn patch_project_settings(base: &[u8], overrides: &[(&str, &str)]) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut file = reader.by_index(index).unwrap();
        let name = file.name().to_owned();
        let mut data = Vec::new();
        file.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            data = patch_config(&data, overrides);
        }
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.start_file(name, options).unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn check_case(label: &str, fixture: &str, overrides: &[(&str, &str)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("type2-priming-fan-mover-{label}-"));
    let base = fs::read(repo_root().join(fixture)).unwrap();
    let project = patch_project_settings(&base, overrides);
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
fn type2_priming_j1_with_fan_speedup_matches_native() {
    check_case(
        "j1-priming",
        "tests/parity/type2-tower-entry-z/j1-two-tools.3mf",
        &[("single_extruder_multi_material_priming", "1")],
    );
}

#[test]
fn type2_priming_semm_with_fan_speedup_matches_native() {
    check_case(
        "semm-speedup",
        "tests/parity/semm-ramming/R1.3mf",
        &[
            ("single_extruder_multi_material_priming", "1"),
            ("fan_speedup_time", "0.5"),
        ],
    );
}

#[test]
fn type2_priming_semm_with_fan_kickstart_matches_native() {
    check_case(
        "semm-kickstart",
        "tests/parity/semm-ramming/R1.3mf",
        &[
            ("single_extruder_multi_material_priming", "1"),
            ("fan_kickstart", "0.5"),
        ],
    );
}

#[test]
fn type2_no_priming_semm_with_fan_speedup_control_matches_native() {
    check_case(
        "semm-no-priming-control",
        "tests/parity/semm-ramming/R1.3mf",
        &[
            ("single_extruder_multi_material_priming", "0"),
            ("fan_speedup_time", "0.5"),
        ],
    );
}
