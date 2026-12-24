//! `docs/architecture/2026-12-25-plater-paste-parts.md`: part clipboard copy/cut/paste
//! (`Selection.cpp:2113-2186`, `:3224-3291`) and volume erasure (`:1893-1996`,
//! `GUI_ObjectList.cpp:3013-3021`).

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

use ares_core::{Clipboard, PlaterSession, ProjectVolumeType};

const TWO: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clipboard-parts-two.3mf");
const ROTATED: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/clipboard-parts-rotated.3mf");
const SINGLE: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");
const MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

fn translation(transform: ares_core::Transform3d) -> [f64; 3] {
    let matrix = transform.to_column_major();
    [matrix[12], matrix[13], matrix[14]]
}

fn close(actual: [f64; 3], expected: [f64; 3]) -> bool {
    actual
        .iter()
        .zip(expected)
        .all(|(left, right)| (left - right).abs() < 1e-9)
}

fn volume_offset(session: &PlaterSession, object: usize, volume: usize) -> [f64; 3] {
    translation(session.project().objects()[object].volumes()[volume].transform())
}

#[test]
fn paste_parts_uses_transformed_box_for_total_bb() {
    let mut session = load(ROTATED);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    let source_id = session.project().objects()[0].volumes()[0].id();
    session.paste_parts(1, 0, &clipboard).unwrap();

    let object = &session.project().objects()[1];
    assert_eq!(object.volumes().len(), 2);
    let pasted = &object.volumes()[1];
    assert_eq!(pasted.volume_type(), ProjectVolumeType::ModelPart);
    assert!(pasted.id() > source_id);
    // Loader centers the mesh (local box [-5,5]x[-3,3]x[-2,2]) and moves the source
    // component Rz45 into the live volume transform. total_bb is the transformed local
    // box: [-8c,8c]^2 x [-2,2], center 0, size (16c, 16c, 4). Destination instance is
    // Rz90 with the centered volume offset folded in, translation (97, 55, 2); its exact
    // mesh bbox is x 94..100, y 50..60, z 0..4. Inverse Rz90 turns
    // (3+8c, -5+8c, 0) into (8c-5, -8c-3, 0).
    let c = FRAC_1_SQRT_2;
    let actual = translation(pasted.transform());
    assert!(close(actual, [8.0 * c - 5.0, -8.0 * c - 3.0, 0.0]));
    // If total_bb had been the exact transformed mesh, its y box would be [-8c, 2c]
    // (center -3c, size 10c), giving (5c-5, -5c-3, 0).
    assert!(!close(actual, [5.0 * c - 5.0, -5.0 * c - 3.0, 0.0]));
}

#[test]
fn paste_parts_hand_computed_offset_for_rotated_scaled_mirrored_destination() {
    let mut session = load(TWO);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    session.paste_parts(1, 0, &clipboard).unwrap();

    let destination = &session.project().objects()[1];
    assert_eq!(destination.volumes().len(), 2);
    let pasted = &destination.volumes()[1];
    // Loader centers the tetrahedron mesh: local box [-5,5]x[-3,3]x[-2,2] (center 0,
    // size (10,6,4)). Destination instance linear is Rz90 * scale(2,1.5,1) * mirrorX =
    // [[0,-1.5,0],[-2,0,0],[0,0,1]]; the centered volume offset (5,3,2) is folded into
    // its translation, M*(5,3,2)+(200,80,0) = (195.5,70,2). Exact destination mesh bbox
    // is x 191..200, y 60..80, z 0..4.
    // world_point = (200,60,0) + (5,3,2) = (205,63,2); minus offset (195.5,70,2) is
    // (9.5,-7,0). inverse linear: (x,y,z) -> (-y/2, -x/1.5, z) = (3.5,-19/3,0).
    let actual = translation(pasted.transform());
    assert!(close(actual, [3.5, -19.0 / 3.0, 0.0]));
    // Pasted world translation: M*(3.5,-19/3,0)+(195.5,70,2) = (205,63,2).
    let world = translation(
        session
            .instance_transform(1, 0)
            .unwrap()
            .then(pasted.transform()),
    );
    assert!(close(world, [205.0, 63.0, 2.0]));
}

