//! Cut-plane grabbers, Shift cut line and editable connectors
//! (`GLGizmoCut.cpp:1754-1900,3840-3960`, `Model.hpp:262-351`).

use crate::runner::repo_root;
use ares_core::{
    CutConnectorType, CutPlaneCutLine, CutPlaneDragMove, CutPlaneDragRotate, PlaterSession,
};

const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";

fn prism() -> Vec<u8> {
    std::fs::read(repo_root().join(PRISM)).unwrap()
}

fn open() -> (PlaterSession, ares_core::CutPlaneState) {
    let mut session = PlaterSession::load(prism()).unwrap();
    let state = session.cut_plane_open(0, 0).unwrap();
    (session, state)
}

fn add_plug(session: &mut PlaterSession, world: [f64; 3]) -> ares_core::CutConnector {
    let template = ares_core::CutConnector {
        position: [0.0; 3],
        rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        radius: 1.25,
        height: 3.0,
        radius_tolerance: 0.0,
        height_tolerance: 0.1,
        z_angle: 0.0,
        attributes: ares_core::CutConnectorAttributes {
            kind: ares_core::CutConnectorType::Plug,
            style: ares_core::CutConnectorStyle::Prism,
            shape: ares_core::CutConnectorShape::Circle,
        },
        space_proportion: 0.3,
        bulge_proportion: 0.15,
    };
    session.cut_connector_add_with(world, template).unwrap()
}

#[test]
fn cut_plane_grabbers_move_rotate_flip_and_cut_line() {
    let (mut session, state) = open();
    let center = state.center;
    assert_eq!(state.connection_length, 0.5 * state.radius);
    assert_eq!(state.grabber_radius, 0.85 * state.connection_length);
    assert_eq!(state.snap_coarse_in, state.grabber_radius / 3.0);
    assert_eq!(state.snap_coarse_out, 2.0 * state.snap_coarse_in);
    assert_eq!(state.snap_fine_in, 0.85 * state.connection_length);
    assert_eq!(state.snap_fine_out, 1.15 * state.connection_length);

    let shifted = session.cut_plane_shift(1.0).unwrap();
    assert!((shifted.center[2] - (center[2] + 1.0)).abs() < 1e-12);

    let flipped = session.cut_plane_flip().unwrap();
    assert!(flipped.rotation[6].abs() < 1e-12);
    assert!(flipped.rotation[7].abs() < 1e-12);
    assert!((flipped.rotation[8] + 1.0).abs() < 1e-12);
    assert!((flipped.rotation[8].powi(2) + flipped.rotation[6].powi(2)).sqrt() - 1.0 < 1e-12);

    session.cut_plane_reset().unwrap();
    let start = [center[0], center[1], center[2] + state.connection_length];
    let ray_origin = [start[0], start[1], start[2] + 10.0];
    let direction = [
        0.0,
        -std::f64::consts::FRAC_1_SQRT_2,
        -std::f64::consts::FRAC_1_SQRT_2,
    ];
    let moved = session
        .cut_plane_drag_move(CutPlaneDragMove {
            axis: 2,
            start,
            ray_origin,
            ray_direction: direction,
            snap: true,
        })
        .unwrap();
    let along = (ray_origin[2] - start[2]) * std::f64::consts::FRAC_1_SQRT_2;
    let projection = (ray_origin[2] - along * std::f64::consts::FRAC_1_SQRT_2) - start[2];
    let expected_projection = projection.round();
    assert!((moved.center[2] - (center[2] + expected_projection)).abs() < 1e-9);

    session.cut_plane_reset().unwrap();
    let rotated = session
        .cut_plane_drag_rotate(CutPlaneDragRotate {
            axis: 0,
            start_rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            ray_origin: [center[0] + 5.0, center[1] - 0.1, center[2]],
            ray_direction: [-1.0, 0.0, 0.0],
        })
        .unwrap();
    assert!(rotated.rotation[6].abs() < 1e-9);
    assert!((rotated.rotation[7] + 1.0).abs() < 1e-9);
    assert!(rotated.rotation[8].abs() < 1e-9);

    session.cut_plane_reset().unwrap();
    let shortest = session
        .cut_plane_cut_line(CutPlaneCutLine {
            begin: [center[0], center[1], center[2]],
            end: [center[0] + 1.0, center[1], center[2]],
            ray_direction: [0.0, 0.0, -1.0],
        })
        .unwrap();
    assert!(!shortest);
    let accepted = session
        .cut_plane_cut_line(CutPlaneCutLine {
            begin: [center[0] - 10.0, center[1], center[2]],
            end: [center[0] + 10.0, center[1], center[2]],
            ray_direction: [0.0, 0.0, -1.0],
        })
        .unwrap();
    assert!(accepted);
    let line_state = session.cut_plane_state().unwrap();
    assert!(line_state.rotation[6].abs() < 1e-9);
    assert!((line_state.rotation[7] - 1.0).abs() < 1e-9);
    assert!(line_state.rotation[8].abs() < 1e-9);
    assert!((line_state.center[1] - center[1]).abs() < 1e-9);
}

