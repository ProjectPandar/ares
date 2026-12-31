//! `docs/architecture/web-plate-assemble.md`: Assemble (`ObjectList::merge(true)`).

use std::io::{Cursor, Read};

use ares_core::{
    Clipboard, ConfigOverrides, CutDowel, CutDowelShape, FilamentTarget, PlaterSession,
    ProjectVolumeType, SliceError,
};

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
/// Two objects with wall_loops 3 (upper id 2) and 5 (lower id 4) and distinct part names.
const ORDER: &[u8] = include_bytes!("../../../tests/parity/planar-cut/assemble-order.3mf");
/// Object A = part + modifier, object B = one part with extruder 2.
const FILAMENT_MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/assemble-filament-modifier.3mf");
/// Object A = part + support blocker, object B = one part with extruder 2.
const FILAMENT_BLOCKER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/assemble-filament-blocker.3mf");
const CUBE_STL: &[u8] = include_bytes!("../../../tests/parity/cube10.stl");
/// Object 1 has layer range 5..8 (0.3), object 2 has 2..6 (0.15).
const LAYER_RANGES_OVERLAP: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/assemble-layer-ranges.3mf");
/// Three objects ids 2, 3, 4; deleted object id 4 has wall_loops 5.
const DELETED_ID: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/assemble-deleted-id.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

fn stl_session(files: &[(&str, &[u8])], merge_files: bool, auto_drop: bool) -> PlaterSession {
    let catalog = r#"{"vendors":[{"id":"Acme","index":{"name":"Acme","machine_model_list":[{"name":"A1","sub_path":"model.json"}],"machine_list":[{"sub_path":"machine.json"}],"process_list":[{"sub_path":"process.json"}],"filament_list":[{"sub_path":"filament.json"}]},"files":{"model.json":{"name":"A1","nozzle_diameter":"0.4"},"machine.json":{"type":"machine","name":"A1","from":"system","instantiation":"true","printer_model":"A1","printer_variant":"0.4","nozzle_diameter":[0.4],"printable_area":["0x0","256x0","256x256","0x256"]},"process.json":{"type":"process","name":"Standard","from":"system","instantiation":"true","layer_height":"0.2"},"filament.json":{"type":"filament","name":"PLA","from":"system","instantiation":"true","filament_diameter":[1.75]}}}],"imports":[]}"#;
    let selection = r#"{"machine":"A1","process":"Standard","filaments":["PLA"]}"#;
    let overrides = ConfigOverrides::default();
    let request = ares_core::ProfileSliceRequest {
        filename: files[0].0,
        catalog_json: catalog,
        selection_json: selection,
        plate: Some(1),
        overrides: &overrides,
        placement: ares_core::Placement::Center,
    };
    let mut session = PlaterSession::load_empty_with_profiles(request).unwrap();
    let loaded = files
        .iter()
        .map(|(name, bytes)| {
            (
                ares_core::read_model_file(name, bytes).unwrap(),
                ares_core::ModelFileDecisions::default(),
            )
        })
        .collect();
    let prepared = session
        .prepare_geometry_files(loaded, merge_files, auto_drop)
        .unwrap();
    let answers = vec![false; prepared.questions().len()];
    session.add_geometry_files(prepared, answers).unwrap();
    session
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

fn saved_model_settings(session: &PlaterSession) -> String {
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(saved)).unwrap();
    let mut settings = String::new();
    archive
        .by_name("Metadata/model_settings.config")
        .unwrap()
        .read_to_string(&mut settings)
        .unwrap();
    settings
}

#[test]
fn object_rows_merge_in_list_order_so_the_first_object_wins() {
    let mut session = load(ORDER);
    // The browser may pass the clicked lower row before the upper row.
    session.assemble(&[1, 0], &[]).unwrap();
    let assembly = &session.project().objects()[0];
    let options = session.project().object_options(0);
    assert_eq!(options.get("wall_loops").map(String::as_str), Some("3"));
    assert_eq!(
        assembly
            .volumes()
            .iter()
            .map(|volume| volume.name())
            .collect::<Vec<_>>(),
        vec!["upper-part", "lower-part"]
    );
}