#[test]
fn paste_parts_same_object_matrix_keeps_offset() {
    let mut session = load(SINGLE);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    let source = session.project().objects()[0].volumes()[0].clone();
    session.paste_parts(0, 0, &clipboard).unwrap();

    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 2);
    let pasted = &object.volumes()[1];
    assert!(pasted.id() > source.id());
    assert_eq!(pasted.name(), source.name());
    assert_eq!(pasted.volume_type(), source.volume_type());
    assert!(close(
        translation(pasted.transform()),
        translation(source.transform())
    ));
}

#[test]
fn paste_parts_same_input_file_other_rotation_takes_offset_branch() {
    let mut session = load(SINGLE);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    session
        .rotate_instance(1, 0, [0.0, 0.0, FRAC_PI_2])
        .unwrap();
    assert_eq!(
        session.project().objects()[0].source_model_path(),
        session.project().objects()[1].source_model_path()
    );

    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    let source_offset = volume_offset(&session, 0, 0);
    session.paste_parts(1, 0, &clipboard).unwrap();
    let object = &session.project().objects()[1];
    assert_eq!(object.volumes().len(), 2);
    let pasted = &object.volumes()[1];
    assert!(!close(translation(pasted.transform()), source_offset));
}

#[test]
fn copy_paste_parts_keeps_type_and_fresh_volume_id() {
    let mut session = load(MODIFIER);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 1)], &mut clipboard).unwrap();
    let source = session.project().objects()[0].volumes()[1].clone();
    session.paste_parts(0, 0, &clipboard).unwrap();

    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 3);
    let pasted = &object.volumes()[2];
    assert_eq!(pasted.volume_type(), ProjectVolumeType::ParameterModifier);
    assert!(pasted.id() > source.id());
    assert_eq!(pasted.name(), source.name());
}

#[test]
fn cut_all_parts_refuses_last_solid_after_deleting_modifiers() {
    let mut session = load(MODIFIER);
    let mut clipboard = Clipboard::default();
    let error = session
        .cut_parts(&[(0, 0, 0), (0, 0, 1)], &mut clipboard)
        .unwrap_err();
    assert_eq!(
        error.to_string(),
        "Deleting the last solid part is not allowed."
    );
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 1);
    assert_eq!(
        object.volumes()[0].volume_type(),
        ProjectVolumeType::ModelPart
    );

    // Copy ran before erase, so the clipboard still holds both selected volumes.
    session.paste_parts(0, 0, &clipboard).unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 3);
    assert_eq!(
        object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .count(),
        2
    );
    assert_eq!(
        object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ParameterModifier)
            .count(),
        1
    );
}

#[test]
fn cut_last_solid_part_alone_refuses_and_keeps_model() {
    let mut session = load(MODIFIER);
    let mut clipboard = Clipboard::default();
    let error = session.cut_parts(&[(0, 0, 0)], &mut clipboard).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Deleting the last solid part is not allowed."
    );
    assert_eq!(session.project().objects()[0].volumes().len(), 2);
    // The solid was copied before the refusal; pasting adds it back as a new volume.
    session.paste_parts(0, 0, &clipboard).unwrap();
    assert_eq!(session.project().objects()[0].volumes().len(), 3);
}

#[test]
fn delete_volumes_refuses_last_solid_and_deletes_modifiers() {
    let mut session = load(MODIFIER);
    let error = session.delete_volumes(&[(0, 0, 0)]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Deleting the last solid part is not allowed."
    );
    assert_eq!(session.project().objects()[0].volumes().len(), 2);

    session.delete_volumes(&[(0, 0, 1)]).unwrap();
    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 1);
    assert_eq!(
        object.volumes()[0].volume_type(),
        ProjectVolumeType::ModelPart
    );
}

#[test]
fn paste_parts_sorts_volumes_by_type() {
    let mut session = load(MODIFIER);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    session.paste_parts(0, 0, &clipboard).unwrap();
    let types = session.project().objects()[0]
        .volumes()
        .iter()
        .map(|volume| volume.volume_type())
        .collect::<Vec<_>>();
    assert_eq!(
        types,
        [
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::ModelPart,
            ProjectVolumeType::ParameterModifier,
        ]
    );
}