#[test]
fn cut_plane_connectors_add_move_project_and_remove() {
    let (mut session, state) = open();
    assert!(session.cut_plane_connectors().unwrap().is_empty());
    let offset = {
        let point = session.project().objects()[0].instances()[0]
            .transform()
            .transform_point(ares_core::Point3d::new(0.0, 0.0, 0.0));
        [point.x, point.y, point.z]
    };
    let world = [state.center[0] + 1.0, state.center[1], state.center[2]];
    let connector = add_plug(&mut session, world);
    assert_eq!(connector.attributes.kind, CutConnectorType::Plug);
    assert_eq!(
        connector.position,
        [
            world[0] - offset[0],
            world[1] - offset[1],
            world[2] - offset[2]
        ]
    );
    assert_eq!(connector.radius, 1.25);
    assert_eq!(connector.height, 3.0);
    assert_eq!(connector.rotation, state.rotation);

    let moved_world = [state.center[0], state.center[1] + 2.0, state.center[2]];
    let moved = session.cut_connector_move(0, moved_world).unwrap();
    assert_eq!(
        moved.position,
        [
            moved_world[0] - offset[0],
            moved_world[1] - offset[1],
            moved_world[2] - offset[2]
        ]
    );
    assert_eq!(session.cut_plane_connectors().unwrap().len(), 1);
    assert_eq!(
        session.project().objects()[0].cut_connectors()[0].position,
        moved.position
    );

    let shifted = session.cut_plane_shift(1.0).unwrap();
    let projected = session.cut_plane_connectors().unwrap()[0].position;
    assert!(
        (projected[2] + offset[2] - shifted.center[2]).abs() < 1e-9,
        "connector must stay on the moved plane"
    );

    let removed = session.cut_connector_remove(0).unwrap();
    assert_eq!(removed.position, projected);
    assert!(session.cut_plane_connectors().unwrap().is_empty());
    add_plug(&mut session, world);
    session.cut_connector_clear().unwrap();
    assert!(session.cut_plane_connectors().unwrap().is_empty());
    assert!(session.cut_connector_remove(0).is_err());
    session.cut_plane_close();
    assert!(
        session
            .cut_connector_add_with(world, plug_template())
            .is_err()
    );
    assert!(session.cut_plane_connectors().is_err());
}

fn plug_template() -> ares_core::CutConnector {
    let mut session = PlaterSession::load(prism()).unwrap();
    let _ = session.cut_plane_open(0, 0).unwrap();
    let mut template = ares_core::CutConnector {
        position: [0.0; 3],
        rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        radius: 1.25,
        height: 3.0,
        radius_tolerance: 0.0,
        height_tolerance: 0.1,
        z_angle: 0.0,
        attributes: ares_core::CutConnectorAttributes {
            kind: ares_core::CutConnectorType::Plug,
            style: ares_core::CutConnectorStyle::Prism,
            shape: ares_core::CutConnectorShape::Circle,
        },
        space_proportion: 0.3,
        bulge_proportion: 0.15,
    };
    template.position = [0.0; 3];
    template
}

