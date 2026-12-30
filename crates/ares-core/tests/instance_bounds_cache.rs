//! `ModelObject::instance_bounding_box` (`Model.cpp:1778-1796`) exact f64 bounds
//! through cached local mesh bounds for axis-aligned transforms and the vertex
//! fallback for general rotations.

use ares_core::PlaterSession;

const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/align-front-two-objects.3mf");

fn offset(session: &PlaterSession) -> [f64; 3] {
    let matrix = session.instance_transform(0, 0).unwrap().to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

#[test]
fn rotated_bounds_center_to_the_same_point_on_a_second_center() {
    let mut session = PlaterSession::load(TWO_OBJECTS.to_vec()).unwrap();
    session.rotate_instance(0, 0, [0.41, 0.27, 0.63]).unwrap();
    let before = offset(&session);
    session.center_objects(&[0]).unwrap();
    let centered = offset(&session);
    assert_ne!(before, centered);
    session.center_objects(&[0]).unwrap();
    assert_eq!(offset(&session), centered);
}
