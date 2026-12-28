//! Upstream parity tests for per-vertex `is_joint`, `Vec4` positions, depth
//! bias, and mutable viewer palettes (`Types.hpp:42`,
//! `ViewerImpl.cpp:1032-1120,1462-1474,1844-1935`).

use ares_vgcode::{
    DEFAULT_EXTRUSION_ROLES_COLORS, DEFAULT_OPTIONS_COLORS, DUMMY_COLOR_WITH_ALPHA,
    GCodeExtrusionRole, GCodeInputData, MoveType, OptionType, PathVertex, ViewType, ViewerImpl,
};

#[test]
fn is_joint_and_vec4_buffers_match_extract_pos_and_or_hwa() {
    let extrude = |x, y, z, layer_id| PathVertex {
        move_type: MoveType::Extrude,
        role: GCodeExtrusionRole::Perimeter,
        position: [x, y, z],
        height: 0.2,
        width: 0.4,
        layer_id,
        ..Default::default()
    };
    let vertices = vec![
        // Continuous L-bend: 0 -> 1 -> 2 (vertex 1 is a direct joint).
        extrude(0.0, 0.0, 0.2, 0),
        extrude(1.0, 0.0, 0.2, 0),
        extrude(1.0, 1.0, 0.2, 0),
        // Split-path repeated vertex at [1, 1, 0.2]: both 2 and 3 are joints
        // across the repeated phantom vertex (`ViewerImpl.cpp:1039-1047`).
        extrude(1.0, 1.0, 0.2, 0),
        extrude(2.0, 1.0, 0.2, 0),
        // Wipe segment: bias 0.05 (`ViewerImpl.cpp:1109`).
        PathVertex {
            move_type: MoveType::Wipe,
            position: [2.0, 1.0, 0.2],
            layer_id: 1,
            ..Default::default()
        },
        PathVertex {
            move_type: MoveType::Wipe,
            position: [2.5, 1.0, 0.2],
            layer_id: 1,
            ..Default::default()
        },
        // Option marker: bias 0.1 (`ViewerImpl.cpp:1111`), never a joint.
        PathVertex {
            move_type: MoveType::Retract,
            position: [2.5, 1.0, 0.2],
            layer_id: 1,
            ..Default::default()
        },
        // Seam vertices: `is_line` is false for Seam, never a joint.
        PathVertex {
            move_type: MoveType::Seam,
            position: [2.5, 1.0, 0.2],
            layer_id: 1,
            ..Default::default()
        },
        PathVertex {
            move_type: MoveType::Seam,
            position: [3.0, 1.0, 0.2],
            layer_id: 1,
            ..Default::default()
        },
    ];
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices,
        ..Default::default()
    });

    let joints: Vec<bool> = (0..viewer.vertices().len())
        .map(|i| viewer.is_joint(i))
        .collect();
    assert_eq!(
        joints,
        vec![
            false, true, true, true, false, false, false, false, false, false
        ]
    );
    assert!(!viewer.is_joint(viewer.vertices().len()));

    let pos4 = viewer.positions_vec4();
    assert_eq!(pos4.len(), 10);
    // Extrusion Z shifted by -0.5 * height (= 0.1), w = layer_id + (is_joint ? 0.5 : 0.0).
    assert_eq!(pos4[0], [0.0, 0.0, 0.1, 0.0]);
    assert_eq!(pos4[1], [1.0, 0.0, 0.1, 0.5]);
    assert_eq!(pos4[2], [1.0, 1.0, 0.1, 0.5]);
    assert_eq!(pos4[3], [1.0, 1.0, 0.1, 0.5]);
    assert_eq!(pos4[4], [2.0, 1.0, 0.1, 0.0]);
    // Non-extrusions keep Z unchanged.
    assert_eq!(pos4[5], [2.0, 1.0, 0.2, 1.0]);
    assert_eq!(viewer.positions_vec4_range(1..4), pos4[1..4]);

    let hwa = viewer.heights_widths_angles();
    assert_eq!(hwa.len(), 10);
    assert_eq!(hwa[0][3], 0.0);
    assert_eq!(hwa[1][0], 0.2);
    assert_eq!(hwa[1][1], 0.4);
    assert!((hwa[1][2] - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    assert_eq!(hwa[1][3], 0.0);
    assert_eq!(hwa[5][0], viewer.get_wipes_radius());
    assert_eq!(hwa[5][1], viewer.get_wipes_radius());
    assert_eq!(hwa[5][3], 0.05);
    assert_eq!(hwa[7][3], 0.1);
    assert_eq!(hwa[8][3], 0.1);
    assert_eq!(viewer.heights_widths_angles_range(5..8), hwa[5..8]);
}

#[test]
fn mutable_role_option_tool_color_print_and_range_palettes_update_colors() {
    let vertices = vec![
        PathVertex {
            move_type: MoveType::Extrude,
            role: GCodeExtrusionRole::Perimeter,
            position: [0.0, 0.0, 0.2],
            feedrate: 10.0,
            extruder_id: 2,
            color_id: 0,
            layer_id: 0,
            ..Default::default()
        },
        PathVertex {
            move_type: MoveType::Travel,
            position: [1.0, 0.0, 0.2],
            feedrate: 50.0,
            layer_id: 0,
            ..Default::default()
        },
        PathVertex {
            move_type: MoveType::Extrude,
            role: GCodeExtrusionRole::Perimeter,
            position: [2.0, 0.0, 0.2],
            feedrate: 90.0,
            extruder_id: 0,
            color_id: 0,
            layer_id: 0,
            ..Default::default()
        },
    ];
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices,
        tools_colors: vec![[10, 20, 30, 255]],
        color_print_colors: vec![[40, 50, 60, 255]],
        ..Default::default()
    });

    // Mutable extrusion role color + reset (`ViewerImpl.cpp:1856-1870`).
    assert_eq!(
        viewer.get_extrusion_role_color(GCodeExtrusionRole::Perimeter),
        DEFAULT_EXTRUSION_ROLES_COLORS[GCodeExtrusionRole::Perimeter.index()]
    );
    viewer.set_extrusion_role_color(GCodeExtrusionRole::Perimeter, [1, 2, 3]);
    assert_eq!(
        viewer.get_extrusion_role_color(GCodeExtrusionRole::Perimeter),
        [1, 2, 3]
    );
    assert_eq!(viewer.colors()[0], [1, 2, 3, 255]);
    viewer.reset_default_extrusion_roles_colors();
    assert_eq!(
        viewer.get_extrusion_role_color(GCodeExtrusionRole::Perimeter),
        DEFAULT_EXTRUSION_ROLES_COLORS[GCodeExtrusionRole::Perimeter.index()]
    );
    assert_eq!(
        viewer.colors()[0],
        [
            DEFAULT_EXTRUSION_ROLES_COLORS[GCodeExtrusionRole::Perimeter.index()][0],
            DEFAULT_EXTRUSION_ROLES_COLORS[GCodeExtrusionRole::Perimeter.index()][1],
            DEFAULT_EXTRUSION_ROLES_COLORS[GCodeExtrusionRole::Perimeter.index()][2],
            255
        ]
    );

    // Mutable option color + reset (`ViewerImpl.cpp:1872-1886`).
    assert_eq!(
        viewer.get_option_color(OptionType::Travels),
        DEFAULT_OPTIONS_COLORS[OptionType::Travels.index()]
    );
    viewer.set_option_color(OptionType::Travels, [9, 8, 7]);
    assert_eq!(viewer.get_option_color(OptionType::Travels), [9, 8, 7]);
    assert_eq!(viewer.colors()[1], [9, 8, 7, 255]);
    viewer.reset_default_options_colors();
    assert_eq!(
        viewer.get_option_color(OptionType::Travels),
        DEFAULT_OPTIONS_COLORS[OptionType::Travels.index()]
    );
    assert_eq!(
        viewer.colors()[1],
        [
            DEFAULT_OPTIONS_COLORS[OptionType::Travels.index()][0],
            DEFAULT_OPTIONS_COLORS[OptionType::Travels.index()][1],
            DEFAULT_OPTIONS_COLORS[OptionType::Travels.index()][2],
            255
        ]
    );

    // Tool palette setter + update_colors padding up to max_used_extruder_id + 1 (`ViewerImpl.cpp:1465-1474`).
    viewer.set_view_type(ViewType::Tool);
    viewer.set_tool_colors(vec![[100, 110, 120, 200]]);
    assert_eq!(viewer.get_tool_colors_count(), 1);
    assert_eq!(viewer.colors()[2], [100, 110, 120, 200]);
    // Extruder 2 is used, so update_colors padded tool_colors to length 3 with DUMMY_COLOR_WITH_ALPHA.
    assert_eq!(viewer.get_tool_colors_count(), 3);
    assert_eq!(viewer.get_tool_colors()[2], DUMMY_COLOR_WITH_ALPHA);
    assert_eq!(viewer.colors()[0], DUMMY_COLOR_WITH_ALPHA);

    // ColorPrint palette getter/setter (`ViewerImpl.cpp:1850-1854`).
    viewer.set_view_type(ViewType::ColorPrint);
    viewer.set_color_print_colors(vec![[200, 150, 100, 180]]);
    assert_eq!(viewer.get_color_print_colors_count(), 1);
    assert_eq!(viewer.get_color_print_colors(), &[[200, 150, 100, 180]]);
    assert_eq!(viewer.colors()[0], [200, 150, 100, 180]);

    // ColorRange palette setter (`ViewerImpl.cpp:1911-1931`).
    viewer.set_view_type(ViewType::Speed);
    viewer.set_color_range_palette(ViewType::Speed, vec![[10, 0, 0], [0, 0, 250]]);
    assert_eq!(viewer.colors()[0], [10, 0, 0, 255]);
    assert_eq!(viewer.colors()[2], [0, 0, 250, 255]);
    assert_eq!(
        viewer
            .get_color_range(ViewType::Speed)
            .unwrap()
            .get_palette(),
        &[[10, 0, 0], [0, 0, 250]]
    );
}
