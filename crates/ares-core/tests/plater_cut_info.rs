//! `docs/architecture/2026-12-25-plater-cut-info.md`: the two answers for a part of a cut object
//! (`GUI_ObjectList.cpp:2969-2996`, `:3680-3754`).

use ares_core::{
    Clipboard, ConfigOverrides, CutDowel, CutDowelShape, CutPlug, CutPlugShape, CutPlugStyle,
    FilamentTarget, PlaterSession, ProjectVolumeType, SliceError, Transform3d,
};

use ProjectVolumeType::{ModelPart, NegativeVolume, ParameterModifier};

/// Two 12 high prisms at (80, 50) and (200, 80).
const TWO_OBJECTS: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/align-front-two-objects.3mf");
/// One solid and one parameter modifier.
const MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

fn plug(center: [f64; 2]) -> CutPlug {
    CutPlug {
        style: CutPlugStyle::Prism,
        shape: CutPlugShape::Square,
        center,
        radius: 1.5,
        depth: 2.0,
        radius_tolerance: 0.1,
        height_tolerance: 0.1,
        z_angle: 0.0,
    }
}

/// The first prism as objects 0 and 1, the second as 2 and 3: an upper half with a hole and a
/// lower one with a peg each.
fn two_plug_cuts() -> PlaterSession {
    let mut session = load(TWO_OBJECTS);
    session
        .cut_with_plug((0, 0), 5.0, plug([80.0, 50.0]))
        .unwrap();
    session
        .cut_with_plug((0, 0), 5.0, plug([200.0, 80.0]))
        .unwrap();
    assert_eq!(types(&session), PLUG_CUTS);
    assert_eq!(cut_flags(&session), [true; 4]);
    session
}

const PLUG_CUTS: [&[ProjectVolumeType]; 4] = [
    &[ModelPart, NegativeVolume],
    &[ModelPart, ModelPart],
    &[ModelPart, NegativeVolume],
    &[ModelPart, ModelPart],
];

fn types(session: &PlaterSession) -> Vec<Vec<ProjectVolumeType>> {
    session
        .project()
        .objects()
        .iter()
        .map(|object| object.volumes().iter().map(|v| v.volume_type()).collect())
        .collect()
}

fn cut_flags(session: &PlaterSession) -> Vec<bool> {
    let objects = session.project().objects();
    objects.iter().map(|object| object.is_cut()).collect()
}

fn connectors(session: &PlaterSession, object: usize) -> Vec<bool> {
    session.project().objects()[object]
        .volumes()
        .iter()
        .map(|volume| volume.is_cut_connector())
        .collect()
}

fn reloaded(session: &PlaterSession) -> PlaterSession {
    load(&session.save_project(&ConfigOverrides::default()).unwrap())
}

fn world(session: &PlaterSession, object: usize) -> Transform3d {
    session
        .instance_transform(object, 0)
        .unwrap()
        .then(session.project().objects()[object].volumes()[0].transform())
}

#[test]
fn a_refused_part_is_named() {
    let mut session = two_plug_cuts();
    for (object, part) in [(0, 1), (1, 1), (3, 0)] {
        for error in [
            session.delete_volumes(&[(object, 0, part)]).unwrap_err(),
            session.remove_parts(&[(object, 0, part)]).unwrap_err(),
        ] {
            assert!(
                matches!(error, SliceError::CutCorrespondence { object: o, part: p }
                    if (o, p) == (object, part)),
                "{error:?}"
            );
        }
    }
    assert_eq!(types(&session), PLUG_CUTS);
    assert_eq!(cut_flags(&session), [true; 4]);
    assert_eq!(connectors(&session, 0), [false, true]);
    assert_eq!(connectors(&session, 1), [false, true]);
}

/// Every object of the cut is free, their connectors are plain parts, and the other cut stays.
#[test]
fn invalidating_frees_the_objects_of_one_cut() {
    let mut session = two_plug_cuts();
    assert_eq!(connectors(&session, 0), [false, true]);
    session.invalidate_cut_info(1).unwrap();
    for session in [&session, &reloaded(&session)] {
        assert_eq!(cut_flags(session), [false, false, true, true]);
        assert_eq!(types(session), PLUG_CUTS);
        assert_eq!(connectors(session, 0), [false, false]);
        assert_eq!(connectors(session, 1), [false, false]);
        assert_eq!(connectors(session, 3), [false, true]);
    }

    session.delete_volumes(&[(1, 0, 1)]).unwrap();
    assert_eq!(types(&session)[1], [ModelPart]);
    session.delete_volumes(&[(3, 0, 1)]).unwrap_err();
}

/// The cut stays valid, the halves stay where they are, and the other cut keeps its connectors.
#[test]
fn deleting_the_connectors_keeps_the_halves_of_the_cut() {
    let mut session = two_plug_cuts();
    let before = [world(&session, 0), world(&session, 1)];
    session.delete_all_connectors(0).unwrap();
    assert_eq!([world(&session, 0), world(&session, 1)], before);
    for session in [&session, &reloaded(&session)] {
        assert_eq!(
            types(session),
            [&[ModelPart], &[ModelPart], PLUG_CUTS[2], PLUG_CUTS[3]]
        );
        assert_eq!(cut_flags(session), [true; 4]);
    }
}

type Deletion = fn(&mut PlaterSession) -> Result<(), SliceError>;

