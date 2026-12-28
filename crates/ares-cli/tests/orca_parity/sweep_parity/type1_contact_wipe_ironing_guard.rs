//! `GCode/WipeTower.hpp:597` and `GCode/WipeTower.cpp:4255-4261,4354-4399`:
//! Type 1 contact wipe layers (`solid_tool_toolchange`) suppress entry line
//! ironing and flat ironing unconditionally (`m_contact_ironing = false`),
//! regardless of `enable_tower_interface_features`.

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use super::{compare_slice, temp_root};
use crate::runner::{OrcaRunner, repo_root};

#[derive(Clone, Copy)]
struct Case {
    enable_tower_interface_features: &'static str,
    prime_tower_flat_ironing: &'static str,
}

fn patch_entry(name: &str, data: Vec<u8>, case: Case) -> Vec<u8> {
    if name != "Metadata/project_settings.config" {
        return data;
    }
    let mut cfg: serde_json::Value = serde_json::from_slice(&data).unwrap();
    let obj = cfg.as_object_mut().unwrap();
    obj.insert(
        "filament_type".to_owned(),
        serde_json::json!(["PLA", "PETG"]),
    );
    obj.insert("prime_tower_skip_points".to_owned(), serde_json::json!("1"));
    obj.insert(
        "enable_tower_interface_features".to_owned(),
        serde_json::json!(case.enable_tower_interface_features),
    );
    obj.insert(
        "prime_tower_flat_ironing".to_owned(),
        serde_json::json!(case.prime_tower_flat_ironing),
    );
    serde_json::to_vec_pretty(&cfg).unwrap()
}

fn build_project(case: Case) -> Vec<u8> {
    let base = fs::read(
        repo_root().join("tests/parity/bbl-type1-tower/support-caps-equal-temp-skip-points.3mf"),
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
    let root = temp_root(&format!("type1-contact-wipe-ironing-{label}-"));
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
    let gcode = fs::read_to_string(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    assert!(
        gcode.contains("; CP_TOOLCHANGE_WIPE CT1 FL0"),
        "expected contact wipe layer in {label}"
    );
}

#[test]
fn contact_wipe_interface_features_disabled_matches_native() {
    check_case(
        "iface-off",
        Case {
            enable_tower_interface_features: "0",
            prime_tower_flat_ironing: "0",
        },
    );
}

#[test]
fn contact_wipe_flat_ironing_interface_features_disabled_matches_native() {
    check_case(
        "flat-iron-iface-off",
        Case {
            enable_tower_interface_features: "0",
            prime_tower_flat_ironing: "1",
        },
    );
}

#[test]
fn contact_wipe_interface_features_enabled_control_matches_native() {
    check_case(
        "iface-on-control",
        Case {
            enable_tower_interface_features: "1",
            prime_tower_flat_ironing: "0",
        },
    );
}