fn axis_plane(axis: u8) -> [[f64; 3]; 3] {
    match axis {
        0 => [[0.0, -1.0, 0.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]],
        1 => [[0.0, 0.0, 1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        _ => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    }
}

fn multiply_transpose(matrix: [[f64; 3]; 3], vector: [f64; 3]) -> [f64; 3] {
    [
        matrix[0][0] * vector[0] + matrix[1][0] * vector[1] + matrix[2][0] * vector[2],
        matrix[0][1] * vector[0] + matrix[1][1] * vector[1] + matrix[2][1] * vector[2],
        matrix[0][2] * vector[0] + matrix[1][2] * vector[1] + matrix[2][2] * vector[2],
    ]
}

fn expected_rotation(axis: u8, angle: f64) -> [f64; 9] {
    let (sin, cos) = angle.sin_cos();
    match axis {
        0 => [1.0, 0.0, 0.0, 0.0, cos, sin, 0.0, -sin, cos],
        1 => [cos, 0.0, sin, 0.0, 1.0, 0.0, -sin, 0.0, cos],
        _ => [cos, sin, 0.0, -sin, cos, 0.0, 0.0, 0.0, 1.0],
    }
}

#[test]
fn cut_plane_rotation_grabbers_follow_original_angle_and_rings() {
    let (mut session, state) = open();
    let center = state.center;
    let coarse = (state.snap_coarse_in + state.snap_coarse_out) * 0.5;
    let fine = (state.snap_fine_in + state.snap_fine_out) * 0.5;
    let outside = state.snap_fine_out + 2.0;
    for axis in 0..3u8 {
        for degrees in [0.0_f64, 30.0, 90.0, 200.0, 330.0] {
            for (radius, snap) in [(outside, 0.0_f64), (coarse, 45.0), (fine, 5.0)] {
                session.cut_plane_reset().unwrap();
                let angle = degrees.to_radians();
                let local = [radius * angle.cos(), radius * angle.sin(), 0.0];
                let plane = axis_plane(axis);
                let offset = multiply_transpose(plane, local);
                let world = [
                    center[0] + offset[0],
                    center[1] + offset[1],
                    center[2] + offset[2],
                ];
                let normal = multiply_transpose(plane, [0.0, 0.0, 1.0]);
                let origin = [
                    world[0] + normal[0] * 5.0,
                    world[1] + normal[1] * 5.0,
                    world[2] + normal[2] * 5.0,
                ];
                let rotated = session
                    .cut_plane_drag_rotate(CutPlaneDragRotate {
                        axis,
                        start_rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                        ray_origin: origin,
                        ray_direction: [-normal[0], -normal[1], -normal[2]],
                    })
                    .unwrap();
                let base = if snap > 0.0 {
                    let step = snap.to_radians();
                    step * (angle / step).round()
                } else {
                    angle
                };
                let theta = base
                    + if axis == 1 {
                        0.0
                    } else {
                        std::f64::consts::FRAC_PI_2
                    };
                let expected = expected_rotation(axis, theta);
                for index in 0..9 {
                    assert!(
                        (rotated.rotation[index] - expected[index]).abs() < 1e-9,
                        "axis {axis} degrees {degrees} radius {radius}: {:?} != {expected:?}",
                        rotated.rotation
                    );
                }
                if axis == 1 && degrees == 0.0 && snap == 0.0 {
                    // Y grabber at 0 degrees must write the reset matrix back too.
                    session
                        .cut_plane_drag_rotate(CutPlaneDragRotate {
                            axis,
                            start_rotation: rotated.rotation,
                            ray_origin: origin,
                            ray_direction: [-normal[0], -normal[1], -normal[2]],
                        })
                        .unwrap();
                }
            }
        }
    }
}

#[test]
fn cut_plane_transformed_box_uses_volume_vertices() {
    let model =
        std::fs::read(repo_root().join("tests/parity/planar-cut/split-flat-solid-sheet4.3mf"))
            .unwrap();
    let mut session = PlaterSession::load(model).unwrap();
    let state = session.cut_plane_open(0, 0).unwrap();
    let rotated = session.cut_plane_set_rotation([40.0, 30.0, 20.0]).unwrap();
    let r = rotated.rotation;
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    let mut hull_max_z = f64::NEG_INFINITY;
    let local_z = |point: [f64; 3]| {
        let relative = [
            point[0] - rotated.initial_center[0],
            point[1] - rotated.initial_center[1],
            point[2] - rotated.initial_center[2],
        ];
        r[6] * relative[0] + r[7] * relative[1] + r[8] * relative[2]
    };
    let object = &session.project().objects()[0];
    let selected = &object.instances()[0];
    for volume in object.volumes() {
        let transform = selected.transform().then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let point = transform.transform_point(*vertex);
            for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
                minimum[axis] = minimum[axis].min(value);
                maximum[axis] = maximum[axis].max(value);
            }
            hull_max_z = hull_max_z.max(local_z([point.x, point.y, point.z]));
        }
    }
    let mut old_max_z = f64::NEG_INFINITY;
    for index in 0..8 {
        let corner = [
            if index & 1 == 0 {
                minimum[0]
            } else {
                maximum[0]
            },
            if index & 2 == 0 {
                minimum[1]
            } else {
                maximum[1]
            },
            if index & 4 == 0 {
                minimum[2]
            } else {
                maximum[2]
            },
        ];
        old_max_z = old_max_z.max(local_z(corner));
    }
    assert!(
        old_max_z - hull_max_z > 1.0,
        "fixture must expose corner inflation"
    );
    let distance = 0.5 * (old_max_z + hull_max_z);
    let normal = [r[6], r[7], r[8]];
    let target = [
        rotated.initial_center[0] + normal[0] * distance,
        rotated.initial_center[1] + normal[1] * distance,
        rotated.initial_center[2] + normal[2] * distance,
    ];
    let after = session.cut_plane_set_center(target).unwrap();
    assert_eq!(after.center, rotated.initial_center);
    let _ = state;
}
