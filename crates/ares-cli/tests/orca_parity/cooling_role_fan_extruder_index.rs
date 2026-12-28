//! Extruder-indexed `CoolingBuffer` role fan speeds (`ironing_fan_speed` and
//! `support_material_interface_fan_speed`): `GCode.cpp:2184, 9936-9968` gates
//! marker emission with `FILAMENT_CONFIG` (`config_index`), while
//! `CoolingBuffer.cpp:766, 783, 845-846, 860-861, 945-965, 1086-1091` resolves
//! role control and PWM speed with `EXTRUDER_CONFIG` (`m_current_extruder`).

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{OrcaRunner, golden, runner::stages};

const BASE_TWO_FILAMENT: &[u8] =
    include_bytes!("../../../../tests/parity/startup-fan-initial-tool/aux-on-both-open.3mf");

const OVERLAY_ORIGIN_COMPONENT: &str = r#"<component p:path="/3D/Objects/overlay-box.stl_2.model" objectid="2" p:UUID="00020000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 0 0 0"/>"#;
const OVERLAY_CANTILEVER_COMPONENT: &str = r#"<component p:path="/3D/Objects/overlay-box.stl_2.model" objectid="2" p:UUID="00020000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 15 0 4"/>"#;

fn patch_archive(input: &[u8], cantilever: bool, change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    let mut change = Some(change);
    let mut patched_config = false;
    let mut patched_model = !cantilever;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            (change.take().unwrap())(&mut config);
            bytes = serde_json::to_vec(&config).unwrap();
            patched_config = true;
        } else if cantilever && name == "3D/3dmodel.model" {
            let xml = String::from_utf8(bytes).unwrap();
            assert!(
                xml.contains(OVERLAY_ORIGIN_COMPONENT),
                "expected overlay component in 3D/3dmodel.model"
            );
            bytes = xml
                .replacen(OVERLAY_ORIGIN_COMPONENT, OVERLAY_CANTILEVER_COMPONENT, 1)
                .into_bytes();
            patched_model = true;
        }
        output
            .start_file(
                name,
                SimpleFileOptions::default().compression_method(entry.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    assert!(patched_config, "Metadata/project_settings.config not found");
    assert!(patched_model, "3D/3dmodel.model not found");
    output.finish().unwrap().into_inner()
}

fn check_case(
    label: &str,
    cantilever: bool,
    patch: impl FnOnce(&mut serde_json::Map<String, Value>),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = patch_archive(BASE_TWO_FILAMENT, cantilever, |config| {
        patch(config.as_object_mut().unwrap());
    });

    let root = tempfile::Builder::new()
        .prefix(&format!("cooling-role-fan-extruder-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let directory = root.join("case");
    let native_dir = directory.join("native");
    fs::create_dir_all(&native_dir).unwrap();
    let input_path = directory.join("input.3mf");
    fs::write(&input_path, &input).unwrap();

    stages::run(
        runner.bin(),
        vec![
            "--slice".into(),
            "0".into(),
            "--outputdir".into(),
            native_dir.to_str().unwrap().into(),
            input_path.to_str().unwrap().into(),
        ],
        stages::Stage::Slice,
        &directory,
    )
    .unwrap();
    let result: Value =
        serde_json::from_slice(&fs::read(native_dir.join("result.json")).unwrap()).unwrap();
    assert_eq!(result["return_code"], 0, "Native {label} failed: {result}");
    let native = fs::read(native_dir.join("plate_1.gcode")).unwrap();

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let api = runtime
        .block_on(crate::runner::application::slice_project_plate_validated(
            &input,
            ares_core::GenerationMetadata::deterministic(2026, 12, 26, 0, 0, 0),
            None,
            &ares_core::ConfigOverrides::default(),
            ares_core::SlicerContext::new(0),
        ))
        .unwrap_or_else(|error| panic!("Ares API {label}: {error:?}"));
    let cli_path = directory.join("ares.cli.gcode");
    let cli = crate::runner::application::cli_command()
        .args(["slice", "-o"])
        .arg(&cli_path)
        .arg(&input_path)
        .output()
        .unwrap();
    assert!(cli.status.success(), "Ares CLI {label}: {cli:?}");
    let cli_bytes = fs::read(&cli_path).unwrap();

    golden::compare_ordered_bytes_generator_only(&native, &api)
        .unwrap_or_else(|error| panic!("Ares API strict {label}: {error}"));
    golden::compare_ordered_bytes_generator_only(&native, &cli_bytes)
        .unwrap_or_else(|error| panic!("Ares CLI strict {label}: {error}"));
    assert_eq!(api, cli_bytes, "Ares API/CLI mismatch {label}");
}

fn patch_ironing(map: &mut serde_json::Map<String, Value>, speeds: [&str; 2]) {
    map.insert("filament_self_index".into(), json!(["2", "1"]));
    map.insert("ironing_type".into(), json!("top"));
    map.insert("ironing_fan_speed".into(), json!(speeds));
}

fn patch_support_interface(map: &mut serde_json::Map<String, Value>, speeds: [&str; 2]) {
    map.insert("filament_self_index".into(), json!(["2", "1"]));
    map.insert("enable_support".into(), json!("1"));
    map.insert("support_type".into(), json!("normal(auto)"));
    map.insert("support_interface_top_layers".into(), json!("2"));
    map.insert("support_interface_filament".into(), json!("2"));
    map.insert("support_material_interface_fan_speed".into(), json!(speeds));
}

#[test]
fn ironing_fan_reordered_self_index_all_positive() {
    check_case("ironing-all-pos", false, |map| {
        patch_ironing(map, ["30", "60"]);
    });
}

#[test]
fn ironing_fan_reordered_self_index_cfg_pos_log_neg() {
    check_case("ironing-cfg-pos-log-neg", false, |map| {
        patch_ironing(map, ["30", "-1"]);
    });
}

#[test]
fn ironing_fan_reordered_self_index_cfg_neg_log_pos_control() {
    check_case("ironing-cfg-neg-log-pos", false, |map| {
        patch_ironing(map, ["-1", "60"]);
    });
}

#[test]
fn support_interface_fan_reordered_self_index_all_positive() {
    check_case("supp-iface-all-pos", true, |map| {
        patch_support_interface(map, ["25", "55"]);
    });
}

#[test]
fn support_interface_fan_reordered_self_index_cfg_pos_log_neg() {
    check_case("supp-iface-cfg-pos-log-neg", true, |map| {
        patch_support_interface(map, ["25", "-1"]);
    });
}

#[test]
fn support_interface_fan_reordered_self_index_cfg_neg_log_pos_control() {
    check_case("supp-iface-cfg-neg-log-pos", true, |map| {
        patch_support_interface(map, ["-1", "55"]);
    });
}
