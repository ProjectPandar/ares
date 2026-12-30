//! "Move plate to the front" (`PartPlateList::move_plate_to_index`, `PartPlate.cpp:7153-7216`;
//! `Plater::select_plate_by_hover_id` action 7, `Plater.cpp:23608-23620`).

use ares_core::{PlateSequences, PlateSpiralModeChoice, PlaterSession};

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
