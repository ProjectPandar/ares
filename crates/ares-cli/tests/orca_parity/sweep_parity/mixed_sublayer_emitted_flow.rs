//! GCode.cpp:9489,9521-9524,10060-10114: mixed-sublayer flow applies to
//! scarf, variable-speed sloped, and Z-contoured emission paths.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn patch_project_settings(base: &[u8], pairs: &[(&str, serde_json::Value)]) -> Vec<u8> {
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
                patch_config(&mut data, pairs);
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

fn patch_config(data: &mut Vec<u8>, pairs: &[(&str, serde_json::Value)]) {
    let mut cfg: serde_json::Value = serde_json::from_slice(data).unwrap();
    let obj = cfg.as_object_mut().unwrap();
    for (key, value) in pairs {
        obj.insert((*key).to_owned(), value.clone());
    }
    *data = serde_json::to_vec_pretty(&cfg).unwrap();
}

fn check_case(label: &str, fixture: &str, pairs: &[(&str, serde_json::Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("mixed-sublayer-flow-{label}-"));
    let base = fs::read(repo_root().join(fixture)).unwrap();
    let input = root.join("input.3mf");
    fs::write(&input, patch_project_settings(&base, pairs)).unwrap();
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
fn scarf_sloped_mixed_sublayer_matches_native() {
    check_case(
        "scarf",
        "tests/parity/mixed-filament-runtime/painted-gradient.3mf",
        &[
            ("seam_slope_type", serde_json::json!("all")),
            ("has_scarf_joint_seam", serde_json::json!("1")),
        ],
    );
}

#[test]
fn variable_overhang_sloped_mixed_sublayer_matches_native() {
    check_case(
        "variable",
        "tests/parity/mixed-overhang-reference-flow/volumetric-cap-lifted.3mf",
        &[
            ("seam_slope_type", serde_json::json!("all")),
            ("has_scarf_joint_seam", serde_json::json!("1")),
        ],
    );
}

#[test]
fn z_contoured_mixed_sublayer_matches_native() {
    check_case(
        "contour",
        "tests/parity/mixed-overhang-reference-flow/volumetric-cap-lifted.3mf",
        &[("zaa_enabled", serde_json::json!("1"))],
    );
}
