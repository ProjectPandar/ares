//! Opening a saved project in the app (`Plater::load_files` → `load_from_3mf_structure` then
//! `load_model_objects`; `Plater.cpp:9867,10055`; `PartPlate.cpp:7273-7305,7327-7334`).

use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, LoadStrategy, Placement, PlateSpiralModeChoice, PlaterSession,
    ProfileSliceRequest,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const SINGLE: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");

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

/// The app's project-open route (`import_three_mf` → `from_import`).
fn app_import(bytes: Vec<u8>) -> PlaterSession {
    let overrides = ConfigOverrides::default();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let imported = runtime
        .block_on(ares_core::import_three_mf(
            &bytes,
            LoadStrategy::from_bits_retain(30),
            ProfileSliceRequest {
                filename: "fixture.3mf",
                catalog_json: r#"{"vendors":[],"imports":[]}"#,
                selection_json: r#"{"from_project":true}"#,
                plate: None,
                overrides: &overrides,
                placement: Placement::None,
            },
        ))
        .unwrap();
    PlaterSession::from_import(imported).unwrap()
}

fn app_project(
    plate: &[(&str, &str)],
    object: &[(&str, &str)],
    settings: &[(&str, Value)],
) -> PlaterSession {
    app_import(project(plate, object, settings))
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

/// One object whose saved membership is plate 1 but whose position lies on plate 2 (spiral true).
fn position_on_second_plate_project() -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(SINGLE)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            bytes = text.replace("80 50 6", "374 50 6").into_bytes();
        } else if name == "Metadata/model_settings.config" {
            let mut text = String::from_utf8(bytes).unwrap();
            let object_meta: String = INCOMPATIBLE
                .iter()
                .map(|(key, value)| format!(r#"<metadata key="{key}" value="{value}"/>"#))
                .collect();
            let marker = r#"<metadata key="name" value="cut-prism.stl"/>"#;
            text = text.replacen(marker, &format!("{marker}{object_meta}"), 1);
            let second = r#"<plate>
    <metadata key="plater_id" value="2"/>
    <metadata key="spiral_mode" value="true"/>
  </plate>
"#;
            text = text.replace("  <assemble>", &format!("{second}  <assemble>"));
            bytes = text.into_bytes();
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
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
    assert_eq!(
        option(session, object, "ensure_vertical_shell_thickness"),
        Some(json!("ensure_all"))
    );
}

/// One object with instance 0 on plate 1 and instance 1 on plate 2; plate 2 has spiral_mode true.
fn two_instance_two_plate_project() -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(SINGLE)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            let extra = r#"<item objectid="2" p:UUID="00000003-b1ec-4553-aec9-835e5b724bb4" transform="1 0 0 0 1 0 0 0 1 374 50 6" printable="1"/>"#;
            bytes = text
                .replace("</build>", &format!("{extra}</build>"))
                .into_bytes();
        } else if name == "Metadata/model_settings.config" {
            let mut text = String::from_utf8(bytes).unwrap();
            let object_meta: String = INCOMPATIBLE
                .iter()
                .map(|(key, value)| format!(r#"<metadata key="{key}" value="{value}"/>"#))
                .collect();
            let marker = r#"<metadata key="name" value="cut-prism.stl"/>"#;
            text = text.replacen(marker, &format!("{marker}{object_meta}"), 1);
            let second = r#"<plate>
    <metadata key="plater_id" value="2"/>
    <metadata key="spiral_mode" value="true"/>
    <model_instance>
      <metadata key="object_id" value="2"/>
      <metadata key="instance_id" value="1"/>
      <metadata key="identify_id" value="7"/>
    </model_instance>
  </plate>
"#;
            text = text.replace("  <assemble>", &format!("{second}  <assemble>"));
            bytes = text.into_bytes();
        }
        output
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn opening_a_saved_spiral_plate_applies_settings_and_roundtrips_both_states() {
    let mut session = app_project(&[("spiral_mode", "true")], INCOMPATIBLE, &[]);
    assert_setter_values(&session, 0);
    let query = session.plate_spiral_mode(0).unwrap();
    assert_eq!(query.choice, PlateSpiralModeChoice::Enable);
    assert!(query.effective);
    assert!(session.take_spiral_vase_notices().is_empty());
    assert!(saved_plate_metadata(&session).contains(r#"key="spiral_mode" value="true""#));

    session.set_plate_spiral_mode(0, Some(false)).unwrap();
    assert!(saved_plate_metadata(&session).contains(r#"key="spiral_mode" value="false""#));
    let false_saved = app_project(&[("spiral_mode", "false")], INCOMPATIBLE, &[]);
    assert_eq!(option(&false_saved, 0, "wall_loops"), Some(json!(2)));
    let query = false_saved.plate_spiral_mode(0).unwrap();
    assert_eq!(query.choice, PlateSpiralModeChoice::Disable);
    assert!(!query.effective);
    assert!(saved_plate_metadata(&false_saved).contains(r#"key="spiral_mode" value="false""#));

    session.set_plate_spiral_mode(0, None).unwrap();
    assert!(!saved_plate_metadata(&session).contains("spiral_mode"));
    assert_eq!(
        session.plate_spiral_mode(0).unwrap().choice,
        PlateSpiralModeChoice::SameAsGlobal
    );
}

#[test]
fn opening_saved_plate_spiral_rules_leave_other_objects_unchanged() {
    // Explicitly disabled plate.
    let disabled = app_project(&[("spiral_mode", "false")], INCOMPATIBLE, &[]);
    assert_eq!(option(&disabled, 0, "wall_loops"), Some(json!(2)));
    // Plate has no key; the global process spiral mode is on.
    let global = app_project(&[], INCOMPATIBLE, &[("spiral_mode", json!("1"))]);
    assert_eq!(option(&global, 0, "wall_loops"), Some(json!(2)));
    // Instance 0 is on a normal plate, instance 1 on the spiral plate: only instance 0 is checked.
    let two = app_import(two_instance_two_plate_project());
    assert_eq!(two.plates()[1].instances.len(), 1);
    assert_eq!(option(&two, 0, "wall_loops"), Some(json!(2)));
}

#[test]
fn opening_saved_project_finds_the_spiral_plate_by_position() {
    let mut session = app_import(position_on_second_plate_project());
    assert_setter_values(&session, 0);
    assert!(session.take_spiral_vase_notices().is_empty());
}

#[test]
fn saved_plate_spiral_mode_follows_native_boolalpha() {
    for value in ["true", " true"] {
        let session = app_project(&[("spiral_mode", value)], INCOMPATIBLE, &[]);
        assert_eq!(
            session.plate_spiral_mode(0).unwrap().choice,
            PlateSpiralModeChoice::Enable
        );
        assert!(session.plate_spiral_mode(0).unwrap().effective);
        assert!(saved_plate_metadata(&session).contains(r#"key="spiral_mode" value="true""#));
        assert_setter_values(&session, 0);
    }
    for value in ["1", "0", "2", "True", "TRUE", "yes", ""] {
        let session = app_project(&[("spiral_mode", value)], INCOMPATIBLE, &[]);
        assert_eq!(
            session.plate_spiral_mode(0).unwrap().choice,
            PlateSpiralModeChoice::Disable
        );
        assert!(!session.plate_spiral_mode(0).unwrap().effective);
        assert!(saved_plate_metadata(&session).contains(r#"key="spiral_mode" value="false""#));
        assert_eq!(option(&session, 0, "wall_loops"), Some(json!(2)));
    }
}