#[test]
fn filament_applies_after_each_member_sort() {
    let mut modifier = load(FILAMENT_MODIFIER);
    modifier.assemble(&[0, 1], &[]).unwrap();
    let volumes = modifier.project().objects()[0].volumes();
    assert_eq!(
        volumes
            .iter()
            .map(|volume| volume.volume_type())
            .collect::<Vec<_>>(),
        vec![
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::ParameterModifier,
        ]
    );
    assert_eq!(
        volumes
            .iter()
            .map(|volume| volume.filament())
            .collect::<Vec<_>>(),
        vec![Some(1), Some(2), Some(2)]
    );

    let mut blocker = load(FILAMENT_BLOCKER);
    blocker.assemble(&[0, 1], &[]).unwrap();
    let volumes = blocker.project().objects()[0].volumes();
    assert_eq!(
        volumes
            .iter()
            .map(|volume| volume.volume_type())
            .collect::<Vec<_>>(),
        vec![
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::SupportBlocker,
        ]
    );
    assert_eq!(
        volumes
            .iter()
            .map(|volume| volume.filament())
            .collect::<Vec<_>>(),
        vec![Some(1), Some(2), Some(2)]
    );
}

#[test]
fn a_single_part_keeps_its_own_extruder_when_its_object_has_none() {
    let files = [("first.stl", CUBE_STL), ("second.stl", CUBE_STL)];
    let mut session = stl_session(&files, false, true);
    let object = &session.project().objects()[0];
    assert_eq!(object.filament(), None);
    let part = FilamentTarget {
        object: object.id(),
        volume: Some(object.volumes()[0].id()),
    };
    session.set_filament(&[part], (2, 2)).unwrap();
    session.assemble(&[0, 1], &[]).unwrap();
    let volumes = session.project().objects()[0].volumes();
    assert_eq!(
        volumes
            .iter()
            .map(|volume| volume.filament())
            .collect::<Vec<_>>(),
        vec![Some(2), None]
    );
}

#[test]
fn overlapping_layer_ranges_are_stored_sorted_by_bounds() {
    let mut session = load(LAYER_RANGES_OVERLAP);
    session.assemble(&[0, 1], &[]).unwrap();
    let ranges = session.project().objects()[0].layer_config_ranges();
    assert_eq!(
        ranges
            .iter()
            .map(|range| (range.min_z(), range.max_z()))
            .collect::<Vec<_>>(),
        vec![(2.0, 6.0), (5.0, 8.0)]
    );
}

#[test]
fn deleting_the_highest_object_does_not_reuse_its_loaded_settings() {
    let fixture = DELETED_ID;
    let mut assemble = load(fixture);
    assemble.delete_object(2).unwrap();
    assemble.assemble(&[0, 1], &[]).unwrap();
    assert_eq!(
        assemble
            .project()
            .objects()
            .iter()
            .map(|object| object.id())
            .collect::<Vec<_>>(),
        vec![5]
    );
    let settings = saved_model_settings(&assemble);
    assert!(!settings.contains("wall_loops"));

    let mut paste = load(fixture);
    paste.delete_object(2).unwrap();
    let mut clipboard = Clipboard::default();
    paste.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    paste.paste_objects(&clipboard).unwrap();
    assert_eq!(
        paste
            .project()
            .objects()
            .iter()
            .map(|object| object.id())
            .collect::<Vec<_>>(),
        vec![2, 3, 5]
    );
    let settings = saved_model_settings(&paste);
    assert!(!settings.contains("wall_loops"));

    let mut clone = load(fixture);
    clone.delete_object(2).unwrap();
    let mut clipboard = Clipboard::default();
    clone
        .clone_objects(&[(0, 0)], 1, None, &mut clipboard)
        .unwrap();
    assert_eq!(
        clone
            .project()
            .objects()
            .iter()
            .map(|object| object.id())
            .collect::<Vec<_>>(),
        vec![2, 3, 5]
    );
    let settings = saved_model_settings(&clone);
    assert!(!settings.contains("wall_loops"));
}
