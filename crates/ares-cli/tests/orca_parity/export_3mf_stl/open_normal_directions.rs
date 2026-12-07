use super::{compare_mesh, square_stl};

#[path = "open_negative_volume.rs"]
mod open_negative_volume;

#[test]
fn imports_outward_closed_cube() {
    check(false, BoundaryFacet::Outward);
}

#[test]
fn fixes_reversed_facet_of_closed_cube() {
    check(false, BoundaryFacet::Reversed);
}

#[test]
fn preserves_opening_in_outward_shell() {
    check(true, BoundaryFacet::Outward);
}

#[test]
fn preserves_open_shell_geometry_when_only_normal_values_differ() {
    check(true, BoundaryFacet::WrongNormal);
}

#[test]
fn fixes_reversed_facet_next_to_open_edge() {
    check(true, BoundaryFacet::Reversed);
}

enum BoundaryFacet {
    Outward,
    WrongNormal,
    Reversed,
}

fn check(open: bool, boundary: BoundaryFacet) {
    compare_mesh(&cube(open, boundary), if open { 11 } else { 12 });
}

fn cube(open: bool, boundary: BoundaryFacet) -> Vec<u8> {
    let mut stl = square_stl([0.0, 0.0], 10.0, 10.0);
    let normals = [
        [0.0_f32, 0.0, -1.0],
        [0.0, 0.0, 1.0],
        [0.0, -1.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
    ];
    let facets = stl[84..].as_chunks_mut::<50>().0;
    for (index, facet) in facets.iter_mut().enumerate() {
        write_normal(facet, normals[index / 2]);
    }
    let facet = &mut facets[10];
    match boundary {
        BoundaryFacet::Outward => (),
        BoundaryFacet::WrongNormal => write_normal(facet, [0.25, 8.0, -5.0]),
        BoundaryFacet::Reversed => {
            let (first, second) = facet[12..36].split_at_mut(12);
            first.swap_with_slice(second);
        }
    }
    let count = if open { 11_u32 } else { 12 };
    stl[80..84].copy_from_slice(&count.to_le_bytes());
    stl.truncate(84 + count as usize * 50);
    stl
}

fn write_normal(facet: &mut [u8; 50], normal: [f32; 3]) {
    for (field, component) in facet[..12].as_chunks_mut::<4>().0.iter_mut().zip(normal) {
        *field = component.to_le_bytes();
    }
}
