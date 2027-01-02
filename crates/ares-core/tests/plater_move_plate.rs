//! "Move plate to the front" (`PartPlateList::move_plate_to_index`, `PartPlate.cpp:7153-7216`;
//! `Plater::select_plate_by_hover_id` action 7, `Plater.cpp:23608-23620`).

use std::io::{Cursor, Read, Write};

use ares_core::{PlateSequences, PlateSpiralModeChoice, PlaterSession};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const TWO_PLATES: &[u8] =
    include_bytes!("../../../tests/parity/custom-gcode-overview/two-plates.3mf");

fn translation(session: &PlaterSession, object: usize, instance: usize) -> [f64; 2] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13]]
}

#[test]
fn moving_a_plate_to_the_front_moves_its_objects_settings_and_gcodes_and_undo_restores_order() {
    let mut session = PlaterSession::load(TWO_PLATES.to_vec()).unwrap();
    assert_eq!(session.plates().len(), 2);
    assert!(session.rename_plate(0, "First"));
    assert!(session.rename_plate(1, "Second"));
    session.lock_plate(0, true).unwrap();
    session.set_plate_spiral_mode(1, Some(true)).unwrap();
    assert!(
        session
            .set_plate_filament_sequences(
                0,
                PlateSequences {
                    first_layer: vec![1],
                    other_layers: Vec::new(),
                },
            )
            .unwrap()
    );
    let before = session.plates();
    let first_gcodes = session.plate_custom_gcodes(0).unwrap();
    let second_gcodes = session.plate_custom_gcodes(1).unwrap();
    assert_ne!(first_gcodes, second_gcodes);
    let first_position = translation(&session, 0, 0);
    let second_position = translation(&session, 1, 0);
    let stride = before[1].origin[0] - before[0].origin[0];
    let snapshot = session.snapshot();

    assert!(session.move_plate_to_index(1, 0).unwrap());
    assert_eq!(session.current_plate(), 0);
    let after = session.plates();
    assert_eq!(after[0].name, "Second");
    assert_eq!(after[1].name, "First");
    assert_eq!(after[0].instances, before[1].instances);
    assert_eq!(after[1].instances, before[0].instances);
    assert!(!after[0].locked);
    assert!(after[1].locked);
    assert!(after[0].has_plate_settings);
    assert!(after[1].has_plate_settings);
    assert_eq!(
        session.plate_spiral_mode(0).unwrap().choice,
        PlateSpiralModeChoice::Enable
    );
    assert_eq!(
        session.plate_spiral_mode(1).unwrap().choice,
        PlateSpiralModeChoice::SameAsGlobal
    );
    assert_eq!(
        session.plate_filament_sequences(1).unwrap().first_layer,
        vec![1]
    );
    assert_eq!(session.plate_custom_gcodes(0).unwrap(), second_gcodes);
    assert_eq!(session.plate_custom_gcodes(1).unwrap(), first_gcodes);
    assert_eq!(
        translation(&session, 1, 0),
        [second_position[0] - stride, second_position[1]]
    );
    assert_eq!(
        translation(&session, 0, 0),
        [first_position[0] + stride, first_position[1]]
    );

    session.load_snapshot(&snapshot);
    let restored = session.plates();
    assert_eq!(restored[0].name, "First");
    assert_eq!(restored[1].name, "Second");
    assert_eq!(restored[0].instances, before[0].instances);
    assert!(restored[0].locked);
    assert_eq!(session.plate_custom_gcodes(0).unwrap(), first_gcodes);
    assert_eq!(session.plate_custom_gcodes(1).unwrap(), second_gcodes);
    assert_eq!(session.current_plate(), 0);
    assert_eq!(translation(&session, 0, 0), first_position);
    assert_eq!(translation(&session, 1, 0), second_position);
}

fn tower_project(plate_count: usize, wipe_x: &[f64], wipe_y: &[f64]) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(TWO_PLATES)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut text = String::new();
        match name.as_str() {
            "Metadata/project_settings.config" => {
                member.read_to_string(&mut text).unwrap();
                let mut config: serde_json::Value = serde_json::from_str(&text).unwrap();
                let wire = |values: &[f64]| -> Vec<String> {
                    values.iter().map(|value| value.to_string()).collect()
                };
                config["wipe_tower_x"] = serde_json::json!(wire(wipe_x));
                config["wipe_tower_y"] = serde_json::json!(wire(wipe_y));
                text = config.to_string();
            }
            "Metadata/model_settings.config" => {
                member.read_to_string(&mut text).unwrap();
                if plate_count == 3 {
                    text = text.replace(
                        "</config>",
                        "<plate><metadata key=\"plater_id\" value=\"3\"/><metadata key=\"plater_name\" value=\"\"/><metadata key=\"locked\" value=\"false\"/></plate></config>",
                    );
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

fn three_plates(wipe_x: &[f64], wipe_y: &[f64]) -> Vec<u8> {
    tower_project(3, wipe_x, wipe_y)
}

fn two_plates(wipe_x: &[f64], wipe_y: &[f64]) -> Vec<u8> {
    tower_project(2, wipe_x, wipe_y)
}

#[test]
fn moving_a_plate_fills_short_tower_positions_from_the_first_value() {
    let mut session = PlaterSession::load(three_plates(&[10.0, 20.0], &[30.0, 40.0])).unwrap();
    assert_eq!(session.plates().len(), 3);
    assert_eq!(
        session.tower_positions(),
        (vec![10.0, 20.0], vec![30.0, 40.0])
    );
    assert!(session.move_plate_to_index(2, 0).unwrap());
    assert_eq!(
        session.tower_positions(),
        (vec![10.0, 10.0, 20.0], vec![30.0, 30.0, 40.0])
    );
}

#[test]
fn moving_a_plate_keeps_empty_tower_positions_empty() {
    let mut session = PlaterSession::load(three_plates(&[10.0], &[30.0])).unwrap();
    assert!(session.delete_plate(0));
    assert_eq!(session.plates().len(), 2);
    assert_eq!(session.tower_positions(), (vec![], vec![]));
    assert!(session.move_plate_to_index(1, 0).unwrap());
    assert_eq!(session.tower_positions(), (vec![], vec![]));
}

#[test]
fn moving_a_plate_keeps_extra_tower_positions() {
    let mut session =
        PlaterSession::load(two_plates(&[10.0, 20.0, 30.0], &[40.0, 50.0, 60.0])).unwrap();
    assert_eq!(session.plates().len(), 2);
    assert_eq!(
        session.tower_positions(),
        (vec![10.0, 20.0, 30.0], vec![40.0, 50.0, 60.0])
    );
    assert!(session.move_plate_to_index(1, 0).unwrap());
    assert_eq!(
        session.tower_positions(),
        (vec![20.0, 10.0, 30.0], vec![50.0, 40.0, 60.0])
    );
}
