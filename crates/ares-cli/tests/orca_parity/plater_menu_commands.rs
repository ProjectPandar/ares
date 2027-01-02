//! Edit menu "Duplicate Current Plate" (`PartPlateList::duplicate_plate`,
//! `PartPlate.cpp:6712-6737`): copied objects, fresh ids, plate offset and
//! saved slicing like Native.

use ares_core::{ConfigOverrides, ObjectOrder, PlaterSession};

use super::{TWO_PLATES, assert_oracle_like_native, load};

fn matrix(session: &PlaterSession, object: usize, instance: usize) -> [f64; 4] {
    let matrix = session
        .instance_transform(object, instance)
        .unwrap()
        .to_column_major();
    [matrix[12], matrix[13], matrix[14], matrix[15]]
}

#[test]
fn duplicate_current_plate_copies_objects_shifts_them_and_slices_like_native() {
    let mut session = load(TWO_PLATES);
    let before_plates = session.plates();
    let before_objects = session.project().objects().len();
    let source = before_plates[0].instances.clone();
    assert!(!source.is_empty());
    let new_index = session.duplicate_plate().unwrap();
    assert_eq!(new_index, before_plates.len());
    let after = session.plates();
    assert_eq!(after.len(), before_plates.len() + 1);
    let clones: Vec<(usize, usize)> = after[new_index].instances.clone();
    assert_eq!(clones.len(), source.len());
    let offset = [
        after[new_index].origin[0] - before_plates[0].origin[0],
        after[new_index].origin[1] - before_plates[0].origin[1],
    ];
    for (position, &(source_object, source_instance)) in source.iter().enumerate() {
        let (clone_object, clone_instance) = clones[position];
        assert_eq!(clone_object, before_objects + position);
        let original = &session.project().objects()[source_object];
        let clone = &session.project().objects()[clone_object];
        assert_eq!(clone.name(), original.name());
        assert_eq!(clone.instances().len(), original.instances().len());
        assert_eq!(clone.volumes().len(), original.volumes().len());
        assert_ne!(clone.id(), original.id());
        assert_ne!(clone.volumes()[0].id(), original.volumes()[0].id());
        let before = matrix(&session, source_object, source_instance);
        let copied = matrix(&session, clone_object, clone_instance);
        assert!((copied[0] - (before[0] + offset[0])).abs() < 1e-6);
        assert!((copied[1] - (before[1] + offset[1])).abs() < 1e-6);
        assert!((copied[2] - before[2]).abs() < 1e-6);
    }
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_oracle_like_native("duplicate-plate", &mut reopened, saved, 3);
}

#[test]
fn duplicate_current_plate_clones_once_per_instance_pair() {
    let mut session = load(TWO_PLATES);
    session.increase_instances(0, 1).unwrap();
    let before_objects = session.project().objects().len();
    let source = session.plates()[0].instances.clone();
    assert_eq!(source.len(), 2);
    let new_index = session.duplicate_plate().unwrap();
    let clones = session.plates()[new_index].instances.clone();
    assert_eq!(clones.len(), 4);
    let instances = session.project().objects()[0].instances().len();
    assert_eq!(instances, 2);
    for (position, &(object, _)) in clones.iter().enumerate() {
        assert_eq!(object, before_objects + position / instances);
    }
}

const ENDER3: &str = "tests/parity/orca_cli_ender3.3mf";
const COMPOUND: &str = "tests/parity/placeholder-max-print-z/compound.3mf";
const SAVED_CUT: &str = "tests/parity/export-stl-saved-project/saved-cut.3mf";

