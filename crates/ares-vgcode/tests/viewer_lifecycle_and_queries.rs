//! Upstream parity tests for `ViewerImpl::reset`, detected options, `load()`
//! `TimeMode::Normal` fallback, `get_time_modes`, bounding boxes, and query
//! accessors (`ViewerImpl.cpp:974-1010,1150-1228,1609-1671`, `ViewerImpl.hpp:130-198`).

use ares_vgcode::{
    DEFAULT_BOUNDING_BOX_MOVE_TYPES, DEFAULT_EXTRUSION_BOUNDING_BOX_ROLES, DEFAULT_RANGES_COLORS,
    DUMMY_COLOR, GCodeExtrusionRole, GCodeInputData, MoveType, OptionType, PathVertex, TimeMode,
    ViewType, ViewerImpl,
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

#[test]
fn load_populates_color_ranges_and_reset_clears_ranges_and_palettes() {
    let v0 = PathVertex {
        move_type: MoveType::Extrude,
        role: GCodeExtrusionRole::Perimeter,
        position: [0.0, 0.0, 0.2],
        height: 0.2,
        width: 0.4,
        feedrate: 25.0,
        layer_id: 0,
        extruder_id: 0,
        color_id: 0,
        times: [2.0, 0.0],
        ..Default::default()
    };
    let v1 = PathVertex {
        move_type: MoveType::Extrude,
        role: GCodeExtrusionRole::Perimeter,
        position: [10.0, 0.0, 0.4],
        height: 0.4,
        width: 0.6,
        feedrate: 60.0,
        layer_id: 1,
        extruder_id: 0,
        color_id: 0,
        times: [5.0, 0.0],
        ..Default::default()
    };

    let mut viewer = ViewerImpl::default();
    viewer.set_view_type(ViewType::Speed);
    viewer.set_translucent_filaments(true);
    viewer.load(GCodeInputData {
        vertices: vec![v0.clone(), v1.clone()],
        tools_colors: vec![[12, 34, 56, 128]],
        color_print_colors: vec![[78, 90, 123, 128]],
        spiral_vase_mode: false,
    });

    // ViewerImpl.cpp:1289-1295: load() populates color ranges before any colors() call.
    assert_eq!(
        viewer
            .get_color_range(ViewType::Height)
            .unwrap()
            .get_range(),
        [20.0_f32 * 0.01, 40.0_f32 * 0.01]
    );
    assert_eq!(
        viewer.get_color_range(ViewType::Speed).unwrap().get_range(),
        [25.0, 60.0]
    );
    assert_eq!(
        viewer
            .get_color_range(ViewType::LayerTimeLinear)
            .unwrap()
            .get_range(),
        [2.0, 5.0]
    );
    assert_eq!(viewer.get_vertex_color(&v0), DEFAULT_RANGES_COLORS[0]);
    assert_eq!(
        viewer.get_vertex_color(&v1),
        *DEFAULT_RANGES_COLORS.last().unwrap()
    );

    // ViewerImpl.cpp:974-1010: reset() clears ranges, tool_colors, and color_print_colors.
    viewer.reset();
    assert_eq!(
        viewer
            .get_color_range(ViewType::Height)
            .unwrap()
            .get_range(),
        [f32::MAX, -f32::MAX]
    );
    assert_eq!(
        viewer.get_color_range(ViewType::Speed).unwrap().get_range(),
        [f32::MAX, -f32::MAX]
    );
    assert_eq!(
        viewer
            .get_color_range(ViewType::LayerTimeLinear)
            .unwrap()
            .get_range(),
        [f32::MAX, -f32::MAX]
    );
    viewer.set_view_type(ViewType::Tool);
    assert_eq!(viewer.get_vertex_color(&v0), DUMMY_COLOR);
    assert_eq!(viewer.get_vertex_alpha(&v0), 255);
    viewer.set_view_type(ViewType::ColorPrint);
    assert_eq!(viewer.get_vertex_color(&v0), DUMMY_COLOR);
    assert_eq!(viewer.get_vertex_alpha(&v0), 255);
}

#[test]
fn apply_pending_updates_flushes_dirty_ranges_and_enabled_entities() {
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices: vec![
            PathVertex {
                move_type: MoveType::Travel,
                position: [0.0, 0.0, 0.2],
                feedrate: 200.0,
                layer_id: 0,
                ..Default::default()
            },
            PathVertex {
                move_type: MoveType::Travel,
                position: [5.0, 0.0, 0.2],
                feedrate: 200.0,
                layer_id: 0,
                ..Default::default()
            },
            PathVertex {
                move_type: MoveType::Extrude,
                role: GCodeExtrusionRole::Perimeter,
                position: [5.0, 0.0, 0.2],
                height: 0.2,
                width: 0.4,
                feedrate: 40.0,
                layer_id: 0,
                extruder_id: 0,
                ..Default::default()
            },
            PathVertex {
                move_type: MoveType::Extrude,
                role: GCodeExtrusionRole::Perimeter,
                position: [15.0, 0.0, 0.2],
                height: 0.2,
                width: 0.4,
                feedrate: 60.0,
                layer_id: 0,
                extruder_id: 0,
                ..Default::default()
            },
        ],
        tools_colors: vec![[10, 20, 30, 128]],
        color_print_colors: vec![[10, 20, 30, 128]],
        spiral_vase_mode: false,
    });

    // Initially travels are hidden, so speed range covers extrusion speeds only.
    assert_eq!(
        viewer.get_color_range(ViewType::Speed).unwrap().get_range(),
        [40.0, 60.0]
    );

    // Enabling travels marks colors and enabled entities dirty; apply_pending_updates flushes both.
    viewer.toggle_option_visibility(OptionType::Travels);
    viewer.set_view_type(ViewType::Tool);
    viewer.set_translucent_filaments(true);
    viewer.apply_pending_updates();

    assert_eq!(
        viewer.get_color_range(ViewType::Speed).unwrap().get_range(),
        [40.0, 200.0]
    );
    assert_eq!(viewer.enabled_segments(), &[0, 2]);
    assert_eq!(viewer.enabled_translucent_segments_count(), 1);
}
