//! "Scale to build volume" for several selected instances (`Selection::scale_to_fit_print_volume`,
//! `Selection.cpp:1489-1588`): one joint factor and one joint move.

use ares_core::{CoordinateType, PlaterSession, SelectionKey};

const LIST: &[u8] = include_bytes!("../../../tests/parity/object-list-range/list.3mf");
const BED: [f64; 3] = [250.0, 2000.0, 250.0];

fn keys(entries: &[(usize, usize, &[usize])]) -> Vec<SelectionKey> {
    entries
        .iter()
        .flat_map(|&(object, instance, volumes)| {
            volumes.iter().map(move |&volume| SelectionKey {
                object,
                volume,
                instance,
            })
        })
        .collect()
}

fn check(session: &mut PlaterSession, entries: &[(usize, usize, &[usize])]) {
    let instances: Vec<(usize, usize)> = entries.iter().map(|&(o, i, _)| (o, i)).collect();
    let selection_keys = keys(entries);
    let before = session
        .selection_geometry(&selection_keys, CoordinateType::World)
        .unwrap();
    let centres_before: Vec<[f64; 3]> = entries
        .iter()
        .map(|&entry| {
            let one = [entry];
            session
                .selection_geometry(&keys(&one), CoordinateType::World)
                .unwrap()
                .center
        })
        .collect();
    let s = (0..3)
        .map(|axis| BED[axis] / (before.size[axis] + 0.02))
        .fold(f64::INFINITY, f64::min);

    session.scale_to_fit(&instances).unwrap();
    let after = session
        .selection_geometry(&selection_keys, CoordinateType::World)
        .unwrap();
    let centres_after: Vec<[f64; 3]> = entries
        .iter()
        .map(|&entry| {
            let one = [entry];
            session
                .selection_geometry(&keys(&one), CoordinateType::World)
                .unwrap()
                .center
        })
        .collect();

    for axis in 0..3 {
        assert!(
            (after.size[axis] - before.size[axis] * s).abs() < 1e-3,
            "size axis {axis}: {} vs {}",
            after.size[axis],
            before.size[axis] * s
        );
    }
    assert!(
        (after.center[0] - 0.5 * BED[0]).abs() < 1e-3,
        "{:?}",
        after.center
    );
    assert!(
        (after.center[1] - 0.5 * BED[1]).abs() < 1e-3,
        "{:?}",
        after.center
    );
    assert!(
        (after.center[2] - 0.5 * after.size[2]).abs() < 1e-3,
        "low z"
    );
    let distance_before = ((centres_before[1][0] - centres_before[0][0]).powi(2)
        + (centres_before[1][1] - centres_before[0][1]).powi(2)
        + (centres_before[1][2] - centres_before[0][2]).powi(2))
    .sqrt();
    let distance_after = ((centres_after[1][0] - centres_after[0][0]).powi(2)
        + (centres_after[1][1] - centres_after[0][1]).powi(2)
        + (centres_after[1][2] - centres_after[0][2]).powi(2))
    .sqrt();
    assert!(
        (distance_after - distance_before * s).abs() < 1e-3,
        "{distance_after} vs {}",
        distance_before * s
    );
}

#[test]
fn scale_to_fit_scales_two_objects_together() {
    let mut session = PlaterSession::load(LIST.to_vec()).unwrap();
    check(&mut session, &[(0, 0, &[0]), (1, 0, &[0, 1])]);
}

#[test]
fn scale_to_fit_scales_two_copies_of_one_object_together() {
    let mut session = PlaterSession::load(LIST.to_vec()).unwrap();
    session.increase_instances(0, 1).unwrap();
    check(&mut session, &[(0, 0, &[0]), (0, 1, &[0])]);
}
