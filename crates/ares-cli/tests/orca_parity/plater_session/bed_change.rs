//! Undo and redo after a printer change (`PartPlateList::serialize`,
//! `PartPlate.hpp:1139-1145`; `UndoRedo.cpp:1033-1040`;
//! `PartPlate::rebuild_plates_after_deserialize`, `PartPlate.cpp:8370-8392`):
//! the snapshot restores the old plate size and origins, while the current
//! printer's shape and areas stay selected.

use ares_core::{ConfigOverrides, PlaterSession, ProfileSliceRequest};

use super::load;
use crate::runner::repo_root;

const SINGLE: &str = "tests/parity/orca_cli_ender3.3mf";
const MACHINE: &str = r#"{"type":"machine","name":"large-machine","from":"system","instantiation":"true","printer_model":"SyntheticCube","printer_variant":"0.4","nozzle_diameter":[0.4],"printable_area":["0x0","256x0","256x256","0x256"],"printable_height":256}"#;
const SMALL: &str = r#"{"type":"machine","name":"small-machine","from":"system","instantiation":"true","printer_model":"SyntheticCube","printer_variant":"0.4","nozzle_diameter":[0.4],"printable_area":["0x0","180x0","180x180","0x180"],"printable_height":180}"#;
const PROCESS: &str = r#"{"type":"process","name":"current-process","from":"system","instantiation":"true","layer_height":"0.27"}"#;
const FILAMENT: &str = r#"{"type":"filament","name":"current-filament","from":"system","instantiation":"true","filament_diameter":[1.75]}"#;

fn catalog() -> String {
    format!(
        r#"{{"vendors":[{{"id":"SyntheticCurrent","index":{{"name":"SyntheticCurrent","machine_model_list":[{{"name":"SyntheticCube","sub_path":"model.json"}}],"machine_list":[{{"sub_path":"large.json"}},{{"sub_path":"small.json"}}],"process_list":[{{"sub_path":"process.json"}}],"filament_list":[{{"sub_path":"filament.json"}}]}},"files":{{"model.json":{{"name":"SyntheticCube","nozzle_diameter":"0.4"}},"large.json":{MACHINE},"small.json":{SMALL},"process.json":{PROCESS},"filament.json":{FILAMENT}}}}}],"imports":[]}}"#
    )
}

fn apply(session: &mut PlaterSession, catalog: &str, machine: &str) -> bool {
    let selection = format!(
        r#"{{"machine":"{machine}","process":"current-process","filaments":["current-filament"]}}"#
    );
    let overrides = ConfigOverrides::default();
    let request = ProfileSliceRequest {
        filename: "cube.3mf",
        catalog_json: catalog,
        selection_json: &selection,
        plate: None,
        overrides: &overrides,
        placement: ares_core::Placement::None,
    };
    session.apply_config_change(request).unwrap()
}

#[test]
fn undo_after_a_printer_change_keeps_the_current_bed_shape() {
    let catalog = catalog();
    let mut session = load(SINGLE);
    assert!(apply(&mut session, &catalog, "large-machine"));
    let offset = session.instance_transform(0, 0).unwrap().to_column_major();
    session
        .translate_instance(0, 0, [240.0 - offset[12], 240.0 - offset[13], 0.0])
        .unwrap();
    let large = session.plates();
    assert_eq!(large[0].size, (256, 256, 256));
    assert_eq!(large[0].shape, ([0.0, 256.0], [0.0, 256.0]));
    assert!(large[0].outside.is_empty());

    let before_printer = session.snapshot();
    assert!(apply(&mut session, &catalog, "small-machine"));
    let small = session.plates();
    assert_eq!(small[0].size, (180, 180, 180));
    assert_eq!(small[0].shape, ([0.0, 180.0], [0.0, 180.0]));
    assert_eq!(small[0].outside, vec![(0, 0)]);
    let after_printer = session.snapshot();

    session.load_snapshot(&before_printer);
    let undone = session.plates();
    assert_eq!(undone[0].size, (256, 256, 256));
    assert_eq!(undone[0].origin, large[0].origin);
    assert_eq!(undone[0].shape, ([0.0, 180.0], [0.0, 180.0]));
    assert_eq!(undone[0].outside, vec![(0, 0)]);

    session.load_snapshot(&after_printer);
    let redone = session.plates();
    assert_eq!(redone[0].size, (180, 180, 180));
    assert_eq!(redone[0].origin, small[0].origin);
    assert_eq!(redone[0].shape, ([0.0, 180.0], [0.0, 180.0]));
    assert_eq!(redone[0].outside, vec![(0, 0)]);
    let _ = repo_root();
}
