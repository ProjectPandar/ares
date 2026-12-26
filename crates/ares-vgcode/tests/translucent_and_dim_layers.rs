//! Upstream parity tests for OrcaSlicer 2.5.0 translucent filaments, opacity
//! segment partitioning, and dim-previous-layers state (`Types.hpp:61-63`,
//! `Settings.hpp:23-30`, `ViewerImpl.cpp:1357-1371,1405-1440,1462-1514,1586-1607,1826-1843`,
//! `LibVGCodeWrapper.cpp:69-98`, `3DScene.cpp:103,110,114-124`).

#[cfg(feature = "ares-core-convert")]
use ares_core::gcode_processor::GCodeProcessorResult;
#[cfg(feature = "ares-core-convert")]
use ares_vgcode::{DUMMY_COLOR_WITH_ALPHA, convert::from_processor_result};
use ares_vgcode::{
    GCodeExtrusionRole, GCodeInputData, LayerColorsState, MoveType, OptionType, PathVertex,
    ViewType, ViewerImpl,
};

#[cfg(feature = "ares-core-convert")]
#[test]
fn convert_filament_colors_applies_alpha_and_adjust_color_for_rendering() {
    let result = GCodeProcessorResult {
        extruder_colors: vec![
            "#000000".into(),
            "#00000000".into(),
            "#11223380".into(),
            "#FF804080".into(),
            "#FF804000".into(),
            "#FF8040ZZ".into(),
            "not-a-color".into(),
        ],
        ..Default::default()
    };
    let data = from_processor_result(&result);
    assert_eq!(
        data.tools_colors,
        vec![
            // Opaque black lifted to FULL_BLACK_THRESHOLD (0.2 -> 51).
            [51, 51, 51, 255],
            // Fully transparent black: alpha clamped to 0.1 (26), grey = 0.2 + 0.3 * 0.9 = 0.47 (119).
            [119, 119, 119, 26],
            // b = 51 * INV_255 > 0.2 so not black-lifted; r/g clamped to 48, alpha 128 kept.
            [48, 48, 51, 128],
            // Bright translucent color keeps hue and alpha.
            [255, 128, 64, 128],
            // Bright clear color keeps hue with alpha clamped to 0.1 (round(25.5) = 26).
            [255, 128, 64, 26],
            // Invalid alpha hex leaves ColorRGBA::BLACK()'s default alpha 1.0 (255).
            [255, 128, 64, 255],
            // Unparseable string falls back to opaque DUMMY_COLOR.
            DUMMY_COLOR_WITH_ALPHA,
        ]
    );
    assert_eq!(data.color_print_colors, data.tools_colors);
}

