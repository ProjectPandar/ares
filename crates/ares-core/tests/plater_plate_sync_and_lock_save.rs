//! Plate membership sync on center/split and lock persistence across `save_project`
//! (`Selection.cpp:539-551`, `GLCanvas3D.cpp:5745-5774`, `bbs_3mf.cpp:8445`,
//! `Plater.cpp:10987-11045`, `PartPlate.cpp:7253-7385`).

use ares_core::{ConfigOverrides, PlaterSession};

const TWO_PLATES: &[u8] =
    include_bytes!("../../../tests/parity/custom-gcode-overview/two-plates.3mf");
const DISCONNECTED: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-disconnected.3mf");

#[test]
fn center_objects_across_plates_updates_plate_membership_and_spiral_mode() {
    let mut session = PlaterSession::load(TWO_PLATES.to_vec()).unwrap();
    assert_eq!(session.plates()[0].instances, vec![(0, 0)]);
    assert_eq!(session.plates()[1].instances, vec![(1, 0)]);

    session.set_plate_spiral_mode(1, Some(true)).unwrap();
    session.select_plate(1).unwrap();
    session.center_objects(&[0]).unwrap();

    let plates = session.plates();
    assert!(
        plates[0].instances.is_empty(),
        "plate 0 must drop the centered object: {:?}",
        plates[0].instances
    );
    assert_eq!(plates[1].instances, vec![(0, 0), (1, 0)]);
    assert_eq!(
        session.take_spiral_vase_notices().len(),
        1,
        "centering onto a spiral-mode plate notifies the moved object"
    );
}

#[test]
fn lock_plate_persists_across_save_project_and_reload() {
    let mut session = PlaterSession::load(TWO_PLATES.to_vec()).unwrap();
    session.lock_plate(0, true).unwrap();
    session.add_plate().unwrap();
    session.lock_plate(2, true).unwrap();

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reloaded = PlaterSession::load(saved).unwrap();
    assert!(reloaded.is_plate_locked(0).unwrap());
    assert!(!reloaded.is_plate_locked(1).unwrap());
    assert!(reloaded.is_plate_locked(2).unwrap());

    reloaded.lock_plate(0, false).unwrap();
    let unlocked = reloaded.save_project(&ConfigOverrides::default()).unwrap();
    let final_session = PlaterSession::load(unlocked).unwrap();
    assert!(!final_session.is_plate_locked(0).unwrap());
    assert!(final_session.is_plate_locked(2).unwrap());
}

#[test]
fn split_to_objects_places_each_result_instance_zero_on_a_single_plate() {
    let mut session = PlaterSession::load(DISCONNECTED.to_vec()).unwrap();
    session.add_plate().unwrap();
    // Scale X so the two disconnected shells span across the gap between plate 0 and plate 1:
    // before split the combined object intersects plate 0, while after split the right shell
    // lands exclusively on plate 1.
    session.scale_instance(0, 0, [8.0, 1.0, 1.0]).unwrap();
    let stride = session.plates()[1].origin[0];
    let current_x = session.instance_transform(0, 0).unwrap().to_column_major()[12];
    session
        .translate_instance(0, 0, [stride - 10.0 - current_x, 0.0, 0.0])
        .unwrap();
    assert_eq!(session.plates()[0].instances, vec![(0, 0)]);

    session.split_to_objects(0, false).unwrap();
    let plates = session.plates();
    let unprintable = session.unprintable_instances();
    assert!(
        !plates[1].instances.is_empty(),
        "right shell should land on plate 1 after splitting across the plate gap; plates={plates:?}"
    );
    for object in 0..session.project().objects().len() {
        let key = (object, 0);
        let memberships = plates
            .iter()
            .filter(|plate| plate.instances.contains(&key))
            .count()
            + usize::from(unprintable.contains(&key));
        assert_eq!(
            memberships, 1,
            "split result {key:?} must belong to exactly one plate/unprintable bucket; plates={plates:?} unprintable={unprintable:?}"
        );
    }
}
