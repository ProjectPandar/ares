use ares_core::{
    CutFrame, CutGroove, CutGrooveCut, CutPlacement, CutSection, PlaterSession, StlFile,
    StlImportOptions,
};

const CUBE20: &[u8] =
    include_bytes!("../../../tests/parity/stl-loaded-filament-ids-tower/cube20.stl");
const MODIFIER: &[u8] =
    include_bytes!("../../../tests/parity/planar-cut/split-nonmodel-modifier.3mf");

fn stl_bytes(triangles: &[[[f32; 3]; 3]]) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    out.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for tri in triangles {
        out.extend_from_slice(&[0u8; 12]);
        for p in tri {
            for value in p {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

fn tube20() -> Vec<u8> {
    let (o, i, z0, z1) = (10.0_f32, 5.0_f32, 0.0_f32, 20.0_f32);
    let corners = [[-o, -o], [o, -o], [o, o], [-o, o]];
    let inner = [[-i, -i], [i, -i], [i, i], [-i, i]];
    let mut tris = Vec::new();
    let quad = |tris: &mut Vec<[[f32; 3]; 3]>, a, b, c, d| {
        tris.push([a, b, c]);
        tris.push([a, c, d]);
    };
    for k in 0..4 {
        let n = (k + 1) % 4;
        let (oa, ob) = (corners[k], corners[n]);
        let (ia, ib) = (inner[k], inner[n]);
        let ob0 = [ob[0], ob[1], z0];
        let oa0 = [oa[0], oa[1], z0];
        let oa1 = [oa[0], oa[1], z1];
        let ob1 = [ob[0], ob[1], z1];
        let ib0 = [ib[0], ib[1], z0];
        let ia0 = [ia[0], ia[1], z0];
        let ia1 = [ia[0], ia[1], z1];
        let ib1 = [ib[0], ib[1], z1];
        quad(&mut tris, oa1, oa0, ob0, ob1);
        quad(&mut tris, ia1, ib1, ib0, ia0);
        quad(&mut tris, oa1, ob1, ib1, ia1);
        quad(&mut tris, oa0, ia0, ib0, ob0);
    }
    assert_eq!(tris.len(), 32);
    stl_bytes(&tris)
}

fn load(bytes: &[u8]) -> PlaterSession {
    PlaterSession::load_stl_files(
        &[
            StlFile {
                name: "cube.stl",
                bytes,
            },
            StlFile {
                name: "other.stl",
                bytes: CUBE20,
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

fn area_of(points: &[f32]) -> f64 {
    points
        .as_chunks::<9>()
        .0
        .iter()
        .map(|c| tri_area(&[[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]]))
        .sum()
}

fn contour_area(section: &CutSection) -> f64 {
    area_of(&section.contour)
}

fn contour_points(section: &CutSection) -> Vec<[f32; 3]> {
    section
        .contour
        .as_chunks::<9>()
        .0
        .iter()
        .flat_map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]])
        .collect()
}

#[test]
fn ring_area_is_the_outline_offset_by_0_4() {
    let mut session = load(CUBE20);
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(false, false).unwrap();
    let area = contour_area(&section);
    assert!((area - 32.64).abs() < 0.2, "ring area {area}");
    for p in contour_points(&section) {
        assert!((p[2] - 10.003).abs() < 0.002, "ring lift {p:?}");
    }
}

#[test]
fn scaled_cube_keeps_the_ring_0_4_wide_on_all_sides() {
    let mut session = load(CUBE20);
    session.scale_instance(0, 0, [2.0, 1.0, 1.0]).unwrap();
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(false, false).unwrap();
    let area = contour_area(&section);
    assert!((area - 48.64).abs() < 0.2, "scaled ring area {area}");
}

#[test]
fn vertical_plane_ring_stays_0_4_outside_the_standing_cube() {
    let mut session = load(CUBE20);
    session.cut_plane_open(0, 0).unwrap();
    session.cut_plane_set_rotation([90.0, 0.0, 0.0]).unwrap();
    let section = session.cut_section(false, false).unwrap();
    let area = contour_area(&section);
    assert!((area - 32.64).abs() < 0.2, "vertical ring area {area}");
    let points = contour_points(&section);
    let max_z = points.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
    let min_z = points.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
    assert!((max_z - 20.4).abs() < 0.2, "highest {max_z}");
    assert!((min_z + 0.4).abs() < 0.2, "lowest {min_z}");
}

#[test]
fn sunk_cube_vertical_plane_ring_is_clipped_at_the_bed() {
    let mut session = load(CUBE20);
    session.translate_instance(0, 0, [0.0, 0.0, -5.0]).unwrap();
    session.cut_plane_open(0, 0).unwrap();
    session.cut_plane_set_rotation([90.0, 0.0, 0.0]).unwrap();
    let section = session.cut_section(false, false).unwrap();
    let area = contour_area(&section);
    assert!((area - 28.64).abs() < 0.2, "sunk vertical ring area {area}");
}

#[test]
fn horizontal_cut_below_the_bed_depends_on_the_view_side() {
    let mut session = load(CUBE20);
    session.translate_instance(0, 0, [0.0, 0.0, -25.0]).unwrap();
    session.cut_plane_open(0, 0).unwrap();
    let above = session.cut_section(false, false).unwrap();
    assert!(
        (contour_area(&above) - 32.64).abs() < 0.2,
        "above area {}",
        contour_area(&above)
    );
    let below = session.cut_section(false, true).unwrap();
    assert!(
        below.contour.is_empty(),
        "below ring len {}",
        below.contour.len()
    );
}

#[test]
fn from_below_half_height_ring_is_lifted_downwards() {
    let mut session = load(CUBE20);
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(false, true).unwrap();
    let area = contour_area(&section);
    assert!((area - 32.64).abs() < 0.2, "below ring area {area}");
    for p in contour_points(&section) {
        assert!((p[2] - 9.997).abs() < 0.002, "below ring lift {p:?}");
    }
}

#[test]
fn section_caps_keeps_the_horizontal_fill_from_above() {
    let mut session = load(CUBE20);
    session.delete_object(1).unwrap();
    let out = session.section_caps([0.0, 0.0, 1.0], 0.5, None).unwrap();
    let area = area_of(&out[1..]);
    assert!((area - 400.0).abs() < 1.0, "caps area {area}");
}

#[test]
fn square_tube_ring_goes_into_the_hole() {
    let tube = tube20();
    let mut session = load(&tube);
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(true, false).unwrap();
    let area = contour_area(&section);
    assert!((area - 48.0).abs() < 0.2, "tube ring area {area}");
    let fill = area_of(&section.fill);
    assert!((fill - 300.0).abs() < 0.5, "tube fill area {fill}");
}

#[test]
fn modifier_volume_has_its_own_contour() {
    let mut session = PlaterSession::load(MODIFIER.to_vec()).unwrap();
    session.cut_plane_open(0, 0).unwrap();
    let section = session.cut_section(false, false).unwrap();
    assert!(!section.contour.is_empty(), "modifier ring missing");
}

#[test]
fn sunk_cube_tilted_from_below_has_no_fill_below_the_bed() {
    let mut session = load(CUBE20);
    session.translate_instance(0, 0, [0.0, 0.0, -5.0]).unwrap();
    session.cut_plane_open(0, 0).unwrap();
    for degrees in [[90.0, 0.0, 0.0], [45.0, 0.0, 0.0]] {
        session.cut_plane_set_rotation(degrees).unwrap();
        let section = session.cut_section(true, true).unwrap();
        assert!(!section.fill.is_empty(), "no fill at {degrees:?}");
        if degrees[0] == 90.0 {
            let area = area_of(&section.fill);
            assert!((area - 300.0).abs() < 1.0, "90 degree fill area {area}");
        }
        for p in section
            .fill
            .as_chunks::<9>()
            .0
            .iter()
            .flat_map(|c| [[c[0], c[1], c[2]], [c[3], c[4], c[5]], [c[6], c[7], c[8]]])
        {
            assert!(p[2] >= -0.01, "fill below bed at {degrees:?}: {p:?}");
        }
    }
}

fn mesh_volume(positions: &[f32]) -> f64 {
    let mut total = 0.0;
    for tri in positions.as_chunks::<9>().0 {
        let a = [f64::from(tri[0]), f64::from(tri[1]), f64::from(tri[2])];
        let b = [f64::from(tri[3]), f64::from(tri[4]), f64::from(tri[5])];
        let c = [f64::from(tri[6]), f64::from(tri[7]), f64::from(tri[8])];
        total += a[0] * (b[1] * c[2] - b[2] * c[1])
            + a[1] * (b[2] * c[0] - b[0] * c[2])
            + a[2] * (b[0] * c[1] - b[1] * c[0]);
    }
    (total / 6.0).abs()
}

fn object_volume(session: &PlaterSession) -> f64 {
    let mut total = 0.0;
    for object in session.project().objects() {
        for volume in object.volumes() {
            let world = object.instances()[0].transform().then(volume.transform());
            let vertices = volume.mesh().vertices();
            let mut positions = Vec::new();
            for tri in volume.mesh().triangles() {
                for &index in tri {
                    let p = world.transform_point(vertices[index as usize]);
                    positions.extend_from_slice(&[p.x as f32, p.y as f32, p.z as f32]);
                }
            }
            total += mesh_volume(&positions);
        }
    }
    total
}

#[test]
fn dovetail_preview_matches_perform_and_leaves_the_session_alone() {
    let mut session = load(CUBE20);
    session.delete_object(1).unwrap();
    session.scale_instance(0, 0, [3.0, 2.0, 1.5]).unwrap();
    let state = session.cut_plane_open(0, 0).unwrap();
    let frame = CutFrame {
        center: state.center,
        rotation: state.rotation,
    };
    let groove = CutGroove {
        depth: 3.0,
        width: 6.0,
        flap_angle_degrees: 60.0,
        groove_angle_degrees: 0.0,
        depth_tolerance: 0.1,
        width_tolerance: 0.1,
        count: 1,
        gap: 10.0,
    };
    let before = session.project().objects().len();
    let name = session.project().objects()[0].name().to_owned();
    let parts = session.cut_groove_preview(frame, groove).unwrap();
    assert_eq!(parts.len(), 2);
    assert_ne!(parts[0].upper, parts[1].upper);
    let upper = parts.iter().find(|part| part.upper).unwrap();
    let z = upper.positions.chunks_exact(3).map(|p| p[2]).sum::<f32>()
        / (upper.positions.len() / 3) as f32;
    assert!(
        z > frame.center[2] as f32,
        "upper part z {z} vs {}",
        frame.center[2]
    );
    assert!(parts.iter().all(|part| part.model_part));
    assert_eq!(session.project().objects().len(), before);
    assert_eq!(session.project().objects()[0].name(), name);
    assert!(session.cut_plane_state().is_some());
    let preview_volume: f64 = parts.iter().map(|part| mesh_volume(&part.positions)).sum();
    session
        .cut_with_groove(
            (0, 0),
            frame,
            CutGrooveCut {
                groove,
                keep: [true, true],
                placement: CutPlacement::default(),
            },
            false,
        )
        .unwrap();
    let performed_volume = object_volume(&session);
    assert!(
        (preview_volume - performed_volume).abs() < 0.01,
        "preview {preview_volume} performed {performed_volume}"
    );
}

fn default_groove() -> CutGroove {
    CutGroove {
        depth: 3.0,
        width: 6.0,
        flap_angle_degrees: 60.0,
        groove_angle_degrees: 0.0,
        depth_tolerance: 0.1,
        width_tolerance: 0.1,
        count: 1,
        gap: 10.0,
    }
}

#[test]
fn dovetail_preview_refuses_several_copies_like_perform_cut() {
    let mut session = load(CUBE20);
    session.delete_object(1).unwrap();
    session.increase_instances(0, 1).unwrap();
    let state = session.cut_plane_open(0, 1).unwrap();
    let frame = CutFrame {
        center: state.center,
        rotation: state.rotation,
    };
    let preview = session
        .cut_groove_preview(frame, default_groove())
        .unwrap_err();
    let perform = session
        .cut_with_groove(
            (0, 1),
            frame,
            CutGrooveCut {
                groove: default_groove(),
                keep: [true, true],
                placement: CutPlacement::default(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(preview.to_string(), perform.to_string());
    assert!(
        preview
            .to_string()
            .contains("one solid volume and one instance")
    );
}

#[test]
fn dovetail_preview_refuses_several_parts_like_perform_cut() {
    let bytes = tube20();
    let mut multi = PlaterSession::load_stl_files(
        &[
            StlFile {
                name: "cube.stl",
                bytes: CUBE20,
            },
            StlFile {
                name: "tube.stl",
                bytes: &bytes,
            },
        ],
        StlImportOptions {
            as_multipart: true,
            auto_drop: false,
        },
    )
    .unwrap();
    let state = multi.cut_plane_open(0, 0).unwrap();
    let frame = CutFrame {
        center: state.center,
        rotation: state.rotation,
    };
    let preview = multi
        .cut_groove_preview(frame, default_groove())
        .unwrap_err();
    let perform = multi
        .cut_with_groove(
            (0, 0),
            frame,
            CutGrooveCut {
                groove: default_groove(),
                keep: [true, true],
                placement: CutPlacement::default(),
            },
            false,
        )
        .unwrap_err();
    assert_eq!(preview.to_string(), perform.to_string());
    assert!(
        preview
            .to_string()
            .contains("one solid volume and one instance")
    );
}

#[test]
fn dovetail_preview_upper_side_comes_from_the_cut_for_a_deep_groove_in_a_thin_plate() {
    let mut session = load(CUBE20);
    session.delete_object(1).unwrap();
    session.scale_instance(0, 0, [1.0, 1.0, 0.2]).unwrap();
    let state = session.cut_plane_open(0, 0).unwrap();
    let frame = CutFrame {
        center: state.center,
        rotation: state.rotation,
    };
    let groove = CutGroove {
        depth: 2.5,
        width: 4.0,
        ..default_groove()
    };
    let parts = session.cut_groove_preview(frame, groove).unwrap();
    assert_eq!(parts.len(), 2);
    let upper = parts.iter().find(|part| part.upper).unwrap();
    let lower = parts.iter().find(|part| !part.upper).unwrap();
    let mean_z = |part: &ares_core::CutGroovePreviewPart| {
        part.positions.chunks_exact(3).map(|p| p[2]).sum::<f32>()
            / (part.positions.len() / 3) as f32
    };
    assert!(mean_z(upper) > frame.center[2] as f32);
    assert!(mean_z(lower) < frame.center[2] as f32);
}
