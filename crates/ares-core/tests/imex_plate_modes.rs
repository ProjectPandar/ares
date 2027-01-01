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

#[test]
fn head_map_erases_defaults_stores_and_round_trips() {
    use std::collections::BTreeMap;
    let mut s = session(STANDARD);
    assert!(s.plate_imex_head_filament_map(0).unwrap().is_empty());
    assert!(
        s.plate_imex_modes().unwrap().plates[0]
            .head_filament_map
            .is_empty()
    );
    // STANDARD routes head 0 to filament 1 and head 1 to filament 2: picking a head's
    // first lane (`IMEXFilamentPickerPopover.cpp:135-142`) erases that entry.
    assert!(
        !s.set_plate_imex_head_filament_map(0, &BTreeMap::from([(1, 2)]))
            .unwrap()
    );
    let map = BTreeMap::from([(0, 2)]);
    assert!(s.set_plate_imex_head_filament_map(0, &map).unwrap());
    assert_eq!(s.plate_imex_head_filament_map(0).unwrap(), map);
    assert_eq!(
        s.plate_imex_modes().unwrap().plates[0].head_filament_map,
        map
    );
    let saved = s.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(&saved)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(
        xml.contains(r#"<metadata key="imex_head_filament_map" value="0:2"/>"#),
        "{xml}"
    );
    let mut reopened = PlaterSession::load(saved).unwrap();
    assert_eq!(reopened.plate_imex_head_filament_map(0).unwrap(), map);

    let two = BTreeMap::from([(0, 2), (1, 1)]);
    assert!(reopened.set_plate_imex_head_filament_map(0, &two).unwrap());
    let saved = reopened.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(&saved)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(xml.contains(r#"value="0:2,1:1""#), "{xml}");

    assert!(
        reopened
            .set_plate_imex_head_filament_map(0, &BTreeMap::from([(0, 1)]))
            .unwrap()
    );
    assert!(reopened.plate_imex_head_filament_map(0).unwrap().is_empty());
    let saved = reopened.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(&saved)).unwrap();
    let mut xml = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    assert!(!xml.contains("imex_head_filament_map"), "{xml}");

    assert!(reopened.set_plate_imex_head_filament_map(0, &map).unwrap());
    assert_eq!(reopened.plate_imex_head_filament_map(0).unwrap(), map);
}

#[test]
fn changing_the_mode_keeps_the_head_map() {
    use std::collections::BTreeMap;
    let mut s = session(STANDARD);
    let map = BTreeMap::from([(0, 2)]);
    s.set_plate_imex_head_filament_map(0, &map).unwrap();
    s.set_plate_imex_mode(0, "copy").unwrap();
    assert_eq!(s.plate_imex_head_filament_map(0).unwrap(), map);
    s.set_plate_imex_mode(0, "primary").unwrap();
    assert_eq!(s.plate_imex_head_filament_map(0).unwrap(), map);
}

#[tokio::test]
async fn changing_the_head_map_invalidates_the_stored_slice() {
    use ares_core::{
        GenerationMetadata, PlaterSlice, SlicerContext, WindowSliceSnapshot, slice_plater_plate,
    };
    use std::collections::BTreeMap;
    let mut s = session(STANDARD);
    let overrides = ConfigOverrides::default();
    let mut output = slice_plater_plate(
        &mut s,
        PlaterSlice {
            plate: Some(1),
            overrides: &overrides,
            validate_print: false,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await
    .unwrap();
    s.store_window_slice(
        1,
        WindowSliceSnapshot::take_from(&mut output).expect("slice archive"),
    );
    assert!(
        s.export_gcode_3mf(&overrides, vec![(1, b"; g\n".to_vec())])
            .is_ok()
    );
    s.set_plate_imex_head_filament_map(0, &BTreeMap::from([(0, 2)]))
        .unwrap();
    assert!(
        s.export_gcode_3mf(&overrides, vec![(1, b"; g\n".to_vec())])
            .is_err()
    );
}

#[test]
fn plate_query_exposes_zone_rectangles_and_visual_theme() {
    let source = rewrite_archive(
        STANDARD,
        |settings| {
            settings["imex_tools_per_gantry"] = serde_json::json!("2");
            settings["imex_gantry_count"] = serde_json::json!("1");
            settings["imex_tool_layout"] = serde_json::json!("front-left");
            settings["imex_nozzle_clearance_x"] = serde_json::json!("5");
            settings["imex_nozzle_clearance_y"] = serde_json::json!("0");
            settings["imex_carriage_margin"] = serde_json::json!("2");
            settings["imex_viz_theme"] = serde_json::json!("standard");
        },
        |_| {},
    );
    let mut s = session(&source);
    let modes = s.plate_imex_modes().unwrap();
    assert_eq!(modes.viz_theme, ares_core::ImexVizTheme::Standard);
    assert!(modes.plates[0].zones.copy.is_empty());
    assert!(modes.plates[0].zones.mirror.is_empty());
    assert!(modes.plates[0].zones.collision.is_empty());
    assert!(modes.plates[0].zones.margin.is_empty());

    s.set_plate_imex_mode(0, "copy").unwrap();
    let copy = s.plate_imex_modes().unwrap();
    assert_eq!(copy.plates[0].zones.copy.len(), 1);
    assert_eq!(copy.plates[0].zones.copy[0].min, [210.0, 0.0]);
    assert_eq!(copy.plates[0].zones.copy[0].max, [410.0, 400.0]);
    assert!(copy.plates[0].zones.collision.is_empty());

    s.set_plate_imex_mode(0, "mirror").unwrap();
    let mirror = s.plate_imex_modes().unwrap();
    assert_eq!(mirror.plates[0].zones.mirror.len(), 1);
    assert_eq!(mirror.plates[0].zones.mirror[0].min, [210.0, 0.0]);
    assert_eq!(mirror.plates[0].zones.mirror[0].max, [410.0, 400.0]);
    assert_eq!(mirror.plates[0].zones.collision.len(), 1);
    assert_eq!(mirror.plates[0].zones.collision[0].min, [205.0, 0.0]);
    assert_eq!(mirror.plates[0].zones.collision[0].max, [210.0, 400.0]);
    assert_eq!(mirror.plates[0].zones.margin.len(), 1);
    assert_eq!(mirror.plates[0].zones.margin[0].min, [203.0, 0.0]);
    assert_eq!(mirror.plates[0].zones.margin[0].max, [205.0, 400.0]);

    let overrides = ConfigOverrides::from_json(
        br#"{"imex_viz_theme":"high_contrast","imex_nozzle_clearance_x":"10"}"#,
    )
    .unwrap();
    let changed = s.plate_imex_modes_with_overrides(&overrides).unwrap();
    assert_eq!(changed.viz_theme, ares_core::ImexVizTheme::HighContrast);
    assert_eq!(changed.plates[0].zones.collision[0].min, [200.0, 0.0]);
    assert_eq!(changed.plates[0].zones.collision[0].max, [210.0, 400.0]);
}

const IDENTITY: [f64; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

fn translated(dx: f64, dy: f64) -> [f64; 16] {
    let mut matrix = IDENTITY;
    matrix[12] = dx;
    matrix[13] = dy;
    matrix
}

fn mirrored_x(translation_x: f64) -> [f64; 16] {
    let mut matrix = IDENTITY;
    matrix[0] = -1.0;
    matrix[12] = translation_x;
    matrix
}

fn mirrored_y(translation_y: f64) -> [f64; 16] {
    let mut matrix = IDENTITY;
    matrix[5] = -1.0;
    matrix[13] = translation_y;
    matrix
}

#[test]
fn ghost_heads_are_absent_in_primary_and_follow_copy_and_mirror_transforms() {
    let mut s = session(STANDARD);
    assert!(s.plate_imex_modes().unwrap().plates[0].ghosts.is_empty());

    s.set_plate_imex_mode(0, "copy").unwrap();
    let modes = s.plate_imex_modes().unwrap();
    assert_eq!(modes.plates[0].ghosts.len(), 1);
    assert_eq!(modes.plates[0].ghosts[0].head, 1);
    assert_eq!(modes.plates[0].ghosts[0].filament, Some(2));
    assert_eq!(
        modes.plates[0].ghosts[0].transform.to_column_major(),
        translated(200.0, 0.0)
    );

    s.set_plate_imex_head_filament_map(0, &std::collections::BTreeMap::from([(1, 1)]))
        .unwrap();
    assert_eq!(
        s.plate_imex_modes().unwrap().plates[0].ghosts[0].filament,
        Some(1)
    );

    s.set_plate_imex_mode(0, "mirror").unwrap();
    let mirror = s.plate_imex_modes().unwrap();
    assert_eq!(mirror.plates[0].ghosts.len(), 1);
    assert_eq!(mirror.plates[0].ghosts[0].head, 1);
    assert_eq!(mirror.plates[0].ghosts[0].filament, Some(1));
    assert_eq!(
        mirror.plates[0].ghosts[0].transform.to_column_major(),
        mirrored_x(420.0)
    );
}

#[test]
fn ghost_on_the_other_gantry_mirrors_in_y_and_keeps_x() {
    let source = rewrite_archive(
        STANDARD,
        |settings| {
            settings["imex_gantry_count"] = serde_json::json!("2");
            settings["imex_tools_per_gantry"] = serde_json::json!("2");
            settings["imex_mode_names"] = serde_json::json!(["primary", "mirror"]);
            settings["imex_mode_active_tools"] = serde_json::json!(["", "0:P,2:M"]);
        },
        |_| {},
    );
    let mut s = session(&source);
    s.set_plate_imex_mode(0, "mirror").unwrap();
    let modes = s.plate_imex_modes().unwrap();
    assert_eq!(modes.plates[0].ghosts.len(), 1);
    assert_eq!(modes.plates[0].ghosts[0].head, 2);
    assert_eq!(modes.plates[0].ghosts[0].filament, None);
    assert_eq!(
        modes.plates[0].ghosts[0].transform.to_column_major(),
        mirrored_y(400.0)
    );
}

#[test]
fn ghost_skips_span_and_aggregates_the_other_gantry_to_its_representative() {
    let source = rewrite_archive(
        STANDARD,
        |settings| {
            settings["imex_gantry_count"] = serde_json::json!("2");
            settings["imex_tools_per_gantry"] = serde_json::json!("2");
            settings["imex_mode_names"] = serde_json::json!(["primary", "span-copy"]);
            settings["imex_mode_active_tools"] = serde_json::json!(["", "0:P,1:S,2:C,3:C"]);
        },
        |_| {},
    );
    let mut s = session(&source);
    s.set_plate_imex_mode(0, "span-copy").unwrap();
    let modes = s.plate_imex_modes().unwrap();
    assert_eq!(modes.plates[0].ghosts.len(), 1);
    assert_eq!(modes.plates[0].ghosts[0].head, 2);
    assert_eq!(
        modes.plates[0].ghosts[0].transform.to_column_major(),
        translated(0.0, 200.0)
    );
}

#[test]
fn ghost_heads_are_suppressed_with_firmware_managed_zones() {
    let source = rewrite_archive(
        STANDARD,
        |settings| {
            settings["imex_firmware_managed_zones"] = serde_json::json!("1");
        },
        |_| {},
    );
    let mut s = session(&source);
    s.set_plate_imex_mode(0, "copy").unwrap();
    let modes = s.plate_imex_modes().unwrap();
    assert!(modes.plates[0].ghosts.is_empty());
    assert_eq!(modes.plates[0].zones.copy.len(), 1);
}
