//! `Plater::priv::split_object` (`Plater.cpp:11018-11029`) prompt condition and
//! `load_model_objects` (`Plater.cpp:10382-10391`) for both answers.

use ares_core::PlaterSession;

const FLOATING_AUTO: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-floating-auto.3mf");
const FLOATING_OFF: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-floating-off.3mf");
const FLOATING_SECOND: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-floating-second.3mf");
const FLOATING_LOW: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-floating-low.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

/// The window load grounds auto-drop objects; lift the object 0.06 mm to
/// exercise the split prompt on a floating object.
fn floating_auto() -> PlaterSession {
    let mut session = load(FLOATING_AUTO);
    session.set_auto_drop(&[0], false).unwrap();
    session.translate_instance(0, 0, [0.0, 0.0, 0.06]).unwrap();
    session.set_auto_drop(&[0], true).unwrap();
    session
}

fn instance_min_z(session: &PlaterSession, object: usize, instance: usize) -> f64 {
    let item = &session.project().objects()[object];
    let matrix = item.instances()[instance].transform();
    let mut min_z = f64::INFINITY;
    for volume in item
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ares_core::ProjectVolumeType::ModelPart)
    {
        let world = matrix.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            min_z = min_z.min(world.transform_point(*vertex).z);
        }
    }
    min_z
}

fn assert_all_grounded_or_floating(session: &PlaterSession, floating: bool) {
    assert_eq!(session.project().objects().len(), 3);
    for (index, object) in session.project().objects().iter().enumerate() {
        for (instance, _) in object.instances().iter().enumerate() {
            let min_z = instance_min_z(session, index, instance);
            if floating {
                assert!(
                    (min_z - 0.06).abs() < 1e-6,
                    "object {index} instance {instance}: {min_z}"
                );
            } else {
                assert!(
                    min_z.abs() < 1e-6,
                    "object {index} instance {instance}: {min_z}"
                );
            }
        }
    }
}

fn all_auto_drop(session: &PlaterSession) -> bool {
    session.project().objects().iter().all(|object| {
        object
            .instances()
            .iter()
            .all(|instance| instance.auto_drop())
    })
}

#[test]
fn prompt_query_uses_instance_zero_and_sinking_min_z_threshold() {
    let mut auto = floating_auto();
    assert!(auto.would_split_leave_floating_parts(0).unwrap());

    let mut off = load(FLOATING_OFF);
    assert!(!off.would_split_leave_floating_parts(0).unwrap());

    let mut second = load(FLOATING_SECOND);
    assert!(!second.would_split_leave_floating_parts(0).unwrap());

    let mut low = load(FLOATING_LOW);
    assert!(!low.would_split_leave_floating_parts(0).unwrap());
}

#[test]
fn split_to_objects_reuses_the_prompt_query_components() {
    let mut session = floating_auto();
    assert!(session.would_split_leave_floating_parts(0).unwrap());
    session.split_to_objects(0, true).unwrap();
    assert!(!all_auto_drop(&session));
    assert_all_grounded_or_floating(&session, true);
}

#[test]
fn split_to_objects_yes_disables_auto_drop_and_keeps_floating_z() {
    let mut session = floating_auto();
    session.split_to_objects(0, true).unwrap();
    assert!(!all_auto_drop(&session));
    assert_all_grounded_or_floating(&session, true);
}

#[test]
fn split_to_objects_no_grounds_floating_results() {
    let mut session = load(FLOATING_AUTO);
    session.split_to_objects(0, false).unwrap();
    assert!(all_auto_drop(&session));
    assert_all_grounded_or_floating(&session, false);
}

#[test]
fn split_to_objects_grounds_when_the_source_object_auto_drop_is_off() {
    let mut session = load(FLOATING_OFF);
    session.split_to_objects(0, false).unwrap();
    assert!(all_auto_drop(&session));
    assert_all_grounded_or_floating(&session, false);
}

#[test]
fn split_to_objects_checks_only_the_first_instance_for_grounding() {
    let mut session = load(FLOATING_SECOND);
    session.split_to_objects(0, false).unwrap();
    assert!(all_auto_drop(&session));
    assert_eq!(session.project().objects().len(), 3);
    for (index, object) in session.project().objects().iter().enumerate() {
        assert_eq!(object.instances().len(), 2);
        assert!(
            instance_min_z(&session, index, 0).abs() < 1e-6,
            "object {index}"
        );
        // Result instance 1 keeps its 0.06 float because ensure_on_bed measures instance 0.
        assert!(
            (instance_min_z(&session, index, 1) - 0.06).abs() < 1e-6,
            "object {index}"
        );
    }
}
