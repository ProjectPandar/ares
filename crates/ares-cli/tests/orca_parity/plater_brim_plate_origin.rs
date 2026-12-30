//! The per-object brim on a plate after the first is plate-local: upstream emits it with
//! `set_origin(0, 0)` (`GCode.cpp:6053` at v2.5.0-beta `345efec64`) and the writer subtracts the
//! plate origin from every point (`Print.cpp:4010`, `GCodeWriter.cpp:1114`). See
//! `docs/architecture/brim-plate-origin.md`.

use super::{STRIDE, assert_plate_like_native, export, load, slice_session};
use crate::runner::OrcaRunner;

/// Two 10 mm cubes on an Ender-3 with a per-object brim: object 2 with two instances, object 3 with
/// one.
const CUBES: &str = "tests/parity/byobject-perobject-multi-copy-brim/combined-brim.3mf";
/// Two cubes on separate plates with a prime tower and a brim on the second plate.
const PLATE2_TOWER: &str = "tests/parity/ordered-brim-owner/plate2-tower-brim.3mf";

#[test]
fn plater_brim_on_the_second_plate_slices_like_native() {
    let mut session = load(CUBES);
    session.add_plate().unwrap();
    session
        .translate_instance(1, 0, [STRIDE, 0.0, 0.0])
        .unwrap();
    assert_eq!(session.plates()[1].instances, vec![(1, 0)]);
    assert_plate_like_native("brim-second-plate", &mut session, 2);
}

#[test]
fn plater_brim_bottom_with_tower_on_second_plate_is_plate_local_like_native() {
    let mut session = load(PLATE2_TOWER);
    assert_eq!(session.plates().len(), 2);
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let oracle = export(&session);
    let exported = runner
        .fixture_case("plater/brim-bottom-plate2-tower", oracle)
        .unwrap();
    let case = runner.slice_selected_plate_case(&exported, 2).unwrap();
    let actual = slice_session(&mut session, 2);
    let marker = b";CENTER=110 Y=104";
    for (side, gcode) in [("native", &case.reference), ("ares", &actual)] {
        assert!(
            gcode.windows(marker.len()).any(|window| window == marker),
            "{side} missing plate-local first-layer center"
        );
    }
    crate::golden::compare_ordered_bytes_generator_only(&case.reference, &actual)
        .unwrap_or_else(|difference| panic!("brim-bottom-plate2-tower: {difference}"));
}
