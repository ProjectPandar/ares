//! Upstream parity tests for `ViewerImpl::reset`, detected options, `load()`
//! `TimeMode::Normal` fallback, `get_time_modes`, bounding boxes, and query
//! accessors (`ViewerImpl.cpp:974-1010,1150-1228,1609-1671`, `ViewerImpl.hpp:130-198`).

use ares_vgcode::{
    DEFAULT_BOUNDING_BOX_MOVE_TYPES, DEFAULT_EXTRUSION_BOUNDING_BOX_ROLES, GCodeExtrusionRole,
    GCodeInputData, MoveType, OptionType, PathVertex, TimeMode, ViewerImpl,
};

#[test]
fn reset_options_time_modes_bounding_boxes_and_queries_match_upstream() {
    let vertices = vec![
        PathVertex {
            move_type: MoveType::Travel,
            position: [-2.0, -3.0, 0.2],
            layer_id: 0,
            times: [1.0, 0.0],
            ..Default::default()
        },
        PathVertex {
            move_type: MoveType::PausePrint,
            position: [0.0, 0.0, 0.2],
            layer_id: 0,
            ..Default::default()
        },
        PathVertex {
            move_type: MoveType::Extrude,
            role: GCodeExtrusionRole::Perimeter,
            position: [1.0, 2.0, 0.2],
            layer_id: 0,
            extruder_id: 0,
            times: [3.0, 0.0],
            ..Default::default()
        },
        PathVertex {
            move_type: MoveType::Retract,
            position: [1.0, 2.0, 0.2],
            layer_id: 0,
            ..Default::default()
        },
        PathVertex {
            move_type: MoveType::Extrude,
            role: GCodeExtrusionRole::InternalInfill,
            position: [5.0, 7.0, 0.4],
            layer_id: 1,
            extruder_id: 1,
            times: [4.0, 0.0],
            ..Default::default()
        },
        PathVertex {
            move_type: MoveType::PausePrint,
            position: [5.0, 7.0, 0.4],
            layer_id: 1,
            ..Default::default()
        },
    ];

    let mut viewer = ViewerImpl::default();
    // Selecting Stealth before loading Normal-only data must fall back to Normal (`ViewerImpl.cpp:1227-1228`).
    viewer.set_time_mode(TimeMode::Stealth);
    viewer.load(GCodeInputData {
        spiral_vase_mode: true,
        vertices: vertices.clone(),
        ..Default::default()
    });

    assert_eq!(viewer.get_time_mode(), TimeMode::Normal);
    assert_eq!(viewer.get_time_modes(), vec![TimeMode::Normal]);
    assert_eq!(viewer.vertices()[2].layer_duration, 4.0);
    assert_eq!(viewer.vertices()[4].layer_duration, 4.0);

    // Detected options are sorted by OptionType order and deduplicated (`ViewerImpl.cpp:1150-1221`).
    assert_eq!(
        viewer.get_options(),
        &[
            OptionType::Travels,
            OptionType::Retractions,
            OptionType::PausePrints,
        ]
    );
    assert_eq!(viewer.get_options_count(), 3);

    // Query accessors (`ViewerImpl.hpp:130-198`).
    assert!(viewer.is_spiral_vase_mode());
    assert_eq!(viewer.get_vertices_count(), 6);
    assert_eq!(viewer.get_vertex_at(2).position, [1.0, 2.0, 0.2]);
    assert_eq!(viewer.get_vertex_at(99), PathVertex::default());
    assert_eq!(
        viewer.get_current_vertex(),
        viewer.get_vertex_at(viewer.get_current_vertex_id())
    );
    assert_eq!(viewer.get_layers_count(), 2);
    assert_eq!(viewer.get_layer_z(0), 0.2);
    assert_eq!(viewer.get_layer_z(1), 0.4);
    assert_eq!(viewer.get_layers_zs(), vec![0.2, 0.4]);
    assert_eq!(viewer.get_layer_id_at(0.3), 1);
    assert_eq!(viewer.get_layers_estimated_times(), vec![4.0, 4.0]);
    assert_eq!(viewer.get_used_extruders_count(), 2);
    assert_eq!(viewer.get_extrusion_roles_count(), 2);

    // Bounding boxes (`ViewerImpl.cpp:1643-1671`).
    assert_eq!(
        viewer.get_bounding_box(&DEFAULT_BOUNDING_BOX_MOVE_TYPES),
        [[-2.0, -3.0, 0.2], [5.0, 7.0, 0.4]]
    );
    assert_eq!(
        viewer.get_bounding_box(&[MoveType::Extrude]),
        [[1.0, 2.0, 0.2], [5.0, 7.0, 0.4]]
    );
    assert_eq!(
        viewer.get_bounding_box(&[MoveType::Wipe]),
        [[f32::MAX; 3], [-f32::MAX; 3]]
    );
    assert_eq!(
        viewer.get_extrusion_bounding_box(&DEFAULT_EXTRUSION_BOUNDING_BOX_ROLES),
        [[1.0, 2.0, 0.2], [5.0, 7.0, 0.4]]
    );
    assert_eq!(
        viewer.get_extrusion_bounding_box(&[GCodeExtrusionRole::Perimeter]),
        [[1.0, 2.0, 0.2], [1.0, 2.0, 0.2]]
    );
    assert_eq!(
        viewer.get_extrusion_bounding_box(&[GCodeExtrusionRole::Skirt]),
        [[f32::MAX; 3], [-f32::MAX; 3]]
    );

    // Loading data with Stealth time retains TimeMode::Stealth and reports both modes.
    let mut stealth_vertices = vertices;
    stealth_vertices[2].times[1] = 5.0;
    viewer.set_time_mode(TimeMode::Stealth);
    viewer.load(GCodeInputData {
        vertices: stealth_vertices,
        ..Default::default()
    });
    assert_eq!(viewer.get_time_mode(), TimeMode::Stealth);
    assert_eq!(
        viewer.get_time_modes(),
        vec![TimeMode::Normal, TimeMode::Stealth]
    );
    assert_eq!(viewer.vertices()[2].layer_duration, 5.0);

    // reset() clears all loaded state (`ViewerImpl.cpp:974-1010`).
    viewer.reset();
    assert_eq!(viewer.get_vertices_count(), 0);
    assert_eq!(viewer.get_layers_count(), 0);
    assert_eq!(viewer.get_options_count(), 0);
    assert_eq!(viewer.get_used_extruders_count(), 0);
    assert_eq!(viewer.get_extrusion_roles_count(), 0);
    assert_eq!(viewer.get_estimated_time(), 0.0);
    assert_eq!(viewer.get_travels_estimated_time(), 0.0);
    assert!(viewer.get_time_modes().is_empty());
    assert!(viewer.enabled_segments().is_empty());
    assert!(viewer.enabled_options().is_empty());
    assert!(!viewer.has_translucent_toolpaths());
    assert_eq!(viewer.get_vertex_at(0), PathVertex::default());
}
