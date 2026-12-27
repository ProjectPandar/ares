use ares_vgcode::{
    ColorRange, ColorRangeType, DUMMY_COLOR, GCodeExtrusionRole, GCodeInputData,
    MAX_TRAVELS_RADIUS_MM, MAX_WIPES_RADIUS_MM, MIN_TRAVELS_RADIUS_MM, MIN_WIPES_RADIUS_MM,
    MoveType, OptionType, PathVertex, ViewType, ViewerImpl,
};

fn extrude(x: f32, z: f32, layer_id: u32) -> PathVertex {
    PathVertex {
        position: [x, 0.0, z],
        height: 0.2,
        width: 0.4,
        move_type: MoveType::Extrude,
        role: GCodeExtrusionRole::ExternalPerimeter,
        layer_id,
        extruder_id: 0,
        color_id: 0,
        times: [1.0, 0.0],
        ..Default::default()
    }
}

#[test]
fn collapsed_single_vertex_layer_keeps_enabled_range_empty_under_top_layer_only() {
    // Layer 0 has a valid extrusion segment; layer 1 has only a single PausePrint option
    // so `first == last` resets `full` to `[0, 0]`. `enabled` must stay `[0, 0]` instead of
    // swapping `(top_first, 0)` into `[0, top_first]`.
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices: vec![
            extrude(0.0, 0.2, 0),
            extrude(10.0, 0.2, 0),
            PathVertex {
                position: [10.0, 0.0, 0.4],
                move_type: MoveType::PausePrint,
                layer_id: 1,
                ..Default::default()
            },
        ],
        tools_colors: vec![[200, 100, 50, 255]],
        color_print_colors: vec![[200, 100, 50, 255]],
        spiral_vase_mode: false,
    });
    viewer.toggle_option_visibility(OptionType::PausePrints);
    viewer.toggle_top_layer_only_view_range();
    viewer.set_layers_view_range(1, 1);

    assert_eq!(viewer.get_view_full_range(), [0, 0]);
    assert_eq!(viewer.get_view_enabled_range(), [0, 0]);
    assert_eq!(viewer.get_view_visible_range(), [0, 0]);
    assert!(viewer.enabled_segments().is_empty());
}

#[test]
fn spiral_vase_single_layer_with_all_roles_hidden_does_not_underflow() {
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices: vec![
            extrude(0.0, 0.2, 0),
            extrude(5.0, 0.2, 0),
            extrude(10.0, 0.4, 1),
            extrude(15.0, 0.4, 1),
        ],
        tools_colors: vec![[200, 100, 50, 255]],
        color_print_colors: vec![[200, 100, 50, 255]],
        spiral_vase_mode: true,
    });
    viewer.toggle_top_layer_only_view_range();
    viewer.toggle_extrusion_role_visibility(GCodeExtrusionRole::ExternalPerimeter);
    viewer.set_layers_view_range(1, 1);

    assert_eq!(viewer.get_view_full_range(), [0, 0]);
    assert_eq!(viewer.get_view_enabled_range(), [0, 0]);
    assert!(viewer.enabled_segments().is_empty());
}

#[test]
fn spiral_vase_single_layer_starting_at_vertex_zero_saturates_without_underflow() {
    // Layer 0 has a single vertex (index 0); layer 1 starts at index 1.
    // `full_range_start(1)` steps back to index 0, so `full[0] == 0`; neither
    // `top_layer_start` nor `update_enabled_entities` may underflow `0usize - 1`.
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices: vec![
            extrude(0.0, 0.2, 0),
            extrude(5.0, 0.4, 1),
            extrude(10.0, 0.4, 1),
        ],
        tools_colors: vec![[200, 100, 50, 255]],
        color_print_colors: vec![[200, 100, 50, 255]],
        spiral_vase_mode: true,
    });
    viewer.toggle_top_layer_only_view_range();
    viewer.set_layers_view_range(1, 1);

    assert_eq!(viewer.get_view_full_range(), [0, 2]);
    assert_eq!(viewer.get_view_enabled_range(), [0, 2]);
    assert_eq!(viewer.enabled_segments(), &[0, 1]);
}