#[test]
fn translucent_filaments_partition_enabled_segments_and_respect_view_and_toggle() {
    let extrude = |x, extruder_id, color_id, layer_id| PathVertex {
        move_type: MoveType::Extrude,
        role: GCodeExtrusionRole::Perimeter,
        position: [x, 0.0, 0.2 * (layer_id as f32 + 1.0)],
        extruder_id,
        color_id,
        layer_id,
        ..Default::default()
    };
    let travel = |x, layer_id| PathVertex {
        move_type: MoveType::Travel,
        position: [x, 0.0, 0.2 * (layer_id as f32 + 1.0)],
        layer_id,
        ..Default::default()
    };
    // Build 5 valid segments (indices 0, 2, 4, 6, 8) in mixed opacity order:
    // 0: translucent (tool 0), 2: opaque (tool 1), 4: translucent (tool 0),
    // 6: opaque (tool 1), 8: travel (always opaque).
    let vertices = vec![
        extrude(0.0, 0, 0, 0),
        extrude(1.0, 0, 0, 0),
        extrude(1.0, 1, 1, 0),
        extrude(2.0, 1, 1, 0),
        extrude(2.0, 0, 0, 0),
        extrude(3.0, 0, 0, 0),
        extrude(3.0, 1, 1, 0),
        extrude(4.0, 1, 1, 0),
        travel(4.0, 0),
        travel(5.0, 0),
        // Layer 1 has a PausePrint option so ColorPrint/Summary force alpha = 255 there.
        PathVertex {
            move_type: MoveType::PausePrint,
            position: [5.0, 0.0, 0.4],
            layer_id: 1,
            ..Default::default()
        },
        extrude(5.0, 0, 0, 1),
        extrude(6.0, 0, 0, 1),
    ];

    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices,
        tools_colors: vec![[255, 80, 80, 120], [80, 255, 80, 255]],
        color_print_colors: vec![[255, 80, 80, 120], [80, 255, 80, 255]],
        ..Default::default()
    });
    assert!(viewer.is_translucent_filaments());
    viewer.toggle_option_visibility(OptionType::Travels);

    // FeatureType never uses filament alpha -> original print order, 0 translucent.
    assert_eq!(viewer.get_view_type(), ViewType::FeatureType);
    assert_eq!(viewer.get_vertex_alpha(&viewer.vertices()[0]), 255);
    assert_eq!(viewer.enabled_segments(), &[0, 2, 4, 6, 8, 11]);
    assert_eq!(viewer.enabled_translucent_segments_count(), 0);
    assert!(!viewer.has_translucent_toolpaths());

    // ViewType::Tool uses tool_colors alpha for ALL extrusions (including layer 1 with PausePrint).
    viewer.set_view_type(ViewType::Tool);
    assert_eq!(viewer.get_vertex_alpha(&viewer.vertices()[0]), 120);
    assert_eq!(viewer.get_vertex_alpha(&viewer.vertices()[2]), 255);
    assert_eq!(viewer.get_vertex_alpha(&viewer.vertices()[8]), 255);
    assert_eq!(viewer.get_vertex_alpha(&viewer.vertices()[11]), 120);
    // Opaque first in print order [2, 6, 8], then translucent in print order [0, 4, 11].
    assert_eq!(viewer.enabled_segments(), &[2, 6, 8, 0, 4, 11]);
    assert_eq!(viewer.enabled_translucent_segments_count(), 3);
    assert!(viewer.has_translucent_toolpaths());
    assert_eq!(viewer.colors()[0], [255, 80, 80, 120]);
    assert_eq!(viewer.colors()[2], [80, 255, 80, 255]);

    // ViewType::ColorPrint forces alpha = 255 on layer 1 (PausePrint present).
    viewer.set_view_type(ViewType::ColorPrint);
    assert_eq!(viewer.get_vertex_alpha(&viewer.vertices()[0]), 120);
    assert_eq!(viewer.get_vertex_alpha(&viewer.vertices()[11]), 255);
    assert_eq!(viewer.enabled_segments(), &[2, 6, 8, 11, 0, 4]);
    assert_eq!(viewer.enabled_translucent_segments_count(), 2);
    assert!(viewer.has_translucent_toolpaths());

    // ViewType::Summary matches ColorPrint translucency rules.
    viewer.set_view_type(ViewType::Summary);
    assert_eq!(viewer.enabled_segments(), &[2, 6, 8, 11, 0, 4]);
    assert_eq!(viewer.enabled_translucent_segments_count(), 2);

    // Disabling translucent_filaments restores opaque order and alpha = 255.
    viewer.set_translucent_filaments(false);
    assert!(!viewer.is_translucent_filaments());
    assert_eq!(viewer.get_vertex_alpha(&viewer.vertices()[0]), 255);
    assert_eq!(viewer.enabled_segments(), &[0, 2, 4, 6, 8, 11]);
    assert_eq!(viewer.enabled_translucent_segments_count(), 0);
    assert!(!viewer.has_translucent_toolpaths());
    assert_eq!(viewer.colors()[0][3], 255);
}

