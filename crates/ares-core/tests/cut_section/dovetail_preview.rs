use ares_core::{
    CutFrame, CutGroove, CutGrooveCut, CutPlacement, PartType, PlaterSession, ProjectVolumeType,
    StlFile, StlImportOptions,
};

use super::{CUBE20, load, stl_bytes, tube20};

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
    let volume_of = |object: &ares_core::ProjectObject, volume: &ares_core::ProjectVolume| {
        let world = object.instances()[0].transform().then(volume.transform());
        let vertices = volume.mesh().vertices();
        let positions: Vec<f32> = volume
            .mesh()
            .triangles()
            .iter()
            .flatten()
            .map(|&index| world.transform_point(vertices[index as usize]))
            .flat_map(|p| [p.x as f32, p.y as f32, p.z as f32])
            .collect();
        mesh_volume(&positions)
    };
    session
        .project()
        .objects()
        .iter()
        .map(|object| {
            object
                .volumes()
                .iter()
                .map(|volume| volume_of(object, volume))
                .sum::<f64>()
        })
        .sum()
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
    let z = upper
        .positions
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| p[2])
        .sum::<f32>()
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
fn dovetail_preview_matches_perform_for_several_copies() {
    let mut session = load(CUBE20);
    session.delete_object(1).unwrap();
    session.increase_instances(0, 1).unwrap();
    let state = session.cut_plane_open(0, 1).unwrap();
    let frame = CutFrame {
        center: state.center,
        rotation: state.rotation,
    };
    let preview = session.cut_groove_preview(frame, default_groove()).unwrap();
    let preview_volume: f64 = preview
        .iter()
        .map(|part| mesh_volume(&part.positions))
        .sum();
    session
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
        .unwrap();
    let performed_volume = object_volume(&session);
    assert!(
        (preview_volume - performed_volume).abs() < 0.01,
        "preview {preview_volume} performed {performed_volume}"
    );
}

#[test]
fn dovetail_preview_matches_perform_for_several_parts() {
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
    let preview = multi.cut_groove_preview(frame, default_groove()).unwrap();
    let preview_volume: f64 = preview
        .iter()
        .map(|part| mesh_volume(&part.positions))
        .sum();
    multi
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
        .unwrap();
    let performed_volume = object_volume(&multi);
    assert!(
        (preview_volume - performed_volume).abs() < 0.01,
        "preview {preview_volume} performed {performed_volume}"
    );
}

fn box_stl(min: [f32; 3], max: [f32; 3]) -> Vec<u8> {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    let p = [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    let faces = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let tris = faces.map(|face| [p[face[0]], p[face[1]], p[face[2]]]);
    stl_bytes(&tris)
}

#[test]
fn dovetail_preview_marks_a_cube_inside_the_tongue_upper_for_several_parts() {
    let box_bytes = box_stl([-10.0, -10.0, 0.0], [10.0, 10.0, 10.0]);
    let cube_bytes = box_stl([-0.5, -0.5, 3.7], [0.5, 0.5, 4.7]);
    let mut session = PlaterSession::load_stl_files(
        &[
            StlFile {
                name: "box.stl",
                bytes: &box_bytes,
            },
            StlFile {
                name: "cube.stl",
                bytes: &cube_bytes,
            },
        ],
        StlImportOptions {
            as_multipart: true,
            auto_drop: false,
        },
    )
    .unwrap();
    let cube = session.project().objects()[0]
        .volumes()
        .iter()
        .position(|volume| volume.name().contains("cube"))
        .unwrap();
    session
        .set_part_type(&[(0, cube)], PartType::ParameterModifier)
        .unwrap();
    let state = session.cut_plane_open(0, 0).unwrap();
    assert!((state.center[2] - 5.0).abs() < 1e-9);
    let frame = CutFrame {
        center: state.center,
        rotation: state.rotation,
    };
    let groove = CutGroove {
        depth: 3.0,
        width: 4.0,
        ..default_groove()
    };
    let preview = session.cut_groove_preview(frame, groove).unwrap();
    let cube_parts: Vec<_> = preview
        .iter()
        .filter(|part| !part.model_part && !part.positions.is_empty())
        .filter(|part| {
            part.positions.as_chunks::<3>().0.iter().all(|p| {
                (p[0] - frame.center[0] as f32).abs() <= 0.51
                    && (p[1] - frame.center[1] as f32).abs() <= 0.51
                    && (3.69..=4.71).contains(&p[2])
            })
        })
        .collect();
    assert!(!cube_parts.is_empty(), "preview has no cube piece");
    assert!(
        cube_parts.iter().any(|part| part.upper),
        "the cube inside the tongue must be previewed as upper"
    );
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
    let upper = session
        .project()
        .objects()
        .iter()
        .find(|object| object.name().ends_with("_A"))
        .unwrap();
    assert!(
        upper.volumes().iter().any(|volume| {
            volume.volume_type() == ProjectVolumeType::ParameterModifier
                && volume.name().contains("cube")
        }),
        "the final cut must put the cube into the upper object"
    );
}
