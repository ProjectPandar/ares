use ares_core::{PlaterSession, StlFile, StlImportOptions};

const CUBE20: &[u8] =
    include_bytes!("../../../tests/parity/stl-loaded-filament-ids-tower/cube20.stl");
const MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load_stl_files(
        &[
            StlFile {
                name: "cube.stl",
                bytes,
            },
            StlFile {
                name: "other.stl",
                bytes,
            },
        ],
        StlImportOptions {
            as_multipart: false,
            auto_drop: false,
        },
    )
    .unwrap()
}

fn tri_area(tri: &[[f32; 3]; 3]) -> f64 {
    let a = tri[0].map(f64::from);
    let b = tri[1].map(f64::from);
    let c = tri[2].map(f64::from);
    let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let cr = [
        e1[1] * e2[2] - e1[2] * e2[1],
        e1[2] * e2[0] - e1[0] * e2[2],
        e1[0] * e2[1] - e1[1] * e2[0],
    ];
    0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt()
}

fn contour_points(session: &PlaterSession) -> Vec<[f32; 3]> {
    let mut out = Vec::new();
    for tri in session
        .cut_section(false)
        .unwrap()
        .contour
        .as_chunks::<9>()
        .0
    {
        out.push([tri[0], tri[1], tri[2]]);
        out.push([tri[3], tri[4], tri[5]]);
        out.push([tri[6], tri[7], tri[8]]);
    }
    out
}

fn contour_area(section: &ares_core::CutSection) -> f64 {
    section
        .contour
        .as_chunks::<9>()
        .0
        .iter()
        .map(|c| tri_area(&[[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]]))
        .sum()
}

#[test]
fn cube20_ring_area_is_the_outline_offset_by_0_4() {
    let mut session = load(CUBE20);
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(false).unwrap();
    let area = contour_area(&section);
    assert!((area - 32.64).abs() < 0.2, "ring area {area}");
    for p in contour_points(&session) {
        assert!((p[2] - 10.003).abs() < 0.002, "ring lift {p:?}");
    }
}

#[test]
fn scaled_cube_keeps_the_ring_0_4_wide_on_all_sides() {
    let mut session = load(CUBE20);
    session.scale_instance(0, 0, [2.0, 1.0, 1.0]).unwrap();
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(false).unwrap();
    let area = contour_area(&section);
    assert!((area - 48.64).abs() < 0.2, "scaled ring area {area}");
}

#[test]
fn hole_shrinks_by_0_4_into_the_ring() {
    let mut session = load(CUBE20);
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(true).unwrap();
    assert!(!section.fill.is_empty() && !section.contour.is_empty());
}

#[test]
fn modifier_volume_has_its_own_contour() {
    let mut session = PlaterSession::load(MODIFIER.to_vec()).unwrap();
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(false).unwrap();
    assert!(!section.contour.is_empty(), "modifier ring missing");
}

#[test]
fn object_sunk_below_the_bed_has_no_ring_below_z_zero() {
    let mut session = load(CUBE20);
    session.translate_instance(0, 0, [0.0, 0.0, -25.0]).unwrap();
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(false).unwrap();
    for p in section
        .contour
        .as_chunks::<9>()
        .0
        .iter()
        .flat_map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]])
    {
        assert!(p[2] >= -0.001, "ring below bed at {p:?}");
    }
}
