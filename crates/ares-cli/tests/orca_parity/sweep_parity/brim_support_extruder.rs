//! Brim.cpp:635-665, Print.cpp:3789-3844: support no-brim mask matches
//! `support_filament` against the resolved first-layer `printExtruders`.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn overhang_mesh_bytes() -> Vec<u8> {
    let overhang = fs::read(
        repo_root().join("tests/parity/skirt-support-occupied-input/support-overhang.3mf"),
    )
    .unwrap();
    let mut reader = zip::ZipArchive::new(Cursor::new(overhang)).unwrap();
    let mut bytes = Vec::new();
    reader
        .by_name("3D/Objects/overhang.stl_1.model")
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn patch_entry(name: &str, data: Vec<u8>, overhang_mesh: &[u8], support_filament: &str) -> Vec<u8> {
    if name == "3D/Objects/cube0.stl_1.model" {
        return overhang_mesh.to_vec();
    }
    if name == "3D/3dmodel.model" {
        let xml = String::from_utf8(data).unwrap();
        let xml = xml.replacen(
            "objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 0\"",
            "objectid=\"1\" p:UUID=\"00010000-b206-40ff-9872-83e8017abed1\" transform=\"1 0 0 0 1 0 0 0 1 0 0 7.5\"",
            1,
        );
        return xml
            .replacen(
                "transform=\"1 0 0 0 1 0 0 0 1 128 134 5\"",
                "transform=\"1 0 0 0 1 0 0 0 1 128 134 0\"",
                1,
            )
            .into_bytes();
    }
    if name == "Metadata/project_settings.config" {
        let mut cfg: serde_json::Value = serde_json::from_slice(&data).unwrap();
        cfg.as_object_mut()
            .unwrap()
            .insert("enable_prime_tower".to_owned(), serde_json::json!("0"));
        return serde_json::to_vec_pretty(&cfg).unwrap();
    }
    if name == "Metadata/model_settings.config" {
        let xml = String::from_utf8(data).unwrap();
        let injected = format!(
            "<metadata key=\"extruder\" value=\"1\"/>\n    \
             <metadata key=\"brim_type\" value=\"outer_only\"/>\n    \
             <metadata key=\"brim_width\" value=\"5\"/>\n    \
             <metadata key=\"enable_support\" value=\"1\"/>\n    \
             <metadata key=\"support_type\" value=\"normal(auto)\"/>\n    \
             <metadata key=\"support_filament\" value=\"{support_filament}\"/>"
        );
        let xml = xml.replacen("<metadata key=\"extruder\" value=\"3\"/>", &injected, 1);
        return xml
            .replacen(
                "<metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1\"/>",
                "<metadata key=\"matrix\" value=\"1 0 0 0 0 1 0 0 0 0 1 7.5 0 0 0 1\"/>",
                1,
            )
            .into_bytes();
    }
    data
}

fn patch_project(base: &[u8], overhang_mesh: &[u8], support_filament: &str) -> Vec<u8> {
    let mut reader = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for index in 0..reader.len() {
            let mut file = reader.by_index(index).unwrap();
            let name = file.name().to_owned();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            let data = patch_entry(&name, data, overhang_mesh, support_filament);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            writer.start_file(name, options).unwrap();
            writer.write_all(&data).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

fn check_case(label: &str, support_filament: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("brim-support-extruder-{label}-"));
    let base =
        fs::read(repo_root().join("tests/parity/mixed-filament-runtime/fixed-empty-whole.3mf"))
            .unwrap();
    let project = patch_project(&base, &overhang_mesh_bytes(), support_filament);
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
fn brim_support_extruder_mixed_slot_matches_native() {
    check_case("mixed-slot-3", "3");
}

#[test]
fn brim_support_extruder_physical_slot_control_matches_native() {
    check_case("physical-slot-1", "1");
}

#[test]
fn brim_support_extruder_default_zero_control_matches_native() {
    check_case("default-zero", "0");
}
