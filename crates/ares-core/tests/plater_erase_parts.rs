//! `docs/architecture/2026-12-25-plater-paste-parts.md`: cut and delete of part rows
//! (`Selection::erase`, `Selection.cpp:1893-1996`; `ObjectList::remove`,
//! `GUI_ObjectList.cpp:4660-4713`; `ModelObject::delete_volume`, `Model.cpp:1457-1482`).

use ares_core::{
    Clipboard, ConfigOverrides, FilamentTarget, PlaterSession, ProjectVolumeType, Transform3d,
};

use ProjectVolumeType::{ModelPart, ParameterModifier};

const TWO: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clipboard-parts-two.3mf");
const SINGLE: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");
const MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");
const TWO_FILAMENTS: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/assemble-filament-modifier.3mf");
const FLOATING: &[u8] = include_bytes!("../../../tests/parity/planar-cut/split-floating-auto.3mf");
const CUT: &[u8] = include_bytes!("../../../tests/parity/export-stl-saved-project/saved-cut.3mf");
const LAST_SOLID: &str = "Deleting the last solid part is not allowed.";

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

fn types(session: &PlaterSession, object: usize) -> Vec<ProjectVolumeType> {
    session.project().objects()[object]
        .volumes()
        .iter()
        .map(|volume| volume.volume_type())
        .collect()
}

/// Pastes part `volume` of `split-nonmodel-modifier.3mf` (a solid and a modifier).
fn add_part(session: &mut PlaterSession, volume: usize, object: usize) {
    let mut clipboard = Clipboard::default();
    load(MODIFIER)
        .copy_parts(&[(0, 0, volume)], &mut clipboard)
        .unwrap();
    session.paste_parts(object, 0, &clipboard).unwrap();
}

/// `clipboard-parts-two.3mf` with the solid of its first object pasted into the second one. The
/// first gets a modifier, since a copy of an object's only part is a copy of the object.
fn pasted_solid() -> PlaterSession {
    let mut session = load(TWO);
    add_part(&mut session, 1, 0);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    session.paste_parts(1, 0, &clipboard).unwrap();
    session
}

/// One solid and two modifiers.
fn three_parts() -> PlaterSession {
    let mut session = load(MODIFIER);
    add_part(&mut session, 1, 0);
    session
}

/// `Selection::update_type` (`Selection.cpp:2384-2389`): all parts are the whole object, in
/// Instance mode.
#[test]
fn cutting_every_part_cuts_the_object() {
    let mut session = load(MODIFIER);
    let mut clipboard = Clipboard::default();
    session
        .cut_parts(&[(0, 0, 0), (0, 0, 1)], &mut clipboard)
        .unwrap();
    assert!(session.project().objects().is_empty());

    let mut session = load(MODIFIER);
    session.paste_parts(0, 0, &clipboard).unwrap_err();
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    assert_eq!(types(&session, 1), [ModelPart, ParameterModifier]);
}

/// `:2392-2397`: all parts of one instance are that instance.
#[test]
fn cutting_every_part_of_one_instance_cuts_the_instance() {
    let mut session = load(MODIFIER);
    session.increase_instances(0, 1).unwrap();
    let kept = session.instance_transform(0, 0).unwrap();
    let mut clipboard = Clipboard::default();
    session
        .cut_parts(&[(0, 1, 0), (0, 1, 1)], &mut clipboard)
        .unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(object.instances().len(), 1);
    assert_eq!(object.instances()[0].transform(), kept);
    assert_eq!(object.volumes().len(), 2);
    session.paste_objects(&clipboard).unwrap();
    assert_eq!(session.project().objects()[1].instances().len(), 1);
}

/// A solid with only some of the modifiers is `Mixed`: with one instance its parts go, highest
/// first, until the last solid is refused.
#[test]
fn erasing_the_last_solid_and_a_modifier_stops_at_the_solid() {
    let mut session = three_parts();
    let mut clipboard = Clipboard::default();
    let error = session
        .cut_parts(&[(0, 0, 0), (0, 0, 2)], &mut clipboard)
        .unwrap_err();
    assert_eq!(error.to_string(), LAST_SOLID);
    assert_eq!(types(&session, 0), [ModelPart, ParameterModifier]);

    // The copy ran before.
    session.paste_parts(0, 0, &clipboard).unwrap();
    assert_eq!(
        types(&session, 0),
        [ModelPart, ModelPart, ParameterModifier, ParameterModifier]
    );
}

/// `:1939-1953`: with several instances a `Mixed` selection removes the instance.
#[test]
fn erasing_mixed_parts_of_a_copied_object_removes_the_instance() {
    let mut session = three_parts();
    session.increase_instances(0, 1).unwrap();
    session.delete_volumes(&[(0, 1, 0), (0, 1, 1)]).unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(object.instances().len(), 1);
    assert_eq!(object.volumes().len(), 3);
}

/// Parts of several objects are `Mixed`: the fully selected object goes whole (`:1960-1969`).
#[test]
fn erasing_parts_of_two_objects_removes_the_full_one() {
    let mut session = three_parts();
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    session
        .delete_volumes(&[(0, 0, 0), (0, 0, 1), (0, 0, 2), (1, 0, 2)])
        .unwrap();
    assert_eq!(session.project().objects().len(), 1);
    assert_eq!(types(&session, 0), [ModelPart, ParameterModifier]);
}

#[test]
fn cutting_the_last_solid_alone_is_refused() {
    let mut session = load(MODIFIER);
    let mut clipboard = Clipboard::default();
    let error = session.cut_parts(&[(0, 0, 0)], &mut clipboard).unwrap_err();
    assert_eq!(error.to_string(), LAST_SOLID);
    assert_eq!(types(&session, 0), [ModelPart, ParameterModifier]);
    session.paste_parts(0, 0, &clipboard).unwrap();
    assert_eq!(
        types(&session, 0),
        [ModelPart, ModelPart, ParameterModifier]
    );
}

