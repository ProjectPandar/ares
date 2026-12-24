//! `Selection::center` ends in `GLCanvas3D::do_move` (`Selection.cpp:539-551`), whose
//! scene-wide Auto-Drop loop grounds every floating object, selected or not.

use ares_core::PlaterSession;

const TWO_AUTO: &[u8] = include_bytes!("../../../tests/parity/planar-cut/drop-two-auto.3mf");

#[test]
fn centering_another_object_grounds_a_floating_auto_drop_object() {
    let mut session = PlaterSession::load(TWO_AUTO.to_vec()).unwrap();
    assert_eq!(instance_z(&session, 0), 26.0);
    assert_eq!(instance_z(&session, 1), 31.0);
    session.center_objects(&[0]).unwrap();
    assert_eq!(instance_z(&session, 0), 6.0);
    assert_eq!(instance_z(&session, 1), 6.0);
}

fn instance_z(session: &PlaterSession, object: usize) -> f64 {
    session
        .instance_transform(object, 0)
        .unwrap()
        .to_column_major()[14]
}