#[test]
fn texture_colors_rgba_applies_dim_previous_layers_lit_layers_and_kept_vertex() {
    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices: vec![
            extrude(0.0, 0.2, 0),
            extrude(5.0, 0.2, 0),
            extrude(10.0, 0.4, 1),
            extrude(15.0, 0.4, 1),
            extrude(20.0, 0.6, 2),
            extrude(25.0, 0.6, 2),
        ],
        tools_colors: vec![[201, 101, 51, 128]],
        color_print_colors: vec![[201, 101, 51, 128]],
        spiral_vase_mode: true,
    });
    viewer.set_view_type(ViewType::Tool);
    viewer.set_translucent_filaments(true);
    viewer.toggle_top_layer_only_view_range();
    viewer.set_dim_previous_layers(true);
    viewer.set_dim_previous_layers_brightness(0.5);

    // Layer range [0, 1] with moves slider at end: lit_layers = [-1, 1], kept_vertex = 1.
    // Vertex 0 (layer 0, not kept_vertex) dims via floor(rgb * 0.5) = [100, 50, 25], alpha 128.
    // Vertex 1 (kept_vertex) and vertices 2..4 (layer 1) stay full brightness.
    viewer.set_layers_view_range(0, 1);
    let dimmed = viewer.texture_colors_rgba();
    assert_eq!(dimmed[0], [100, 50, 25, 128]);
    assert_eq!(dimmed[1], [201, 101, 51, 128]);
    assert_eq!(dimmed[2], [201, 101, 51, 128]);
    assert_eq!(dimmed[3], [201, 101, 51, 128]);
    assert_eq!(dimmed[4], [100, 50, 25, 128]);

    // Moves slider short of end on [1, 2]: dim_brightness takes precedence over grey_below_layer
    // (Shaders.hpp:73-75); layer 0 dims rather than turning DUMMY_COLOR, while lit_layers [1, 2]
    // remain at full brightness.
    viewer.set_layers_view_range(1, 2);
    let enabled = viewer.get_view_enabled_range();
    viewer.set_view_visible_range(enabled[0], enabled[1] - 1);
    let dimmed_scrub = viewer.texture_colors_rgba();
    assert_eq!(dimmed_scrub[0], [100, 50, 25, 128]);
    assert_eq!(dimmed_scrub[2], [201, 101, 51, 128]);
    assert_eq!(dimmed_scrub[4], [201, 101, 51, 128]);

    // Turning dim_previous_layers off restores grey_below_layer (DUMMY_COLOR) while keeping alpha
    // and kept_vertex intact.
    viewer.set_dim_previous_layers(false);
    let greyed = viewer.texture_colors_rgba();
    assert_eq!(
        greyed[0],
        [DUMMY_COLOR[0], DUMMY_COLOR[1], DUMMY_COLOR[2], 128]
    );
    assert_eq!(
        greyed[2],
        [DUMMY_COLOR[0], DUMMY_COLOR[1], DUMMY_COLOR[2], 128]
    );
    assert_eq!(greyed[3], [201, 101, 51, 128]); // kept_vertex == enabled[0] == 3
    assert_eq!(greyed[4], [201, 101, 51, 128]);
}

#[cfg(feature = "ares-core-convert")]
#[test]
fn legend_palette_lookups_fall_back_to_dummy_color_on_out_of_range_extruders() {
    use ares_core::gcode_processor::{
        CustomGCodeItem, CustomGCodeTime, CustomGCodeType, GCodeProcessorResult,
        PrintEstimatedStatistics,
    };
    use ares_vgcode::{color_print_legend, filament_legend};

    let mut viewer = ViewerImpl::default();
    viewer.load(GCodeInputData {
        vertices: vec![extrude(0.0, 0.2, 0), extrude(10.0, 0.2, 0)],
        tools_colors: vec![[200, 100, 50, 255]],
        color_print_colors: vec![[200, 100, 50, 255]],
        spiral_vase_mode: false,
    });

    // Color change targeting extruder 0 (invalid 1-based) and extruder 5 (beyond tool_colors).
    let result = GCodeProcessorResult {
        custom_gcode_per_print_z: vec![
            CustomGCodeItem {
                print_z: 0.2,
                kind: CustomGCodeType::ColorChange,
                raw_kind: CustomGCodeType::ColorChange.number(),
                extruder: 0,
                color: "#112233".into(),
                extra: String::new(),
            },
            CustomGCodeItem {
                print_z: 0.2,
                kind: CustomGCodeType::ColorChange,
                raw_kind: CustomGCodeType::ColorChange.number(),
                extruder: 5,
                color: "#445566".into(),
                extra: String::new(),
            },
        ],
        custom_gcode_times: vec![
            CustomGCodeTime {
                kind: CustomGCodeType::ColorChange,
                duration: 1.0,
                remaining: 5.0,
            },
            CustomGCodeTime {
                kind: CustomGCodeType::ColorChange,
                duration: 2.0,
                remaining: 3.0,
            },
        ],
        print_statistics: PrintEstimatedStatistics {
            volumes_per_color_change: vec![10.0, 20.0],
            model_volumes_per_extruder: vec![30.0],
            ..Default::default()
        },
        ..Default::default()
    };

    let cp = color_print_legend(&viewer, &result);
    let rows = cp.partial_usage.expect("partial_usage should succeed");
    assert_eq!(rows[0].color1, DUMMY_COLOR);
    assert_eq!(rows[2].color1, DUMMY_COLOR);

    // Shrinking tool_colors before colors() re-pads it must not panic in filament_legend.
    viewer.set_tool_colors(Vec::new());
    let legend = filament_legend(&viewer, &result);
    assert_eq!(legend.rows.len(), 1);
    assert_eq!(legend.rows[0].color, DUMMY_COLOR);
}