#[test]
fn dim_previous_layers_settings_and_layer_colors_state_match_upstream() {
    let extrude = |x, layer_id| PathVertex {
        move_type: MoveType::Extrude,
        role: GCodeExtrusionRole::Perimeter,
        position: [x, 0.0, 0.2 * (layer_id as f32 + 1.0)],
        layer_id,
        ..Default::default()
    };
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        spiral_vase_mode: true,
        vertices: vec![
            extrude(0.0, 0),
            extrude(1.0, 0),
            extrude(1.0, 1),
            extrude(2.0, 1),
            extrude(2.0, 2),
            extrude(3.0, 2),
        ],
        ..Default::default()
    });

    // Upstream defaults (`Settings.hpp:23-30`).
    assert!(!viewer.is_dim_previous_layers());
    assert_eq!(viewer.get_dim_previous_layers_brightness(), 0.4);
    assert!(viewer.is_translucent_filaments());

    // Brightness clamping (`ViewerImpl.cpp:1602-1607`).
    viewer.set_dim_previous_layers_brightness(-0.5);
    assert_eq!(viewer.get_dim_previous_layers_brightness(), 0.0);
    viewer.set_dim_previous_layers_brightness(2.5);
    assert_eq!(viewer.get_dim_previous_layers_brightness(), 1.0);
    viewer.set_dim_previous_layers_brightness(0.4);

    // Gated on top_layer_only_view_range (`ViewerImpl.cpp:1426-1439`).
    viewer.set_dim_previous_layers(true);
    assert!(viewer.is_dim_previous_layers());
    viewer.set_layers_view_range(0, 1);
    assert_eq!(
        viewer.layer_colors_state(),
        LayerColorsState {
            lit_layers: [-1, -1],
            grey_below_layer: 0,
            dim_brightness: -1.0,
            kept_vertex: 0,
        }
    );

    // Enable top_layer_only_view_range: full range [0, 2] still does not dim.
    // With spiral_vase_mode + top_layer_only, enabled[0] starts one vertex before top layer 2 (= 3).
    viewer.toggle_top_layer_only_view_range();
    viewer.set_layers_view_range(0, 2);
    assert_eq!(
        viewer.layer_colors_state(),
        LayerColorsState {
            lit_layers: [-1, -1],
            grey_below_layer: 0,
            dim_brightness: -1.0,
            kept_vertex: 3,
        }
    );

    // Top thumb below last layer ([0, 1]): lights up top thumb only (enabled[0] = 1).
    viewer.set_layers_view_range(0, 1);
    assert_eq!(
        viewer.layer_colors_state(),
        LayerColorsState {
            lit_layers: [-1, 1],
            grey_below_layer: 0,
            dim_brightness: 0.4,
            kept_vertex: 1,
        }
    );

    // Bottom thumb above first layer ([1, 2]): lights up bottom thumb only (enabled[0] = 3).
    viewer.set_layers_view_range(1, 2);
    assert_eq!(
        viewer.layer_colors_state(),
        LayerColorsState {
            lit_layers: [1, -1],
            grey_below_layer: 0,
            dim_brightness: 0.4,
            kept_vertex: 3,
        }
    );

    // Both thumbs moved ([1, 1]): lights up both ends (single-layer spiral vase steps back to 0).
    viewer.set_layers_view_range(1, 1);
    assert_eq!(
        viewer.layer_colors_state(),
        LayerColorsState {
            lit_layers: [1, 1],
            grey_below_layer: 0,
            dim_brightness: 0.4,
            kept_vertex: 0,
        }
    );

    // Moves slider short of end on full layer range [0, 2]: inspects top layer + greys below it.
    viewer.set_layers_view_range(0, 2);
    let enabled = viewer.get_view_enabled_range();
    viewer.set_view_visible_range(enabled[0], enabled[1] - 1);
    assert_eq!(
        viewer.layer_colors_state(),
        LayerColorsState {
            lit_layers: [-1, 2],
            grey_below_layer: 2,
            dim_brightness: 0.4,
            kept_vertex: 3,
        }
    );
}
