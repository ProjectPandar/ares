use super::{BoundaryFacet, compare_mesh, cube};

#[test]
fn preserves_closed_outward_shell() {
    check(false, false);
}

#[test]
fn reverses_closed_inward_shell() {
    check(false, true);
}

#[test]
fn preserves_open_outward_shell() {
    check(true, false);
}

#[test]
fn reverses_all_facets_of_open_inward_shell() {
    check(true, true);
}

fn check(open: bool, inward: bool) {
    let mut stl = cube(open, BoundaryFacet::Outward);
    if inward {
        for facet in stl[84..].as_chunks_mut::<50>().0 {
            reverse(facet);
        }
    }
    compare_mesh(&stl, if open { 11 } else { 12 });
}

fn reverse(facet: &mut [u8; 50]) {
    for field in facet[..12].as_chunks_mut::<4>().0 {
        *field = (-f32::from_le_bytes(*field)).to_le_bytes();
    }
    let (first, second) = facet[12..36].split_at_mut(12);
    first.swap_with_slice(second);
}