#[test]
fn nan_radii_and_dim_brightness_are_ignored_while_infinities_clamp() {
    let mut viewer = ViewerImpl::default();

    viewer.set_travels_radius(0.3);
    viewer.set_travels_radius(f32::NAN);
    assert_eq!(viewer.get_travels_radius(), 0.3);
    viewer.set_travels_radius(f32::INFINITY);
    assert_eq!(viewer.get_travels_radius(), MAX_TRAVELS_RADIUS_MM);
    viewer.set_travels_radius(f32::NEG_INFINITY);
    assert_eq!(viewer.get_travels_radius(), MIN_TRAVELS_RADIUS_MM);

    viewer.set_wipes_radius(0.25);
    viewer.set_wipes_radius(f32::NAN);
    assert_eq!(viewer.get_wipes_radius(), 0.25);
    viewer.set_wipes_radius(f32::INFINITY);
    assert_eq!(viewer.get_wipes_radius(), MAX_WIPES_RADIUS_MM);
    viewer.set_wipes_radius(f32::NEG_INFINITY);
    assert_eq!(viewer.get_wipes_radius(), MIN_WIPES_RADIUS_MM);

    viewer.set_dim_previous_layers_brightness(0.4);
    viewer.set_dim_previous_layers_brightness(f32::NAN);
    assert_eq!(viewer.get_dim_previous_layers_brightness(), 0.4);
    viewer.set_dim_previous_layers_brightness(f32::INFINITY);
    assert_eq!(viewer.get_dim_previous_layers_brightness(), 1.0);
    viewer.set_dim_previous_layers_brightness(f32::NEG_INFINITY);
    assert_eq!(viewer.get_dim_previous_layers_brightness(), 0.0);
}

#[test]
fn unset_color_range_returns_empty_values_and_nonfinite_or_huge_vertices_stay_clean() {
    assert!(
        ColorRange::new(ColorRangeType::Linear)
            .get_values()
            .is_empty()
    );
    assert!(
        ColorRange::new(ColorRangeType::Logarithmic)
            .get_values()
            .is_empty()
    );

    let mut viewer = ViewerImpl::default();
    assert!(
        viewer
            .get_color_range(ViewType::Height)
            .unwrap()
            .get_values()
            .is_empty()
    );

    let mut bad = extrude(0.0, 0.2, 0);
    bad.height = f32::NAN;
    bad.width = f32::NEG_INFINITY;
    bad.feedrate = f32::INFINITY;

    let mut good0 = extrude(5.0, 0.2, 0);
    good0.height = 0.2;
    good0.width = 0.4;
    good0.feedrate = 30.0;

    let mut good1 = extrude(10.0, 0.4, 1);
    good1.height = 0.4;
    good1.width = 0.4;
    good1.feedrate = 60.0;

    viewer.load(GCodeInputData {
        vertices: vec![bad, good0, good1],
        ..Default::default()
    });

    // Non-finite inputs must neither poison bounds nor bump the distinct-value count.
    let height = viewer.get_color_range(ViewType::Height).unwrap();
    assert_eq!(height.get_range(), [20.0_f32 * 0.01, 40.0_f32 * 0.01]);
    assert_eq!(height.get_values(), vec![20.0_f32 * 0.01, 40.0_f32 * 0.01]);

    let width = viewer.get_color_range(ViewType::Width).unwrap();
    assert_eq!(width.get_range(), [40.0_f32 * 0.01, 40.0_f32 * 0.01]);
    assert_eq!(width.get_values(), vec![40.0_f32 * 0.01]);

    let speed = viewer.get_color_range(ViewType::Speed).unwrap();
    assert_eq!(speed.get_range(), [30.0, 60.0]);
    assert_eq!(speed.get_values(), vec![30.0, 60.0]);

    // Huge finite heights beyond i64::MAX / SCALE must not saturate round_to_bin to 9.22e16.
    let mut huge = extrude(0.0, 0.2, 0);
    huge.height = 1.0e20;
    viewer.load(GCodeInputData {
        vertices: vec![huge],
        ..Default::default()
    });
    assert_eq!(
        viewer
            .get_color_range(ViewType::Height)
            .unwrap()
            .get_range(),
        [1.0e20, 1.0e20]
    );
}
