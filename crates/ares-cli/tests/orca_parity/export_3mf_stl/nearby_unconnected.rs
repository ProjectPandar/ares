use std::path::Path;

use super::{ARCHIVE, archive_members, prepare_pair, run_export, square_stl, text_member};

#[path = "open_normal_directions.rs"]
mod open_normal_directions;

#[test]
fn imports_exact_cube() {
    compare(false, FacetOrder::Original);
}

#[test]
fn imports_cube_after_nearby_match_only() {
    compare(true, FacetOrder::Original);
}

#[test]
fn imports_cube_after_isolated_removal_only() {
    compare(false, FacetOrder::DetachedLast);
}

#[test]
fn removes_last_isolated_facet_after_nearby_matching() {
    compare(true, FacetOrder::DetachedLast);
}

#[test]
fn imports_exact_cube_with_last_facet_first() {
    compare(false, FacetOrder::LastFirst);
}

#[test]
fn moves_last_facet_into_first_isolated_slot_after_nearby_matching() {
    compare(true, FacetOrder::DetachedFirst);
}

fn compare(shifted: bool, order: FacetOrder) {
    compare_mesh(&cube(shifted, order), 12);
}

fn compare_mesh(stl: &[u8], facets: usize) {
    let Some((runner, native, ares)) = prepare_pair(stl) else {
        return;
    };
    let argv = [
        "--arrange",
        "0",
        "--orient",
        "0",
        "--export-3mf",
        ARCHIVE,
        "model.stl",
    ];
    run_export(runner.bin(), &native, &argv);
    let expected = archive_members(&native.join(ARCHIVE));
    let member = "3D/Objects/model.stl_1.model";
    let expected = text_member(&expected, member);
    assert_eq!(expected.matches("<vertex ").count(), 8);
    assert_eq!(expected.matches("<triangle ").count(), facets);

    run_export(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv);
    let actual = archive_members(&ares.join(ARCHIVE));
    let actual = text_member(&actual, member);
    let mismatch = expected
        .bytes()
        .zip(actual.bytes())
        .position(|(left, right)| left != right);
    assert!(
        mismatch.is_none() && expected.len() == actual.len(),
        "{member} differs at byte {mismatch:?} (Native {} bytes, Ares {} bytes) in {}",
        expected.len(),
        actual.len(),
        runner.work_dir().display()
    );
}

enum FacetOrder {
    Original,
    DetachedLast,
    LastFirst,
    DetachedFirst,
}

fn cube(shifted: bool, order: FacetOrder) -> Vec<u8> {
    const FACETS: usize = 84;
    const FACET_LEN: usize = 50;
    let mut stl = square_stl([0.0, 0.0], 10.0, 10.0);
    if shifted {
        let corner_start = FACETS + 2 * FACET_LEN + 12;
        for corner in stl[corner_start..corner_start + 36].as_chunks_mut::<12>().0 {
            corner[8..12].copy_from_slice(&10.0005_f32.to_le_bytes());
        }
    }
    match order {
        FacetOrder::Original => (),
        FacetOrder::LastFirst => stl[FACETS..].rotate_right(FACET_LEN),
        FacetOrder::DetachedFirst => insert_detached(&mut stl, FACETS),
        FacetOrder::DetachedLast => {
            let end = stl.len();
            insert_detached(&mut stl, end);
        }
    }
    stl
}

fn insert_detached(stl: &mut Vec<u8>, offset: usize) {
    let mut facet = [0; 50];
    let values = [
        0.0_f32, 0.0, 1.0, 60.0, 60.0, 15.0, 80.0, 60.0, 15.0, 60.0, 80.0, 15.0,
    ];
    for (field, value) in facet[..48].as_chunks_mut::<4>().0.iter_mut().zip(values) {
        *field = value.to_le_bytes();
    }
    stl[80..84].copy_from_slice(&13_u32.to_le_bytes());
    stl.splice(offset..offset, facet);
}