/// Every way to delete a whole object (`Plater.cpp:10769-10774`): the other object of its cut is free
/// with its peg as a plain part, undo restores the cut relation, redo drops it again, and the other
/// cut stays.
#[test]
fn deleting_an_object_frees_the_rest_of_its_cut() {
    let deletions: [Deletion; 4] = [
        |session| session.delete_object(0),
        |session| session.delete_selection(&[(0, 0)]),
        |session| session.delete_instance(0, 0),
        |session| session.cut_objects(&[(0, 0)], &mut Clipboard::default()),
    ];
    for delete in deletions {
        let mut session = two_plug_cuts();
        let before = session.snapshot();
        delete(&mut session).unwrap();
        let after = session.snapshot();
        for session in [&session, &reloaded(&session)] {
            assert_eq!(types(session), PLUG_CUTS[1..]);
            assert_eq!(cut_flags(session), [false, true, true]);
            assert_eq!(connectors(session, 0), [false, false]);
            assert_eq!(connectors(session, 2), [false, true]);
        }

        // Undo puts back both halves and their cut relation; deleting only a part is refused again.
        session.load_snapshot(&before);
        for session in [&session, &reloaded(&session)] {
            assert_eq!(types(session), PLUG_CUTS);
            assert_eq!(cut_flags(session), [true; 4]);
            assert_eq!(connectors(session, 0), [false, true]);
            assert_eq!(connectors(session, 1), [false, true]);
        }
        assert!(matches!(
            session.delete_volumes(&[(1, 0, 1)]),
            Err(SliceError::CutCorrespondence { object: 1, part: 1 })
        ));

        // Redo drops the half and its cut relation again, so only the peg part can now be deleted.
        session.load_snapshot(&after);
        assert_eq!(cut_flags(&session), [false, true, true]);
        assert_eq!(connectors(&session, 0), [false, false]);
        session.delete_volumes(&[(0, 0, 1)]).unwrap();
        assert_eq!(types(&session)[0], [ModelPart]);
    }
}

/// Deleting only a modifier part of a cut object keeps the cut relation and connectors intact.
#[test]
fn deleting_a_modifier_part_keeps_the_cut() {
    let mut session = two_plug_cuts();
    let mut clipboard = Clipboard::default();
    load(MODIFIER)
        .copy_parts(&[(0, 0, 1)], &mut clipboard)
        .unwrap();
    session.paste_parts(1, 0, &clipboard).unwrap();
    assert_eq!(
        types(&session)[1],
        [ModelPart, ModelPart, ParameterModifier]
    );
    session.delete_volumes(&[(1, 0, 2)]).unwrap();
    for session in [&session, &reloaded(&session)] {
        assert_eq!(types(session), PLUG_CUTS);
        assert_eq!(cut_flags(session), [true; 4]);
        assert_eq!(connectors(session, 0), [false, true]);
        assert_eq!(connectors(session, 1), [false, true]);
    }
}

/// Only a whole object breaks the cut, and removing its last copies does not go through the same
/// deletion (`Plater::priv::remove`, `Plater.cpp:10727-10747`).
#[test]
fn removing_copies_keeps_the_cut() {
    let mut session = two_plug_cuts();
    session.increase_instances(0, 1).unwrap();
    session.delete_instance(0, 1).unwrap();
    assert_eq!(cut_flags(&session), [true; 4]);

    session.increase_instances(0, 1).unwrap();
    session.set_number_of_copies(0, 0).unwrap();
    assert_eq!(types(&session), PLUG_CUTS[1..]);
    assert_eq!(cut_flags(&session), [true; 3]);
    assert_eq!(connectors(&session, 0), [false, true]);
}

/// A pin is an object of connectors only, so it goes with them (`:3735-3748`).
#[test]
fn deleting_the_connectors_removes_the_pins() {
    let mut session = load(TWO_OBJECTS);
    let dowel = CutDowel {
        center: [80.0, 50.0],
        radius: 1.5,
        depth_per_side: 1.5,
        radius_tolerance: 0.1,
        height_tolerance: 0.1,
        shape: CutDowelShape::Square,
        z_angle: 0.0,
    };
    session.cut_with_dowel((0, 0), 5.0, dowel).unwrap();
    assert_eq!(cut_flags(&session), [false, true, true, true]);
    assert_eq!(connectors(&session, 3), [true]);

    session.delete_all_connectors(3).unwrap();
    assert_eq!(types(&session), [[ModelPart], [ModelPart], [ModelPart]]);
    assert_eq!(cut_flags(&session), [false, true, true]);
    assert_eq!(session.plates()[0].instances, [(0, 0), (1, 0), (2, 0)]);
}

/// `ModelObject::delete_connectors` leaves the settings of the last volume with it; only
/// `del_subobject_from_object` gives them to the object.
#[test]
fn deleting_the_connectors_leaves_the_settings_of_the_last_part() {
    let mut session = two_plug_cuts();
    let object = &session.project().objects()[1];
    let filament = object.filament();
    let target = FilamentTarget {
        object: object.id(),
        volume: Some(object.volumes()[0].id()),
    };
    session.set_filament(&[target], (2, 2)).unwrap();
    session.delete_all_connectors(1).unwrap();
    let object = &session.project().objects()[1];
    assert_eq!(object.filament(), filament);
    assert_eq!(object.volumes()[0].filament(), Some(2));
}
