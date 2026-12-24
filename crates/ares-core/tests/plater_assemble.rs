//! `docs/architecture/web-plate-assemble.md`: Assemble (`ObjectList::merge(true)`).

use ares_core::{CutDowel, CutDowelShape, PlaterSession, SliceError};

/// Two 50 x 14 x 12 prisms at (80, 50, 6) and (200, 80, 6) on a 270 x 270 bed.
const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/align-front-two-objects.3mf");
/// One prism with two instances: first (80, 50, 6), second (200, 80, 6).
const TWO_INSTANCE: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/clone-two-instance.3mf");
/// Three objects with layer ranges; the first two share bounds 0.3..0.6 with different heights.
const LAYER_RANGES: &[u8] =
    include_bytes!("../../../tests/parity/object-layer-profiles/transform-group-ranges.3mf");
/// Ender-3 cube at (110, 110, 5).
const CUBE: &[u8] = include_bytes!("../../../tests/parity/orca_cli_ender3.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

fn offset(session: &PlaterSession, object: usize, instance: usize) -> [f64; 3] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

fn world_bbox(session: &PlaterSession, object: usize) -> ([f64; 3], [f64; 3]) {
    let item = &session.project().objects()[object];
    let instance = item.instances()[0].transform();
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for volume in item.volumes() {
        if volume.volume_type() != ares_core::ProjectVolumeType::ModelPart {
            continue;
        }
        let matrix = instance.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let point = matrix.transform_point(*vertex);
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        }
    }
    (min, max)
}

#[test]
fn assembling_two_objects_bakes_placement_and_recenters_the_assembly() {
    let mut session = load(TWO_OBJECTS);
    session.assemble(&[0, 1], &[]).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    let assembly = &session.project().objects()[0];
    assert_eq!(assembly.name(), "Assembly");
    assert_eq!(assembly.instances().len(), 1);
    assert_eq!(assembly.volumes().len(), 2);
    // World box union x 55..225, y 43..87, z 0..12 -> center (140, 65, 6).
    assert_eq!(offset(&session, 0, 0), [140.0, 65.0, 6.0]);
    // Geometry keeps its world placement: volumes remain at the original union.
    let (min, max) = world_bbox(&session, 0);
    assert_eq!(min, [55.0, 43.0, 0.0]);
    assert_eq!(max, [225.0, 87.0, 12.0]);
    // The assembly instance is on the current plate; the sources are gone.
    assert_eq!(session.plates()[0].instances, vec![(0, 0)]);
}

#[test]
fn instance_selection_merges_only_chosen_instances() {
    let mut session = load(TWO_INSTANCE);
    session.assemble(&[], &[(0, 1)]).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    assert_eq!(session.project().objects()[0].instances().len(), 1);
    assert_eq!(offset(&session, 0, 0), [80.0, 50.0, 6.0]);
    let assembly = &session.project().objects()[1];
    assert_eq!(assembly.name(), "Assembly");
    assert_eq!(assembly.instances().len(), 1);
    assert_eq!(assembly.volumes().len(), 1);
    assert_eq!(offset(&session, 1, 0), [200.0, 80.0, 6.0]);
    let (min, max) = world_bbox(&session, 1);
    assert_eq!(min, [175.0, 73.0, 0.0]);
    assert_eq!(max, [225.0, 87.0, 12.0]);

    // Selecting both copies removes the source object and merges both placements.
    let mut both = load(TWO_INSTANCE);
    both.assemble(&[], &[(0, 0), (0, 1)]).unwrap();
    assert_eq!(both.project().objects().len(), 1);
    assert_eq!(both.project().objects()[0].volumes().len(), 2);
    assert_eq!(offset(&both, 0, 0), [140.0, 65.0, 6.0]);
    let (min, max) = world_bbox(&both, 0);
    assert_eq!(min, [55.0, 43.0, 0.0]);
    assert_eq!(max, [225.0, 87.0, 12.0]);

    // An object row without instance rows uses only its first instance's transform.
    let mut row = load(TWO_INSTANCE);
    row.assemble(&[0], &[]).unwrap();
    assert_eq!(row.project().objects().len(), 1);
    assert_eq!(row.project().objects()[0].volumes().len(), 1);
    assert_eq!(offset(&row, 0, 0), [80.0, 50.0, 6.0]);
}

#[test]
fn object_settings_merge_first_wins_and_off_flags_propagate() {
    let mut session = load(TWO_OBJECTS);
    session
        .set_object_option(0, "wall_loops", Some("3"))
        .unwrap();
    session
        .set_object_option(1, "wall_loops", Some("5"))
        .unwrap();
    session
        .set_object_option(1, "sparse_infill_density", Some("20%"))
        .unwrap();
    session.set_printable(&[1], false).unwrap();
    session.set_auto_drop(&[0], false).unwrap();
    session.assemble(&[0, 1], &[]).unwrap();
    let options = session.project().object_options(0);
    assert_eq!(options.get("wall_loops").map(String::as_str), Some("3"));
    assert_eq!(
        options.get("sparse_infill_density").map(String::as_str),
        Some("20%")
    );
    let assembly = &session.project().objects()[0];
    assert!(!assembly.instances()[0].printable());
    assert!(!assembly.instances()[0].auto_drop());
}

#[test]
fn layer_ranges_keep_the_first_range_for_equal_bounds() {
    let mut session = load(LAYER_RANGES);
    session.assemble(&[0, 1, 2], &[]).unwrap();
    assert_eq!(session.project().objects().len(), 1);
    let ranges = session.project().objects()[0].layer_config_ranges();
    assert_eq!(ranges.len(), 1);
    assert_eq!((ranges[0].min_z(), ranges[0].max_z()), (0.3, 0.6));
}

#[test]
fn assemble_refuses_invalid_selection_and_cut_objects() {
    let mut session = load(TWO_OBJECTS);
    assert!(matches!(
        session.assemble(&[], &[]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.assemble(&[9], &[]),
        Err(SliceError::InvalidInput(_))
    ));
    assert!(matches!(
        session.assemble(&[], &[(0, 9)]),
        Err(SliceError::InvalidInput(_))
    ));

    let mut cut = load(CUBE);
    cut.cut_with_dowel(
        (0, 0),
        5.0,
        CutDowel {
            center: [110.0, 110.0],
            radius: 1.0,
            depth_per_side: 1.0,
            radius_tolerance: 0.1,
            height_tolerance: 0.1,
            shape: CutDowelShape::Square,
            z_angle: 0.0,
        },
    )
    .unwrap();
    assert!(cut.project().objects().iter().any(|object| object.is_cut()));
    let objects = (0..cut.project().objects().len()).collect::<Vec<_>>();
    assert!(matches!(
        cut.assemble(&objects, &[]),
        Err(SliceError::InvalidInput(_))
    ));
}