/// The object list deletes row by row: a refusal does not stop it, and the last volume has no row
/// (`ObjectDataViewModel::Delete`, `ObjectDataViewModel.cpp:1118-1140`).
#[test]
fn the_list_keeps_one_solid_of_a_fully_selected_object() {
    let mut session = three_parts();
    let error = session
        .remove_parts(&[(0, 0, 0), (0, 0, 1), (0, 0, 2)])
        .unwrap_err();
    assert_eq!(error.to_string(), LAST_SOLID);
    assert_eq!(types(&session, 0), [ModelPart]);

    let mut session = pasted_solid();
    let kept = session.project().objects()[1].volumes()[1]
        .name()
        .to_owned();
    session.remove_parts(&[(1, 0, 0), (1, 0, 1)]).unwrap();
    assert_eq!(session.project().objects().len(), 2);
    assert_eq!(types(&session, 1), [ModelPart]);
    assert_eq!(session.project().objects()[1].volumes()[0].name(), kept);
}

/// `ModelObject::delete_volume` puts the last volume's matrix into the instances. The pasted part
/// is at (3.5, -19/3, 0) of the instance `Rz90 * scale(2, 1.5, 1) * mirrorX` at (195.5, 70, 2),
/// so at (205, 63, 2) on the bed.
#[test]
fn the_last_volume_moves_its_transform_into_the_instance() {
    let mut session = pasted_solid();
    let id = session.project().objects()[1].volumes()[1].id();
    session.delete_volumes(&[(1, 0, 0)]).unwrap();

    let volume = &session.project().objects()[1].volumes()[0];
    assert_eq!(volume.transform(), Transform3d::IDENTITY);
    assert_ne!(volume.id(), id);
    let matrix = session.instance_transform(1, 0).unwrap().to_column_major();
    let expected = [
        0.0, -2.0, 0.0, 0.0, -1.5, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 205.0, 63.0, 2.0, 1.0,
    ];
    assert!(
        matrix
            .iter()
            .zip(expected)
            .all(|(left, right)| (left - right).abs() < 1e-9)
    );
}

/// `del_subobject_from_object` (`GUI_ObjectList.cpp:3033-3053`): the last volume's settings become
/// the object's, over what the object had.
#[test]
fn the_last_volume_gives_its_settings_to_the_object() {
    let mut session = load(TWO_FILAMENTS);
    let item = &session.project().objects()[0];
    assert_eq!(item.filament(), Some(1));
    let target = FilamentTarget {
        object: item.id(),
        volume: Some(item.volumes()[0].id()),
    };
    session.set_filament(&[target], (2, 2)).unwrap();
    session.delete_volumes(&[(0, 0, 1)]).unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    for (state, session) in [("live", session), ("reloaded", load(&saved))] {
        let object = &session.project().objects()[0];
        assert_eq!(object.filament(), Some(2), "{state}");
        assert_eq!(object.volumes()[0].filament(), None, "{state}");
    }
}

/// `changed_object` after the deletion: with one model part left the object is grounded again.
#[test]
fn deleting_down_to_one_model_part_grounds_the_object() {
    let mut session = load(FLOATING);
    add_part(&mut session, 0, 0);
    let z =
        |session: &PlaterSession| session.instance_transform(0, 0).unwrap().to_column_major()[14];
    assert!((z(&session) - 6.06).abs() < 1e-9);
    session.delete_volumes(&[(0, 0, 1)]).unwrap();
    assert!((z(&session) - 6.0).abs() < 1e-9);
}

/// A 12 high prism with 4 high solids at its foot, 5 under the bed: the prism reaches z = 7, the
/// solids z = -1. Without the prism, one solid goes onto the bed and several come up to z = 0.05.
#[test]
fn deleting_the_upper_part_lifts_what_lies_under_the_bed() {
    let mut clipboard = Clipboard::default();
    let mut source = load(TWO);
    add_part(&mut source, 1, 0);
    source.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    // The last solid's centre is the instance offset, 2 over its foot; with several the instance
    // offset stays that of the prism, 6 - 5 = 1.
    for (solids, auto_drop, z) in [(1, true, 2.0), (2, true, 2.05), (1, false, -3.0)] {
        let mut session = load(SINGLE);
        for _ in 0..solids {
            session.paste_parts(0, 0, &clipboard).unwrap();
        }
        session.translate_instance(0, 0, [0.0, 0.0, -5.0]).unwrap();
        session.set_auto_drop(&[0], auto_drop).unwrap();
        session.delete_volumes(&[(0, 0, 0)]).unwrap();
        let actual = session.instance_transform(0, 0).unwrap().to_column_major()[14];
        assert!((actual - z).abs() < 1e-9, "{solids} {auto_drop}: {actual}");
    }
}

/// `del_from_cut_object` (`GUI_ObjectList.cpp:2966-2996`): a solid of a cut object stays, whatever
/// the answer is; a modifier goes.
#[test]
fn a_cut_object_keeps_its_solid_parts() {
    let mut session = load(CUT);
    assert!(session.project().objects()[0].is_cut());
    add_part(&mut session, 0, 0);
    let error = session.delete_volumes(&[(0, 0, 1)]).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("This action will break a cut correspondence.")
    );
    assert_eq!(types(&session, 0), [ModelPart, ModelPart]);

    add_part(&mut session, 1, 0);
    session.delete_volumes(&[(0, 0, 2)]).unwrap();
    assert_eq!(types(&session, 0), [ModelPart, ModelPart]);
}
