//! Plate spiral-vase object configuration, from `PartPlate.cpp:423-440,575-596,4904-4938,7273-7305,7327-7364`
//! and `ConfigManipulation.cpp:1449-1467`.

use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, CoordinateType, PlateSpiralModeChoice, PlaterSession, PositionEdit,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const SINGLE: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");
const NOTICE_BASE: &str = "Spiral mode only works when wall loops is 1, support is disabled, clumping detection by probing is disabled, top shell layers is 0, sparse infill density is 0 and timelapse type is traditional.";
const NOTICE_I3: &str = " But machines with I3 structure will not generate timelapse videos.";

const INCOMPATIBLE: &[(&str, &str)] = &[
    ("wall_loops", "2"),
    ("top_shell_layers", "5"),
    ("sparse_infill_density", "15%"),
    ("enable_support", "1"),
    ("enforce_support_layers", "2"),
    ("ensure_vertical_shell_thickness", "ensure_all"),
    ("detect_thin_wall", "1"),
    ("timelapse_type", "1"),
    ("overhang_reverse", "1"),
];

fn project(plate: &[(&str, &str)], object: &[(&str, &str)], settings: &[(&str, Value)]) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(SINGLE)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut text = String::new();
        match name.as_str() {
            "Metadata/project_settings.config" => {
                member.read_to_string(&mut text).unwrap();
                let mut config: Value = serde_json::from_str(&text).unwrap();
                for (key, value) in settings {
                    config[*key] = value.clone();
                }
                text = config.to_string();
            }
            "Metadata/model_settings.config" => {
                member.read_to_string(&mut text).unwrap();
                let plate_meta: String = plate
                    .iter()
                    .map(|(key, value)| format!(r#"<metadata key="{key}" value="{value}"/>"#))
                    .collect();
                text = text.replace(
                    r#"<metadata key="plater_id" value="1"/>"#,
                    &format!(r#"<metadata key="plater_id" value="1"/>{plate_meta}"#),
                );
                let object_meta: String = object
                    .iter()
                    .map(|(key, value)| format!(r#"<metadata key="{key}" value="{value}"/>"#))
                    .collect();
                if !object_meta.is_empty() {
                    let marker = r#"<metadata key="name" value="cut-prism.stl"/>"#;
                    assert_eq!(text.matches(marker).count(), 2);
                    text = text.replacen(marker, &format!("{marker}{object_meta}"), 1);
                }
            }
            _ => {
                output.raw_copy_file(member).unwrap();
                continue;
            }
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(text.as_bytes()).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn load(
    plate: &[(&str, &str)],
    object: &[(&str, &str)],
    settings: &[(&str, Value)],
) -> PlaterSession {
    PlaterSession::load(project(plate, object, settings)).unwrap()
}

fn option(session: &PlaterSession, object: usize, key: &str) -> Option<Value> {
    let raw = session.project().object_options(object).get(key)?.clone();
    let json = ares_core::decode_config_value_by_key(key, &raw).ok()?;
    serde_json::from_str(&json).ok()
}

fn saved_plate_metadata(session: &PlaterSession) -> String {
    let bytes = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut text = String::new();
    ZipArchive::new(Cursor::new(bytes))
        .unwrap()
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text.split("<plate>")
        .nth(1)
        .unwrap()
        .split("</plate>")
        .next()
        .unwrap()
        .to_owned()
}

fn assert_setter_values(session: &PlaterSession, object: usize) {
    assert_eq!(option(session, object, "wall_loops"), Some(json!(1)));
    assert_eq!(option(session, object, "top_shell_layers"), Some(json!(0)));
    assert_eq!(
        option(session, object, "sparse_infill_density").and_then(|v| v.as_f64()),
        Some(0.0)
    );
    assert_eq!(
        option(session, object, "enable_support"),
        Some(json!(false))
    );
    assert_eq!(
        option(session, object, "enforce_support_layers"),
        Some(json!(0))
    );
    assert_eq!(
        option(session, object, "detect_thin_wall"),
        Some(json!(false))
    );
    assert_eq!(option(session, object, "timelapse_type"), Some(json!("0")));
    assert_eq!(
        option(session, object, "overhang_reverse"),
        Some(json!(false))
    );
    // The lambda requires this key, but the setter never writes it.
    assert_eq!(
        option(session, object, "ensure_vertical_shell_thickness"),
        Some(json!("ensure_all"))
    );
}

#[test]
fn plater_session_load_leaves_saved_objects_unchanged() {
    let session = load(&[("spiral_mode", "true")], INCOMPATIBLE, &[]);
    assert_eq!(option(&session, 0, "wall_loops"), Some(json!(2)));
    assert_eq!(option(&session, 0, "timelapse_type"), Some(json!("1")));
    assert!(saved_plate_metadata(&session).contains(r#"key="spiral_mode" value="true""#));
}

#[test]
fn pasted_object_on_spiral_plate_gets_config_without_notice() {
    let mut session = load(&[("spiral_mode", "true")], INCOMPATIBLE, &[]);
    let mut clipboard = ares_core::Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    // Saved object 0 was already registered on its plate: load left it untouched.
    assert_eq!(option(&session, 0, "wall_loops"), Some(json!(2)));
    assert_setter_values(&session, 1);
    assert!(session.take_spiral_vase_notices().is_empty());
}

#[test]
fn moved_object_onto_spiral_plate_applies_config_and_returns_one_notice_per_move() {
    let mut session = load(
        &[("spiral_mode", "true")],
        INCOMPATIBLE,
        &[("printer_structure", json!("i3"))],
    );
    assert_eq!(option(&session, 0, "wall_loops"), Some(json!(2)));
    let out = PositionEdit {
        axis: 0,
        value: 1000.0,
    };
    let back = PositionEdit {
        axis: 0,
        value: 80.0,
    };
    session
        .set_instance_position(0, 0, out, CoordinateType::World)
        .unwrap();
    assert_eq!(option(&session, 0, "wall_loops"), Some(json!(2)));
    session
        .set_instance_position(0, 0, back, CoordinateType::World)
        .unwrap();
    assert_setter_values(&session, 0);
    let notices = session.take_spiral_vase_notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].object_id, session.project().objects()[0].id());
    assert_eq!(notices[0].object_index, 0);
    assert_eq!(notices[0].object_name, "cut-prism.stl");
    assert_eq!(notices[0].text, format!("{NOTICE_BASE}{NOTICE_I3}"));
    // Reset the object config to incompatible, then another move produces another notice.
    session.reset_object_options(0).unwrap();
    session
        .set_instance_position(0, 0, out, CoordinateType::World)
        .unwrap();
    session
        .set_instance_position(0, 0, back, CoordinateType::World)
        .unwrap();
    assert_eq!(session.take_spiral_vase_notices().len(), 1);
}

#[test]
fn compatible_object_ignores_overhang_reverse_but_requires_vertical_shell_thickness() {
    let compatible = &[
        ("wall_loops", "1"),
        ("top_shell_layers", "0"),
        ("sparse_infill_density", "0%"),
        ("enable_support", "0"),
        ("enforce_support_layers", "0"),
        ("ensure_vertical_shell_thickness", "ensure_all"),
        ("detect_thin_wall", "0"),
        ("timelapse_type", "0"),
        ("overhang_reverse", "1"),
    ];
    let mut session = load(&[("spiral_mode", "true")], compatible, &[]);
    let out = PositionEdit {
        axis: 0,
        value: 1000.0,
    };
    let back = PositionEdit {
        axis: 0,
        value: 80.0,
    };
    session
        .set_instance_position(0, 0, out, CoordinateType::World)
        .unwrap();
    session
        .set_instance_position(0, 0, back, CoordinateType::World)
        .unwrap();
    assert_eq!(option(&session, 0, "overhang_reverse"), Some(json!(true)));
    assert!(session.take_spiral_vase_notices().is_empty());

    let missing = &[
        compatible[0],
        compatible[1],
        compatible[2],
        compatible[3],
        compatible[4],
        compatible[6],
        compatible[7],
        compatible[8],
    ];
    let mut session = load(&[("spiral_mode", "true")], missing, &[]);
    session
        .set_instance_position(0, 0, out, CoordinateType::World)
        .unwrap();
    session
        .set_instance_position(0, 0, back, CoordinateType::World)
        .unwrap();
    assert_eq!(session.take_spiral_vase_notices().len(), 1);
    assert_eq!(option(&session, 0, "ensure_vertical_shell_thickness"), None);
}

#[test]
fn setter_compares_with_the_edited_global_process_config() {
    let mut session = load(
        &[("spiral_mode", "true")],
        &[],
        &[("wall_loops", json!("2"))],
    );
    session.set_global_process_overrides(
        ConfigOverrides::from_json(br#"{"wall_loops":"1"}"#).unwrap(),
    );
    let mut clipboard = ares_core::Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    // Global wall_loops=1 equals new_conf and the object did not own the key: diff writes nothing.
    assert_eq!(option(&session, 1, "wall_loops"), None);
    // The other global defaults differ from new_conf, so they are written.
    assert_eq!(option(&session, 1, "top_shell_layers"), Some(json!(0)));

    let mut session = load(
        &[("spiral_mode", "true")],
        &[],
        &[("wall_loops", json!("2"))],
    );
    let mut clipboard = ares_core::Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(option(&session, 1, "wall_loops"), Some(json!(1)));
}

#[test]
fn plate_enable_applies_to_all_objects_and_returns_early_when_already_effective() {
    let mut session = load(&[], INCOMPATIBLE, &[("spiral_mode", json!("1"))]);
    let query = session.plate_spiral_mode(0).unwrap();
    assert_eq!(query.choice, PlateSpiralModeChoice::SameAsGlobal);
    assert!(query.effective);
    assert!(!session.set_plate_spiral_mode(0, Some(true)).unwrap());
    assert_eq!(option(&session, 0, "wall_loops"), Some(json!(2)));
    assert!(!saved_plate_metadata(&session).contains("spiral_mode"));

    let mut session = load(&[], INCOMPATIBLE, &[]);
    let mut clipboard = ares_core::Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert!(session.set_plate_spiral_mode(0, Some(true)).unwrap());
    assert_eq!(
        session.plate_spiral_mode(0).unwrap().choice,
        PlateSpiralModeChoice::Enable
    );
    assert_setter_values(&session, 0);
    assert_setter_values(&session, 1);
    assert!(saved_plate_metadata(&session).contains(r#"key="spiral_mode" value="true""#));
    assert!(session.set_plate_spiral_mode(0, Some(false)).unwrap());
    assert!(!session.plate_spiral_mode(0).unwrap().effective);
    assert!(saved_plate_metadata(&session).contains(r#"key="spiral_mode" value="false""#));
    assert!(session.set_plate_spiral_mode(0, None).unwrap());
    assert!(!saved_plate_metadata(&session).contains("spiral_mode"));
}
#[test]
fn one_action_moving_several_objects_returns_one_notice_per_object() {
    let mut session = load(
        &[("spiral_mode", "true")],
        INCOMPATIBLE,
        &[("printer_structure", json!("i3"))],
    );
    let mut clipboard = ares_core::Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    assert_setter_values(&session, 1);
    session.reset_object_options(0).unwrap();
    session.reset_object_options(1).unwrap();
    let x0 = session.instance_transform(0, 0).unwrap().to_column_major()[12];
    let x1 = session.instance_transform(1, 0).unwrap().to_column_major()[12];
    session
        .set_instance_position(
            0,
            0,
            PositionEdit {
                axis: 0,
                value: 1000.0,
            },
            CoordinateType::World,
        )
        .unwrap();
    session
        .set_instance_position(
            1,
            0,
            PositionEdit {
                axis: 0,
                value: 1000.0,
            },
            CoordinateType::World,
        )
        .unwrap();
    session
        .set_instance_position(
            0,
            0,
            PositionEdit { axis: 0, value: x0 },
            CoordinateType::World,
        )
        .unwrap();
    session
        .set_instance_position(
            1,
            0,
            PositionEdit { axis: 0, value: x1 },
            CoordinateType::World,
        )
        .unwrap();
    let notices = session.take_spiral_vase_notices();
    assert_eq!(notices.len(), 2);
    assert_eq!(notices[0].object_name, "cut-prism.stl");
    assert_eq!(notices[1].object_name, "cut-prism.stl");
    assert_ne!(notices[0].object_id, notices[1].object_id);
}

#[test]
fn fill_bed_instances_on_a_spiral_plate_get_config_without_notice() {
    let mut session = load(
        &[("spiral_mode", "true")],
        INCOMPATIBLE,
        &[(
            "printable_area",
            json!(["0x0", "120x0", "120x120", "0x120"]),
        )],
    );
    let added = session
        .fill_bed_with_instances(
            (0, 0),
            ares_core::ArrangeSettings {
                distance: 0.0,
                enable_rotation: false,
                allow_multi_materials_on_same_plate: true,
                avoid_extrusion_cali_region: false,
                align_to_y_axis: false,
            },
        )
        .unwrap();
    assert!(added > 0, "the small bed takes at least one instance");
    assert_setter_values(&session, 0);
    assert!(session.take_spiral_vase_notices().is_empty());
}