fn cube_stl(size: [f32; 3]) -> Vec<u8> {
    let triangles: [[[f32; 3]; 3]; 12] = [
        [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.]],
        [[0., 0., 0.], [1., 1., 0.], [0., 1., 0.]],
        [[0., 0., 1.], [1., 1., 1.], [1., 0., 1.]],
        [[0., 0., 1.], [0., 1., 1.], [1., 1., 1.]],
        [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.]],
        [[0., 0., 0.], [1., 0., 1.], [0., 0., 1.]],
        [[1., 0., 0.], [1., 1., 0.], [1., 1., 1.]],
        [[1., 0., 0.], [1., 1., 1.], [1., 0., 1.]],
        [[1., 1., 0.], [0., 1., 0.], [0., 1., 1.]],
        [[1., 1., 0.], [0., 1., 1.], [1., 1., 1.]],
        [[0., 1., 0.], [0., 0., 0.], [0., 0., 1.]],
        [[0., 1., 0.], [0., 0., 1.], [0., 1., 1.]],
    ];
    let mut out = vec![0u8; 80];
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        out.extend_from_slice(&[0u8; 12]);
        for [x, y, z] in triangle {
            out.extend_from_slice(&((x - 0.5) * size[0]).to_le_bytes());
            out.extend_from_slice(&((y - 0.5) * size[1]).to_le_bytes());
            out.extend_from_slice(&((z - 0.5) * size[2]).to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn add_cube(session: &mut PlaterSession, name: &str, size: [f32; 3]) -> usize {
    let bytes = cube_stl(size);
    let loaded = ares_core::read_model_file(name, &bytes).unwrap();
    let objects = session
        .add_model_file(loaded, ares_core::ModelFileDecisions::default(), true)
        .unwrap();
    objects[0]
}

#[test]
fn rename_object_and_part_update_names_and_saved_project() {
    let mut session = load(TWO_PLATES);
    assert!(session.rename_object(0, "Renamed Object").unwrap());
    assert_eq!(session.project().objects()[0].name(), "Renamed Object");
    assert_eq!(
        session.project().objects()[0].volumes()[0].name(),
        "Renamed Object"
    );
    assert!(!session.rename_object(0, "Renamed Object").unwrap());
    assert!(session.rename_part(0, 0, "Renamed Part").unwrap());
    assert_eq!(
        session.project().objects()[0].volumes()[0].name(),
        "Renamed Part"
    );
    assert!(!session.rename_part(0, 0, "Renamed Part").unwrap());
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut reopened = PlaterSession::load(saved.clone()).unwrap();
    assert_eq!(reopened.project().objects()[0].name(), "Renamed Object");
    assert_eq!(
        reopened.project().objects()[0].volumes()[0].name(),
        "Renamed Part"
    );
    assert_oracle_like_native("rename-object-part", &mut reopened, saved, 1);

    let mut multi = load(COMPOUND);
    assert!(multi.rename_object(0, "Multi").unwrap());
    assert_eq!(multi.project().objects()[0].name(), "Multi");
    assert_eq!(multi.project().objects()[0].volumes().len(), 2);
    assert_ne!(multi.project().objects()[0].volumes()[0].name(), "Multi");
    assert!(multi.rename_part(0, 0, "First Part").unwrap());
    assert_eq!(
        multi.project().objects()[0].volumes()[0].name(),
        "First Part"
    );
}

#[test]
fn rename_plate_updates_metadata_and_added_plate_name() {
    let mut session = load(TWO_PLATES);
    assert!(session.rename_plate(0, "First Plate"));
    assert_eq!(session.plate_name(0), "First Plate");
    assert!(!session.rename_plate(0, "First Plate"));
    session.add_plate().unwrap();
    assert!(session.rename_plate(2, "Added Plate"));
    assert_eq!(session.plate_name(2), "Added Plate");
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reopened = PlaterSession::load(saved).unwrap();
    assert_eq!(reopened.plate_name(0), "First Plate");
    assert_eq!(reopened.plate_name(2), "Added Plate");
    assert_eq!(reopened.plates().len(), 3);
}

#[test]
fn order_objects_sorts_four_keys_and_flips_when_already_ascending() {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    let b = add_cube(&mut session, "b.stl", [4.0, 4.0, 4.0]);
    let a = add_cube(&mut session, "a.stl", [8.0, 8.0, 8.0]);
    let c = add_cube(&mut session, "c.stl", [2.0, 2.0, 2.0]);
    let (a_id, b_id, c_id) = (
        session.project().objects()[a].id(),
        session.project().objects()[b].id(),
        session.project().objects()[c].id(),
    );
    let ids = |session: &PlaterSession| -> Vec<u32> {
        session.project().objects().iter().map(|o| o.id()).collect()
    };
    assert!(session.order_objects(ObjectOrder::Name, false).unwrap());
    assert_eq!(ids(&session), vec![a_id, b_id, c_id]);
    assert!(session.order_objects(ObjectOrder::Name, false).unwrap());
    assert_eq!(ids(&session), vec![c_id, b_id, a_id]);
    session
        .set_filament(
            &[ares_core::FilamentTarget {
                object: c_id,
                volume: None,
            }],
            (2, 4),
        )
        .unwrap();
    assert!(session.order_objects(ObjectOrder::Filament, false).unwrap());
    assert_eq!(session.project().objects()[2].filament(), Some(2));
    assert!(session.order_objects(ObjectOrder::Size, false).unwrap());
    assert_eq!(
        session
            .project()
            .objects()
            .iter()
            .map(|o| o.name())
            .collect::<Vec<_>>(),
        vec!["c.stl", "b.stl", "a.stl"]
    );
    assert!(session.order_objects(ObjectOrder::Height, false).unwrap());
    assert_eq!(
        session
            .project()
            .objects()
            .iter()
            .map(|o| o.name())
            .collect::<Vec<_>>(),
        vec!["a.stl", "b.stl", "c.stl"]
    );
}

#[test]
fn order_objects_all_plates_sorts_each_plate_and_keeps_other_slots() {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    add_cube(&mut session, "z.stl", [4.0, 4.0, 4.0]);
    add_cube(&mut session, "a.stl", [4.0, 4.0, 4.0]);
    session.add_plate().unwrap();
    session.select_plate(1).unwrap();
    add_cube(&mut session, "y.stl", [4.0, 4.0, 4.0]);
    add_cube(&mut session, "b.stl", [4.0, 4.0, 4.0]);
    assert!(session.order_objects(ObjectOrder::Name, true).unwrap());
    let names: Vec<&str> = session
        .project()
        .objects()
        .iter()
        .map(|o| o.name())
        .collect();
    assert_eq!(names, vec!["a.stl", "z.stl", "b.stl", "y.stl"]);
    assert!(session.order_objects(ObjectOrder::Name, true).unwrap());
    let names: Vec<&str> = session
        .project()
        .objects()
        .iter()
        .map(|o| o.name())
        .collect();
    assert_eq!(names, vec!["z.stl", "a.stl", "y.stl", "b.stl"]);
}

#[test]
fn invalidate_cut_clears_cut_identity_and_saved_cut_information() {
    let mut session = load(SAVED_CUT);
    let cut = session
        .project()
        .objects()
        .iter()
        .position(|object| object.is_cut())
        .unwrap();
    assert!(session.invalidate_cut(cut).unwrap());
    assert!(!session.invalidate_cut(cut).unwrap());
    assert!(
        session
            .project()
            .objects()
            .iter()
            .all(|object| !object.is_cut())
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let reopened = PlaterSession::load(saved).unwrap();
    assert!(
        reopened
            .project()
            .objects()
            .iter()
            .all(|object| !object.is_cut())
    );
}

fn slice_plate_with_plate_name_templates(
    session: &mut PlaterSession,
    plate: u32,
) -> (String, String) {
    let overrides = ConfigOverrides::from_json(
        br#"{"machine_start_gcode":"G90\nM83\nG28\n; PLATE={plate_name}\n","filename_format":"plate_{plate_name}.gcode"}"#,
    )
    .unwrap();
    let filename = std::cell::RefCell::new(None);
    let context = ares_core::SlicerContext::new(0).with_gcode_filename("input.3mf", &filename);
    let output = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(ares_core::slice_plater_plate(
            session,
            ares_core::PlaterSlice {
                plate: Some(plate),
                overrides: &overrides,
                validate_print: false,
            },
            ares_core::GenerationMetadata::default(),
            context,
        ))
        .unwrap();
    let filename = filename.into_inner().unwrap().unwrap();
    (String::from_utf8(output.gcode).unwrap(), filename)
}

#[test]
fn renamed_added_and_moved_plates_slice_with_their_names() {
    let mut added = load(TWO_PLATES);
    assert!(added.rename_plate(0, "First Plate"));
    added.add_plate().unwrap();
    added.select_plate(2).unwrap();
    add_cube(&mut added, "added.stl", [4.0, 4.0, 4.0]);
    assert!(added.rename_plate(2, "Added Plate"));
    let (gcode, filename) = slice_plate_with_plate_name_templates(&mut added, 3);
    assert!(gcode.contains("; PLATE=Added Plate"), "{gcode}");
    assert_eq!(filename, "plate_Added Plate.gcode");

    let mut moved = load(TWO_PLATES);
    moved.add_plate().unwrap();
    assert!(moved.rename_plate(0, "Removed Plate"));
    assert!(moved.rename_plate(1, "Moved Plate"));
    assert!(moved.delete_plate(0));
    let (gcode, filename) = slice_plate_with_plate_name_templates(&mut moved, 1);
    assert!(gcode.contains("; PLATE=Moved Plate"), "{gcode}");
    assert_eq!(filename, "plate_Moved Plate.gcode");
    assert!(moved.rename_plate(0, "Moved Again"));
    let (gcode, filename) = slice_plate_with_plate_name_templates(&mut moved, 1);
    assert!(gcode.contains("; PLATE=Moved Again"), "{gcode}");
    assert_eq!(filename, "plate_Moved Again.gcode");
}

#[test]
fn order_objects_sorts_names_with_wx_natural_collation() {
    let mut session = load(ENDER3);
    session.delete_all_objects().unwrap();
    for name in ["Zebra", "apple", "élan", "Banana", "cherry 10", "cherry 2"] {
        let object = add_cube(&mut session, &format!("{name}.stl"), [4.0, 4.0, 4.0]);
        session.rename_object(object, name).unwrap();
    }
    assert!(session.order_objects(ObjectOrder::Name, false).unwrap());
    assert_eq!(
        session
            .project()
            .objects()
            .iter()
            .map(|object| object.name())
            .collect::<Vec<_>>(),
        vec!["apple", "Banana", "cherry 2", "cherry 10", "élan", "Zebra"]
    );
    session.delete_all_objects().unwrap();
    for name in ["a1", "a_1", "a 1"] {
        let object = add_cube(&mut session, &format!("{name}.stl"), [4.0, 4.0, 4.0]);
        session.rename_object(object, name).unwrap();
    }
    assert!(session.order_objects(ObjectOrder::Name, false).unwrap());
    assert_eq!(
        session
            .project()
            .objects()
            .iter()
            .map(|object| object.name())
            .collect::<Vec<_>>(),
        vec!["a 1", "a_1", "a1"]
    );
}
