//! Region-scoped motion options read through the retained `m_config`
//! (`GCode.cpp:6136,6163,9022-9031,9554-9556`): filament ironing speed
//! and the support small-perimeter overrides.

use super::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive};
use serde_json::Value;
use std::io::{Cursor, Read, Write};

const IRONING: &[u8] =
    include_bytes!("../../../../../tests/parity/ironing-equivalent-span/equal-angle-target.3mf");
const IRONING_MODIFIER: &[u8] =
    include_bytes!("../../../../../tests/parity/zaa-modifier-ironing-admission/mixed.3mf");
const IRONING_TWO: &[u8] =
    include_bytes!("../../../../../tests/parity/bridge-fan-requests/x1c-two-filaments.3mf");
const SUPPORT: &[u8] =
    include_bytes!("../../../../../tests/parity/gated-role-flow/support-unit.3mf");

fn insert_metadata(xml: &str, marker: &str, key: &str, value: &str) -> String {
    let start = xml.find(marker).unwrap();
    let end = xml[start..].find('>').unwrap() + start + 1;
    format!(
        "{}<metadata key=\"{key}\" value=\"{value}\"/>{}",
        &xml[..end],
        &xml[end..]
    )
}

fn object_override(project: &[u8], oid: &str, key: &str, value: &str) -> Vec<u8> {
    let marker = format!("<object id=\"{oid}\"");
    rewrite_archive(project, |name, text| {
        (name == "Metadata/model_settings.config")
            .then(|| insert_metadata(text, &marker, key, value))
    })
}

fn part_override(project: &[u8], key: &str, value: &str) -> Vec<u8> {
    rewrite_archive(project, |name, text| {
        (name == "Metadata/model_settings.config")
            .then(|| insert_metadata(text, "<part id=\"1\" subtype=\"normal_part\">", key, value))
    })
}

fn modifier_override(project: &[u8], key: &str, value: &str) -> Vec<u8> {
    rewrite_archive(project, |name, text| {
        if name != "Metadata/model_settings.config" {
            return None;
        }
        if text.contains("<part id=\"3\" subtype=\"modifier_part\">") {
            return Some(insert_metadata(
                text,
                "<part id=\"3\" subtype=\"modifier_part\">",
                key,
                value,
            ));
        }
        let start = text
            .find("<part id=\"1\" subtype=\"normal_part\">")
            .unwrap();
        let end = text[start..].find("</part>").unwrap() + start + "</part>".len();
        let mut part = text[start..end]
            .replace("id=\"1\"", "id=\"3\"")
            .replace("subtype=\"normal_part\"", "subtype=\"modifier_part\"")
            .replace(
                "key=\"name\" value=\"cube10.stl\"",
                "key=\"name\" value=\"cube10-mod\"",
            );
        part = insert_metadata(
            &part,
            "<part id=\"3\" subtype=\"modifier_part\">",
            key,
            value,
        );
        let object_end = text[start..].find("</object>").unwrap() + start;
        Some(format!(
            "{}{}{}",
            &text[..object_end],
            part,
            &text[object_end..]
        ))
    })
}

fn setting(project: &[u8], key: &str, value: Value) -> Vec<u8> {
    rewrite_archive(project, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings[key] = value.clone();
        Some(settings.to_string())
    })
}

fn layer_range(project: &[u8], ordinal: usize, key: &str, value: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::DEFAULT.compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    let xml = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects><object id=\"{ordinal}\"><range min_z=\"0.2\" max_z=\"100\"><option opt_key=\"layer_height\">0.2</option><option opt_key=\"{key}\">{value}</option></range></object></objects>"
    );
    output
        .start_file(
            "Metadata/layer_config_ranges.xml",
            zip::write::SimpleFileOptions::DEFAULT,
        )
        .unwrap();
    output.write_all(xml.as_bytes()).unwrap();
    output.finish().unwrap().into_inner()
}

fn compare(label: &str, project: &[u8]) -> String {
    let Some(runner) = crate::runner::OrcaRunner::from_env().unwrap() else {
        return String::new();
    };
    let case = NativeCase::slice(&runner, project, label);
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 24, 0, 0, 0,
    ));
    case.native
}

#[test]
fn filament_ironing_speed_global_filament_config() {
    let project = setting(IRONING, "filament_ironing_speed", serde_json::json!(["77"]));
    let native = compare("ironing-global-filament-", &project);
    assert!(native.contains("F4620"));
}

#[test]
fn filament_ironing_speed_object_override() {
    let project = object_override(IRONING, "3", "filament_ironing_speed", "77");
    let native = compare("ironing-object-", &project);
    assert!(native.contains("F4620"));
}

#[test]
fn filament_ironing_speed_part_override() {
    let project = part_override(IRONING, "filament_ironing_speed", "77");
    let native = compare("ironing-part-", &project);
    assert!(native.contains("F4620"));
}

#[test]
fn filament_ironing_speed_modifier_override() {
    let project = modifier_override(IRONING_MODIFIER, "filament_ironing_speed", "77");
    let native = compare("ironing-modifier-", &project);
    assert!(native.contains("F4620"));
}

#[test]
fn filament_ironing_speed_layer_range_override() {
    let project = layer_range(IRONING, 1, "filament_ironing_speed", "77");
    let native = compare("ironing-layer-", &project);
    assert!(native.contains("F4620"));
}

#[test]
fn filament_ironing_speed_two_filament_column() {
    let project = setting(
        IRONING_TWO,
        "filament_ironing_speed",
        serde_json::json!(["nil", "77"]),
    );
    let native = compare("ironing-two-filaments-", &project);
    assert!(native.contains("F4620"));
}

#[test]
fn small_support_global_settings() {
    let project = setting(
        SUPPORT,
        "small_support_perimeter_threshold",
        serde_json::json!(["500"]),
    );
    let project = setting(
        &project,
        "small_support_perimeter_speed",
        serde_json::json!(["37%"]),
    );
    let native = compare("small-support-global-", &project);
    assert!(native.contains("F888"));
}

#[test]
fn small_support_scales_object_support_speed() {
    let project = object_override(SUPPORT, "2", "support_speed", "77");
    let project = setting(
        &project,
        "small_support_perimeter_threshold",
        serde_json::json!(["500"]),
    );
    let project = setting(
        &project,
        "small_support_perimeter_speed",
        serde_json::json!(["50%"]),
    );
    let native = compare("small-support-object-speed-", &project);
    assert!(native.contains("F2310"));
}

#[test]
fn small_support_object_part_and_modifier_overrides() {
    let base = setting(
        SUPPORT,
        "small_support_perimeter_threshold",
        serde_json::json!(["500"]),
    );
    let object = object_override(&base, "2", "small_support_perimeter_speed", "37%");
    let _ = compare("small-support-object-", &object);
    let part = part_override(&base, "small_support_perimeter_speed", "37%");
    let _ = compare("small-support-part-", &part);
    let modifier = modifier_override(&base, "small_support_perimeter_speed", "37%");
    let _ = compare("small-support-modifier-", &modifier);
}

#[test]
fn small_support_layer_range_override() {
    let project = setting(
        SUPPORT,
        "small_support_perimeter_threshold",
        serde_json::json!(["500"]),
    );
    let project = layer_range(&project, 1, "small_support_perimeter_speed", "37%");
    let _ = compare("small-support-layer-", &project);
}
