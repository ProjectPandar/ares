//! Plate IDEX/IQEX mode state (`PartPlate.cpp:459-507,1267-1324`; `IMEXHelpers.cpp:669-676`).

use std::io::{Cursor, Read, Write};

use ares_core::{ConfigOverrides, PlaterSession};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const STANDARD: &[u8] = include_bytes!(
    "../../../tests/parity/imex-plate-routing/idex-primary-two-colours-standard.3mf"
);
const PROCESS_COPY: &[u8] =
    include_bytes!("../../../tests/parity/imex-plate-routing/process-copy.3mf");

fn rewrite_archive(
    source: &[u8],
    mut settings: impl FnMut(&mut serde_json::Value),
    mut model_settings: impl FnMut(&mut String),
) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut text = String::new();
        match name.as_str() {
            "Metadata/project_settings.config" => {
                member.read_to_string(&mut text).unwrap();
                let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
                settings(&mut value);
                text = value.to_string();
            }
            "Metadata/model_settings.config" => {
                member.read_to_string(&mut text).unwrap();
                model_settings(&mut text);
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

fn session(source: &[u8]) -> PlaterSession {
    PlaterSession::load(source.to_vec()).unwrap()
}

#[test]
fn process_mode_is_effective_on_a_primary_plate() {
    let session = session(PROCESS_COPY);
    let modes = session.plate_imex_modes().unwrap();
    assert!(modes.is_imex);
    assert_eq!(modes.choices, ["primary", "copy", "mirror"]);
    assert_eq!(modes.plates[0].stored, "primary");
    assert_eq!(modes.plates[0].effective, "copy");
    assert_eq!(modes.plates[0].kind, "copy");
    assert!(!modes.plates[0].conflict);
}

#[test]
fn set_mode_stores_erases_and_resolves_the_effective_mode_and_kind() {
    let mut session = session(STANDARD);
    let modes = session.plate_imex_modes().unwrap();
    assert_eq!(modes.plates[0].stored, "primary");
    assert_eq!(modes.plates[0].effective, "primary");
    assert_eq!(modes.plates[0].kind, "primary");
    assert!(!modes.plates[0].conflict);

    assert!(session.set_plate_imex_mode(0, "mirror").unwrap());
    let modes = session.plate_imex_modes().unwrap();
    assert_eq!(modes.plates[0].stored, "mirror");
    assert_eq!(modes.plates[0].effective, "mirror");
    assert_eq!(modes.plates[0].kind, "mirror");
    assert!(modes.plates[0].conflict);
    assert!(!session.set_plate_imex_mode(0, "mirror").unwrap());

    assert!(session.set_plate_imex_mode(0, "primary").unwrap());
    let modes = session.plate_imex_modes().unwrap();
    assert_eq!(modes.plates[0].stored, "primary");
    assert_eq!(modes.plates[0].kind, "primary");
    assert!(session.set_plate_imex_mode(0, "copy").unwrap());
    assert!(session.set_plate_imex_mode(0, "").unwrap());
    assert_eq!(session.plate_imex_mode(0).unwrap(), "primary");
}

#[test]
fn choices_skip_empty_and_duplicate_names_and_unknown_mode_is_primary_kind() {
    let source = rewrite_archive(
        STANDARD,
        |settings| {
            settings["imex_mode_names"] =
                serde_json::json!(["", "copy", "copy", "mirror", "primary"]);
            settings["imex_mode_active_tools"] =
                serde_json::json!(["", "0:P,1:C", "0:P,1:M", "0:P,1:C", "0:P"]);
        },
        |_| {},
    );
    let mut session = session(&source);
    assert_eq!(
        session.plate_imex_modes().unwrap().choices,
        ["primary", "copy", "mirror"]
    );
    assert!(session.set_plate_imex_mode(0, "unknown").unwrap());
    let modes = session.plate_imex_modes().unwrap();
    assert_eq!(modes.plates[0].stored, "unknown");
    assert_eq!(modes.plates[0].effective, "unknown");
    assert_eq!(modes.plates[0].kind, "primary");
    assert!(modes.plates[0].conflict);
}

#[test]
fn mixed_slot_alone_conflicts_and_slot_list_is_not_expanded() {
    let source = rewrite_archive(
        STANDARD,
        |settings| {
            settings["filament_is_mixed"] = serde_json::json!(["1", "0"]);
            settings["filament_mixed_components"] = serde_json::json!(["1;2", ""]);
        },
        |text| *text = text.replace(r#"key="extruder" value="2""#, r#"key="extruder" value="1""#),
    );
    let mut session = session(&source);
    session.set_plate_imex_mode(0, "copy").unwrap();
    assert!(session.plate_imex_modes().unwrap().plates[0].conflict);
    session.set_plate_imex_mode(0, "primary").unwrap();
    assert!(!session.plate_imex_modes().unwrap().plates[0].conflict);
}

#[test]
fn overrides_compose_the_edited_process_mode() {
    let session = session(PROCESS_COPY);
    let overrides = ConfigOverrides::from_json(br#"{"imex_parallel_mode":"mirror"}"#).unwrap();
    let modes = session.plate_imex_modes_with_overrides(&overrides).unwrap();
    assert_eq!(modes.plates[0].stored, "primary");
    assert_eq!(modes.plates[0].effective, "mirror");
    assert_eq!(modes.plates[0].kind, "mirror");
}
