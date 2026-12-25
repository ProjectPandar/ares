//! The two answers for a part of a cut object (`docs/architecture/2026-12-25-plater-cut-info.md`).

use ares_core::{
    ConfigOverrides, CutDowel, CutDowelShape, CutPlug, CutPlugShape, CutPlugStyle, PlaterSession,
};

use super::{assert_oracle_like_native, load};

/// A 10 x 14 x 12 prism at (135.5, 136, 6).
const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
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
