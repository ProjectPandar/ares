//! `docs/architecture/2026-12-25-plater-paste-parts.md`: part copy and paste
//! (`Selection.cpp:2113-2186`, `:3224-3291`).

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

use ares_core::{Clipboard, PlaterSession, ProjectVolumeType};

const TWO: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clipboard-parts-two.3mf");
const ROTATED: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/clipboard-parts-rotated.3mf");
const SINGLE: &[u8] = include_bytes!("../../../tests/parity/planar-cut/clone-single.3mf");
const MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");
const TWO_FILES: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/align-front-two-objects.3mf");
const DISCONNECTED: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-disconnected.3mf");
const FLOATING: &[u8] = include_bytes!("../../../tests/parity/planar-cut/split-floating-auto.3mf");
const NO_DROP: &[u8] = include_bytes!("../../../tests/parity/planar-cut/split-floating-off.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load(bytes.to_vec()).unwrap()
}

/// Selecting the only part of an object selects the object (`Selection::update_type`), so a source
/// of parts gets a modifier.
fn add_modifier(session: &mut PlaterSession, object: usize) {
    let mut clipboard = Clipboard::default();
    load(MODIFIER)
        .copy_parts(&[(0, 0, 1)], &mut clipboard)
        .unwrap();
    session.paste_parts(object, 0, &clipboard).unwrap();
}

fn with_modifier(bytes: &[u8]) -> PlaterSession {
    let mut session = load(bytes);
    add_modifier(&mut session, 0);
    session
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
    let mut session = with_modifier(ROTATED);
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
    let mut session = with_modifier(TWO);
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
    let mut session = with_modifier(SINGLE);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    let source = session.project().objects()[0].volumes()[0].clone();
    session.paste_parts(0, 0, &clipboard).unwrap();

    let object = &session.project().objects()[0];
    assert_eq!(object.volumes().len(), 3);
    let pasted = &object.volumes()[1];
    assert!(pasted.id() > source.id());
    assert_eq!(pasted.name(), source.name());
    assert_eq!(pasted.volume_type(), source.volume_type());
    assert!(close(
        translation(pasted.transform()),
        translation(source.transform())
    ));
}

/// `clone-single.3mf` holds one prism, 50 x 14 x 12 around its own origin.
#[test]
fn paste_parts_same_input_file_other_rotation_takes_offset_branch() {
    let mut session = with_modifier(SINGLE);
    let mut clipboard = Clipboard::default();
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    session
        .rotate_instance(1, 0, [0.0, 0.0, FRAC_PI_2])
        .unwrap();

    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    session.paste_parts(1, 0, &clipboard).unwrap();
    // The turned prism spans x -7..7, y -25..25, z -6..6 around the instance offset, so the
    // pasted centre is at (7 + 25, -25 + 7, -6 + 6) = (32, -18, 0) from it; the inverse of Rz90
    // maps (x, y) to (y, -x).
    assert!(close(volume_offset(&session, 1, 1), [-18.0, -32.0, 0.0]));
}

/// `Transform3d::isApprox` compares norms with a relative 1e-12, so a turn by 1e-10 already is
/// another matrix.
#[test]
fn paste_parts_on_a_slightly_turned_instance_takes_offset_branch() {
    let mut session = with_modifier(SINGLE);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    session.rotate_instance(0, 0, [0.0, 0.0, 1e-10]).unwrap();
    session.paste_parts(0, 0, &clipboard).unwrap();
    // (25 + 25, -7 + 7, -6 + 6), up to the turn itself.
    let actual = volume_offset(&session, 0, 1);
    assert!((actual[0] - 50.0).abs() < 1e-6);
    assert!(actual[1].abs() < 1e-6);
    assert!(actual[2].abs() < 1e-6);
}

/// Both fixtures hold one object at (80, 50, 6) without a turn, in a `3D/3dmodel.model` of its own.
/// A path tells the files apart, and the bytes do it here.
#[test]
fn paste_parts_tells_the_files_of_two_projects_apart() {
    let mut clipboard = Clipboard::default();
    load(MODIFIER)
        .copy_parts(&[(0, 0, 1)], &mut clipboard)
        .unwrap();

    // The modifier is at x = 10 of its object.
    let mut session = load(MODIFIER);
    session.paste_parts(0, 0, &clipboard).unwrap();
    assert!(close(volume_offset(&session, 0, 2), [10.0, 0.0, 0.0]));

    // The prism spans 50 x 14 x 12 around the instance, and so does the modifier:
    // (25 + 25, -7 + 7, -6 + 6).
    let mut session = load(SINGLE);
    session.paste_parts(0, 0, &clipboard).unwrap();
    assert!(close(volume_offset(&session, 0, 1), [50.0, 0.0, 0.0]));
}

/// Every object of a file has the file as `input_file` (`Model.cpp:567`), also with a mesh file of
/// its own in the archive; `ModelObject::split` makes objects without one (`:2286`).
#[test]
fn paste_parts_compares_the_input_file_of_the_objects() {
    let mut session = with_modifier(TWO_FILES);
    let mut clipboard = Clipboard::default();
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    session.paste_parts(1, 0, &clipboard).unwrap();
    assert!(close(volume_offset(&session, 1, 1), [0.0; 3]));

    let mut session = load(DISCONNECTED);
    session.copy_objects(&[(0, 0)], &mut clipboard).unwrap();
    session.paste_objects(&clipboard).unwrap();
    session.split_to_objects(1, false).unwrap();
    add_modifier(&mut session, 0);
    add_modifier(&mut session, 2);
    session.copy_parts(&[(0, 0, 0)], &mut clipboard).unwrap();
    session.paste_parts(1, 0, &clipboard).unwrap();
    // The piece spans 10 x 14 x 12, the whole mesh 50 x 14 x 12: (5 + 25, -7 + 7, -6 + 6).
    assert!(close(volume_offset(&session, 1, 1), [30.0, 0.0, 0.0]));

    // Two pieces of the split both have no input file.
    session.copy_parts(&[(2, 0, 0)], &mut clipboard).unwrap();
    session.paste_parts(3, 0, &clipboard).unwrap();
    assert!(close(volume_offset(&session, 3, 1), [0.0; 3]));
}

/// `paste_volumes_into_list` ends in `Plater::changed_object`, `ensure_on_bed(true)`
/// (`Model.cpp:1896-1921`): an Auto-Drop object with one model part above the bed drops.
#[test]
fn paste_parts_grounds_a_floating_object_with_one_model_part() {
    let mut clipboard = Clipboard::default();
    // The prism is 12 high and starts at z = 0.06.
    for (bytes, volume, z) in [(FLOATING, 1, 6.0), (FLOATING, 0, 6.06), (NO_DROP, 1, 6.06)] {
        load(MODIFIER)
            .copy_parts(&[(0, 0, volume)], &mut clipboard)
            .unwrap();
        let mut session = load(bytes);
        session.paste_parts(0, 0, &clipboard).unwrap();
        let actual = translation(session.instance_transform(0, 0).unwrap())[2];
        assert!((actual - z).abs() < 1e-9);
    }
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
