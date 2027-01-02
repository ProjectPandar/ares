//! Undo snapshot outside flags: the original serializes `instance_outside_set`
//! (`PartPlate.hpp:746-768`) and restores it; a changed bed shape recomputes it
//! (`PartPlate.cpp:8370-8392`).

use ares_core::{ConfigOverrides, PlaterSession, ProfileSliceRequest};

const PROJECT: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");
const LARGE: &str = r#"{"type":"machine","name":"large-machine","from":"system","instantiation":"true","printer_model":"SyntheticCube","printer_variant":"0.4","nozzle_diameter":[0.4],"printable_area":["0x0","256x0","256x256","0x256"],"printable_height":256}"#;
const SMALL: &str = r#"{"type":"machine","name":"small-machine","from":"system","instantiation":"true","printer_model":"SyntheticCube","printer_variant":"0.4","nozzle_diameter":[0.4],"printable_area":["0x0","180x0","180x180","0x180"],"printable_height":180}"#;
const PROCESS: &str = r#"{"type":"process","name":"current-process","from":"system","instantiation":"true","layer_height":"0.27"}"#;
const FILAMENT: &str = r#"{"type":"filament","name":"current-filament","from":"system","instantiation":"true","filament_diameter":[1.75]}"#;

fn catalog() -> String {
    format!(
        r#"{{"vendors":[{{"id":"SyntheticCurrent","index":{{"name":"SyntheticCurrent","machine_model_list":[{{"name":"SyntheticCube","sub_path":"model.json"}}],"machine_list":[{{"sub_path":"large.json"}},{{"sub_path":"small.json"}}],"process_list":[{{"sub_path":"process.json"}}],"filament_list":[{{"sub_path":"filament.json"}}]}},"files":{{"model.json":{{"name":"SyntheticCube","nozzle_diameter":"0.4"}},"large.json":{LARGE},"small.json":{SMALL},"process.json":{PROCESS},"filament.json":{FILAMENT}}}}}],"imports":[]}}"#
    )
}

fn apply(session: &mut PlaterSession, catalog: &str, machine: &str) -> bool {
    let selection = format!(
        r#"{{"machine":"{machine}","process":"current-process","filaments":["current-filament"]}}"#
    );
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename: "clone-single.3mf",
        catalog_json: catalog,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    };
    session.apply_config_change(request).unwrap()
}

fn move_x(session: &mut PlaterSession, x: f64) {
    let offset = session.instance_transform(0, 0).unwrap().to_column_major();
    session
        .translate_instance(0, 0, [x - offset[12], 100.0 - offset[13], 0.0])
        .unwrap();
}

fn fresh(catalog: &str) -> PlaterSession {
    let mut session = PlaterSession::load(PROJECT.to_vec()).unwrap();
    assert!(apply(&mut session, catalog, "large-machine"));
    session
}

#[test]
fn snapshot_recomputes_outside_after_a_bed_switch_and_keeps_it_without_one() {
    let catalog = catalog();

    // No bed switch: a snapshot taken while the object really is outside comes
    // back with its stored outside flag after the object moved inside.
    let mut session = fresh(&catalog);
    move_x(&mut session, 178.0);
    assert!(apply(&mut session, &catalog, "small-machine"));
    assert_eq!(session.plates()[0].outside, vec![(0, 0)]);
    let stored = session.snapshot();
    move_x(&mut session, 50.0);
    assert!(session.plates()[0].outside.is_empty());
    session.load_snapshot(&stored);
    assert_eq!(session.plates()[0].outside, vec![(0, 0)]);

    // A bed switch while the snapshot is outside: loading it recomputes the flag
    // with the current bed shape.
    let mut session = fresh(&catalog);
    move_x(&mut session, 178.0);
    assert!(session.plates()[0].outside.is_empty());
    let before_printer = session.snapshot();
    assert!(apply(&mut session, &catalog, "small-machine"));
    assert_eq!(session.plates()[0].outside, vec![(0, 0)]);
    session.load_snapshot(&before_printer);
    let undone = session.plates();
    assert_eq!(undone[0].size, (256, 256, 256));
    assert_eq!(undone[0].shape, ([0.0, 0.0], [180.0, 180.0]));
    assert_eq!(undone[0].outside, vec![(0, 0)]);
}

fn move_to(session: &mut PlaterSession, x: f64, y: f64) {
    let offset = session.instance_transform(0, 0).unwrap().to_column_major();
    session
        .translate_instance(0, 0, [x - offset[12], y - offset[13], 0.0])
        .unwrap();
}

fn plate_of(session: &PlaterSession, key: (usize, usize)) -> Option<usize> {
    session
        .plates()
        .iter()
        .position(|plate| plate.instances.contains(&key))
}

#[test]
fn moving_an_instance_refreshes_its_outside_flag_and_plate() {
    let catalog = catalog();
    let mut session = fresh(&catalog);

    move_to(&mut session, 255.0, 100.0);
    assert_eq!(session.plates()[0].outside, vec![(0, 0)]);
    move_to(&mut session, 100.0, 100.0);
    assert!(session.plates()[0].outside.is_empty());
    move_to(&mut session, 255.0, 100.0);
    assert_eq!(session.plates()[0].outside, vec![(0, 0)]);

    move_to(&mut session, 100.0, 100.0);
    session.add_plate().unwrap();
    let origin = session.plates()[1].origin;
    move_to(&mut session, origin[0] + 100.0, origin[1] + 100.0);
    assert_eq!(plate_of(&session, (0, 0)), Some(1));
    assert!(session.plates()[0].outside.is_empty());
    assert!(session.plates()[1].outside.is_empty());
    move_to(&mut session, origin[0] + 255.0, origin[1] + 100.0);
    assert_eq!(plate_of(&session, (0, 0)), Some(1));
    assert_eq!(session.plates()[1].outside, vec![(0, 0)]);
}
