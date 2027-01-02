//! Selection-level Drop (`docs/architecture/2026-12-12-plater-drop.md`): the saved project
//! after dropping several objects or a part slices like Native.

use ares_core::{ConfigOverrides, PlaterSession};

use super::{assert_oracle_like_native, load};

const TWO_GROUNDED: &str = "tests/parity/planar-cut/drop-two-grounded.3mf";
const TWO_AUTO: &str = "tests/parity/planar-cut/drop-two-auto.3mf";
const PARTS: &str = "tests/parity/planar-cut/drop-parts.3mf";

fn assert_saved_like_native(label: &str, session: &PlaterSession, plate: u32) {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native(label, &mut reloaded, saved, plate);
}

#[test]
fn dropping_several_objects_slices_like_native_on_the_saved_project() {
    let mut session = load(TWO_GROUNDED);
    session.drop_instances(&[(0, 0), (1, 0)]).unwrap();
    assert_eq!(
        session.instance_transform(0, 0).unwrap().to_column_major()[14],
        6.0
    );
    assert_eq!(
        session.instance_transform(1, 0).unwrap().to_column_major()[14],
        6.0
    );
    assert_saved_like_native("drop-two-objects", &session, 1);
}

#[test]
fn dropping_several_objects_with_auto_drop_slices_like_native_on_the_saved_project() {
    let mut session = load(TWO_AUTO);
    session.drop_instances(&[(0, 0), (1, 0)]).unwrap();
    assert_eq!(
        session.instance_transform(0, 0).unwrap().to_column_major()[14],
        6.0
    );
    assert_eq!(
        session.instance_transform(1, 0).unwrap().to_column_major()[14],
        6.0
    );
    assert_saved_like_native("drop-two-objects-auto", &session, 1);
}

#[test]
fn dropping_a_part_slices_like_native_on_the_saved_project() {
    let mut session = load(PARTS);
    session.drop_parts(&[(0, 0, 0)]).unwrap();
    assert_saved_like_native("drop-one-part", &session, 1);
}
