use serde_json::{Map, Value, json};

use super::{compare_project_with_native, rewrite_project};

const MULTIPART: &[u8] = include_bytes!(
    "../../../../../tests/parity/belt-placement/ir3-v2-multipart-five-slots-slot5.3mf"
);
const TWO_SLOTS: &[u8] =
    include_bytes!("../../../../../tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf");
const MODEL: &str = "3D/3dmodel.model";
const MESH: &str = "3D/Objects/cube10.stl_1.model";
const SETTINGS: &str = "Metadata/project_settings.config";
const MODEL_SETTINGS: &str = "Metadata/model_settings.config";
const LEADING: (&str, &str, &str) = ("leading_edge_only", "2", "4");

#[derive(Clone, Copy)]
enum FilamentSource {
    Painted,
    Modifier,
    SecondPart,
}

#[test]
fn painted_part_leading_edge_brim_registers_its_tool_on_every_layer() {
    compare_project_with_native(
        "belt-brim-orphan-painted-leading",
        project(FilamentSource::Painted, LEADING, "by layer", "1"),
        |native| {
            assert_eq!(native.lines().filter(|line| *line == "T1").count(), 48);
            assert_eq!(native.lines().filter(|line| *line == "T4").count(), 48);
        },
    );
}

#[test]
fn painted_part_matches_native_across_brim_kinds() {
    for (name, (brim_type, width, leading)) in [
        ("leading", LEADING),
        ("inner", ("inner_only", "2", "0")),
        ("outer", ("outer_only", "2", "0")),
        ("outer-inner", ("outer_and_inner", "2", "0")),
        ("auto", ("auto_brim", "2", "0")),
    ] {
        compare_project_with_native(
            &format!("belt-brim-orphan-painted-{name}"),
            project(
                FilamentSource::Painted,
                (brim_type, width, leading),
                "by layer",
                "1",
            ),
            |native| {
                assert!(
                    native.lines().filter(|line| *line == "T1").count() >= 47,
                    "Native did not register the painted brim tool for {name}"
                );
            },
        );
    }
}

#[test]
fn lower_wall_filament_from_modifier_or_second_part_registers_every_layer() {
    for (name, source) in [
        ("modifier", FilamentSource::Modifier),
        ("second-part", FilamentSource::SecondPart),
    ] {
        compare_project_with_native(
            &format!("belt-brim-orphan-{name}"),
            project(source, LEADING, "by layer", "1"),
            |native| {
                assert!(
                    native.lines().any(|line| line == "; filament: 2,5"),
                    "Native did not use the lower wall filament for {name}"
                );
                assert!(
                    native.lines().filter(|line| *line == "T1").count() >= 30,
                    "Native did not register the brim tool for {name}"
                );
            },
        );
    }
}

#[test]
fn raised_part_with_empty_footprint_registers_its_brim_tool() {
    compare_project_with_native(
        "belt-brim-orphan-raised-support",
        raised_support_project(),
        |native| {
            assert!(!native.contains(";TYPE:Brim"));
            assert!(native.contains(";TYPE:Support"));
            assert!(native.lines().any(|line| line == "; filament: 1,2"));
            assert!(native.lines().filter(|line| *line == "T1").count() >= 100);
        },
    );
}

fn raised_support_project() -> Vec<u8> {
    rewrite_project(TWO_SLOTS, |member, bytes| match member {
        SETTINGS => {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            config.insert("brim_type".into(), json!("outer_only"));
            config.insert("brim_width".into(), json!("2"));
            config.insert("enable_support".into(), json!("1"));
            config.insert("support_type".into(), json!("normal(auto)"));
            config.insert("support_style".into(), json!("grid"));
            serde_json::to_vec(&config).unwrap()
        }
        MODEL_SETTINGS => {
            let xml = String::from_utf8(bytes).unwrap();
            let xml = xml.replace(
                r#"<metadata key="extruder" value="1"/>"#,
                r#"<metadata key="extruder" value="2"/>"#,
            );
            xml.replace(
                "1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1",
                "1 0 0 0 0 1 0 0 0 0 1 10 0 0 0 1",
            )
            .into_bytes()
        }
        MODEL => {
            let xml = String::from_utf8(bytes).unwrap();
            let item = r#"transform="1 0 0 0 1 0 0 0 1 155 100 0" printable="1" auto_drop="1""#;
            assert_eq!(xml.matches(item).count(), 1);
            xml.replace(
                item,
                r#"transform="1 0 0 0 1 0 0 0 1 155 100 10" printable="1" auto_drop="0""#,
            )
            .into_bytes()
        }
        MESH => {
            let xml = String::from_utf8(bytes).unwrap();
            let triangle = r#"<triangle v1="0" v2="2" v3="1"/>"#;
            assert_eq!(xml.matches(triangle).count(), 1);
            xml.replacen(
                triangle,
                r#"<triangle paint_color="4" v1="0" v2="2" v3="1"/>"#,
                1,
            )
            .into_bytes()
        }
        _ => bytes,
    })
}

#[test]
fn painted_part_leading_edge_brim_matches_tower_and_sequence_variants() {
    for (sequence, tower, suffix) in [
        ("by layer", "0", "layer-no-tower"),
        ("by layer", "1", "layer-tower"),
        ("by object", "0", "object-no-tower"),
        ("by object", "1", "object-tower"),
    ] {
        compare_project_with_native(
            &format!("belt-brim-orphan-{suffix}"),
            project(FilamentSource::Painted, LEADING, sequence, tower),
            |native| {
                assert!(
                    native.lines().filter(|line| *line == "T1").count() >= 47,
                    "Native did not register the brim tool for {suffix}"
                );
            },
        );
    }
}

fn project(
    source: FilamentSource,
    (brim_type, width, leading): (&str, &str, &str),
    sequence: &str,
    tower: &str,
) -> Vec<u8> {
    rewrite_project(MULTIPART, |member, bytes| {
        if member == SETTINGS {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            config.insert("brim_type".into(), json!(brim_type));
            config.insert("brim_width".into(), json!(width));
            config.insert("leading_brim_length".into(), json!(leading));
            config.insert("print_sequence".into(), json!(sequence));
            config.insert("enable_prime_tower".into(), json!(tower));
            return serde_json::to_vec(&config).unwrap();
        }
        match source {
            FilamentSource::Painted if member == MESH => {
                let xml = String::from_utf8(bytes).unwrap();
                let triangle = r#"<triangle v1="0" v2="2" v3="1"/>"#;
                assert_eq!(xml.matches(triangle).count(), 1);
                xml.replacen(
                    triangle,
                    r#"<triangle paint_color="8" v1="0" v2="2" v3="1"/>"#,
                    1,
                )
                .into_bytes()
            }
            FilamentSource::Modifier if member == MODEL_SETTINGS => {
                let xml = String::from_utf8(bytes).unwrap();
                let part = r#"<part id="3" subtype="normal_part">"#;
                assert_eq!(xml.matches(part).count(), 1);
                xml.replace(
                    part,
                    r#"<part id="3" subtype="modifier_part"><metadata key="outer_wall_filament_id" value="2"/>"#,
                )
                .into_bytes()
            }
            FilamentSource::SecondPart if member == MODEL_SETTINGS => {
                let xml = String::from_utf8(bytes).unwrap();
                let part = r#"<part id="3" subtype="normal_part">"#;
                assert_eq!(xml.matches(part).count(), 1);
                xml.replace(
                    part,
                    r#"<part id="3" subtype="normal_part"><metadata key="extruder" value="2"/>"#,
                )
                .into_bytes()
            }
            _ => bytes,
        }
    })
}
