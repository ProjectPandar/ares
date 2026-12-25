//! The two answers for a part of a cut object (`docs/architecture/2026-12-25-plater-cut-info.md`).

use ares_core::{
    Clipboard, ConfigOverrides, CutDowel, CutDowelShape, CutPlug, CutPlugShape, CutPlugStyle,
    PlaterSession, ProjectVolumeType, SliceError,
};

use super::{assert_oracle_like_native, load};

/// A 10 x 14 x 12 prism at (135.5, 136, 6).
const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
/// One solid and one parameter modifier.
const MODIFIER: &str = "tests/parity/planar-cut/split-nonmodel-modifier.3mf";
const CENTER: [f64; 2] = [135.5, 136.0];

/// Native refuses overlapping objects, so the lower half moves aside.
fn separate(session: &mut PlaterSession) {
    session.translate_instance(1, 0, [-80.0, 0.0, 0.0]).unwrap();
}

fn cut_with_plug() -> PlaterSession {
    let mut session = load(PRISM);
    let plug = CutPlug {
        style: CutPlugStyle::Prism,
        shape: CutPlugShape::Square,
        center: CENTER,
        radius: 1.5,
        depth: 2.0,
        radius_tolerance: 0.1,
        height_tolerance: 0.1,
        z_angle: 0.0,
    };
    session.cut_with_plug((0, 0), 5.0, plug).unwrap();
    session
}

fn cut_with_dowel() -> PlaterSession {
    let mut session = load(PRISM);
    let dowel = CutDowel {
        center: CENTER,
        radius: 1.5,
        depth_per_side: 1.5,
        radius_tolerance: 0.1,
        height_tolerance: 0.1,
        shape: CutDowelShape::Square,
        z_angle: 0.0,
    };
    session.cut_with_dowel((0, 0), 5.0, dowel).unwrap();
    session
}

/// Without its connectors a cut slices like the same cut made without any.
#[test]
fn a_cut_without_its_connectors_slices_like_a_plain_cut_in_native() {
    let mut plain = load(PRISM);
    plain.cut((0, 0), 5.0, [true, true]).unwrap();
    separate(&mut plain);
    let oracle = plain.save_project(&ConfigOverrides::default()).unwrap();
    for (label, mut session) in [("plug", cut_with_plug()), ("dowel", cut_with_dowel())] {
        session.delete_all_connectors(0).unwrap();
        separate(&mut session);
        assert_oracle_like_native(&format!("cut-{label}"), &session, oracle.clone(), 1);
    }
}

#[test]
fn an_invalidated_cut_without_its_peg_slices_like_native() {
    let mut session = cut_with_plug();
    session.invalidate_cut_info(0).unwrap();
    session.delete_volumes(&[(1, 0, 1)]).unwrap();
    separate(&mut session);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-invalidated", &session, saved, 1);
}

/// Deleting a whole cut object frees the other half; undo restores the cut relation, redo drops it
/// again, and deleting only a solid/connector part of a cut object is refused until the cut breaks.
#[test]
fn the_rest_of_a_cut_with_a_deleted_half_slices_like_native() {
    let mut session = cut_with_plug();
    separate(&mut session);
    assert!(matches!(
        session.delete_volumes(&[(1, 0, 1)]),
        Err(SliceError::CutCorrespondence { object: 1, part: 1 })
    ));
    assert!(
        session
            .project()
            .objects()
            .iter()
            .all(|object| object.is_cut())
    );

    let before = session.snapshot();
    session.delete_object(0).unwrap();
    let after = session.snapshot();

    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-deleted-half", &session, saved.clone(), 1);
    let reloaded = PlaterSession::load(saved.clone()).unwrap();
    assert!(!reloaded.project().objects()[0].is_cut());
    assert_oracle_like_native("cut-deleted-half-reloaded", &reloaded, saved, 1);

    session.load_snapshot(&before);
    assert!(
        session
            .project()
            .objects()
            .iter()
            .all(|object| object.is_cut())
    );
    assert!(matches!(
        session.delete_volumes(&[(1, 0, 1)]),
        Err(SliceError::CutCorrespondence { object: 1, part: 1 })
    ));
    let undone = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-deleted-half-undo", &session, undone, 1);

    session.load_snapshot(&after);
    assert!(!session.project().objects()[0].is_cut());
    let redone = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-deleted-half-redo", &session, redone, 1);

    session.delete_volumes(&[(0, 0, 1)]).unwrap();
    let without_peg = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-deleted-half-peg", &session, without_peg, 1);
}

/// Deleting only a modifier part of a cut object succeeds while keeping the cut relation intact.
#[test]
fn deleting_a_modifier_part_of_a_cut_object_keeps_the_cut_and_slices_like_native() {
    let mut session = cut_with_plug();
    separate(&mut session);
    let mut clipboard = Clipboard::default();
    load(MODIFIER)
        .copy_parts(&[(0, 0, 1)], &mut clipboard)
        .unwrap();
    session.paste_parts(1, 0, &clipboard).unwrap();
    assert_eq!(
        session.project().objects()[1].volumes()[2].volume_type(),
        ProjectVolumeType::ParameterModifier
    );
    session.delete_volumes(&[(1, 0, 2)]).unwrap();
    assert!(
        session
            .project()
            .objects()
            .iter()
            .all(|object| object.is_cut())
    );
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    assert_oracle_like_native("cut-deleted-modifier-part", &session, saved, 1);
}
