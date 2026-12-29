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
    let connector = session.cut_connector_add(world).unwrap();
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
    session.cut_connector_add(world).unwrap();
    session.cut_connector_clear().unwrap();
    assert!(session.cut_plane_connectors().unwrap().is_empty());
    assert!(session.cut_connector_remove(0).is_err());
    session.cut_plane_close();
    assert!(session.cut_connector_add(world).is_err());
    assert!(session.cut_plane_connectors().is_err());
}
