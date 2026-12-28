use ares_core::{
    ExtrusionRole,
    gcode_processor::{
        CustomGCodeItem, CustomGCodeType, EMoveType, GCodeProcessorResult, MoveVertex,
    },
};
use ares_vgcode::{
    DUMMY_COLOR_WITH_ALPHA, GCodeExtrusionRole, GCodeInputData, MoveType, OptionType, PathVertex,
    ViewerImpl,
    convert::{ProcessorConversion, from_processor_result, move_type_counts},
};

#[test]
fn empty_and_dummy_results_have_no_vertices() {
    for moves in [vec![], vec![MoveVertex::default()]] {
        let input = from_processor_result(&GCodeProcessorResult {
            moves: moves.into(),
            spiral_vase_mode: true,
            ..Default::default()
        });
        assert!(input.vertices.is_empty());
        assert!(input.spiral_vase_mode);
    }
}

#[test]
fn path_starts_use_previous_position_and_zero_time() {
    let a = MoveVertex {
        move_type: EMoveType::Extrude,
        extrusion_role: ExtrusionRole::Perimeter,
        position: [1.0, 2.0, 0.2],
        time: 3.0,
        mm3_per_mm: 0.04,
        gcode_id: 16777217,
        layer_id: 2,
        width: 0.4,
        height: 0.2,
        feedrate: 40.0,
        fan_speed: 50.0,
        temperature: 210.0,
        extruder_id: 1,
        cp_color_id: 3,
        pressure_advance: 0.04,
        acceleration: 1500.0,
        jerk: 8.5,
        ..MoveVertex::default()
    };
    let b = MoveVertex {
        position: [2.0, 2.0, 0.2],
        ..a
    };
    let c = MoveVertex {
        position: [3.0, 2.0, 0.2],
        mm3_per_mm: 0.06,
        ..b
    };
    let d = MoveVertex {
        position: [4.0, 2.0, 0.2],
        extrusion_role: ExtrusionRole::ExternalPerimeter,
        ..c
    };
    let e = MoveVertex {
        position: [5.0, 2.0, 0.2],
        move_type: EMoveType::Travel,
        ..d
    };
    let f = MoveVertex {
        move_type: EMoveType::Retract,
        ..e
    };
    let data = from_processor_result(&GCodeProcessorResult {
        moves: vec![MoveVertex::default(), a, b, c, d, e, f].into(),
        spiral_vase_mode: false,
        ..Default::default()
    });
    assert_eq!(data.vertices.len(), 10);
    for (index, position) in [
        (0, [0.0; 3]),
        (3, b.position),
        (5, c.position),
        (7, d.position),
    ] {
        assert_eq!(data.vertices[index].position, position);
        assert_eq!(data.vertices[index].times, [0.0; 2]);
    }
    assert_eq!(data.vertices[9].move_type, MoveType::Retract);
    // LibVGCodeWrapper.cpp:259-277 renumbers distinct layer_ids consecutively from 0.
    let v = &data.vertices[1];
    assert_eq!(
        (v.gcode_id, v.layer_id, v.extruder_id, v.color_id),
        (16777217, 0, 1, 3)
    );
    assert_eq!(
        (v.width, v.height, v.feedrate, v.fan_speed, v.temperature),
        (0.4, 0.2, 40.0, 50.0, 210.0)
    );
    assert_eq!(v.times, [3.0, 0.0]);
    // ORCA PA/acceleration/jerk visualization (`LibVGCodeWrapper.cpp:215-260`):
    // phantom and regular vertices both carry the current move's values.
    for v in &data.vertices[..2] {
        assert_eq!(
            (v.pressure_advance, v.acceleration, v.jerk),
            (0.04, 1500.0, 8.5)
        );
    }
}

#[test]
fn palettes_follow_color_decode_and_minimum_brightness() {
    let tools = ["#000000", "#FF8040", "not-a-color"].map(str::to_owned);
    let mut result = GCodeProcessorResult {
        extruder_colors: tools.into(),
        ..Default::default()
    };
    let data = from_processor_result(&result);
    assert_eq!(
        data.tools_colors,
        vec![
            [51, 51, 51, 255],
            [255, 128, 64, 255],
            DUMMY_COLOR_WITH_ALPHA
        ]
    );
    assert_eq!(data.color_print_colors, data.tools_colors);
    // Plater.cpp:16927-16946 + GUI_Preview.cpp:680-688: append event colors
    // to base tools and add gray for any custom item. Keep the wrapper's
    // RGBA decoder coverage using a synthetic result (processor tags use RGB).
    result.custom_gcode_per_print_z.push(CustomGCodeItem {
        print_z: 0.2,
        kind: CustomGCodeType::ColorChange,
        raw_kind: CustomGCodeType::ColorChange.number(),
        extruder: 1,
        color: "#112233FF".into(),
        extra: String::new(),
    });
    let data = from_processor_result(&result);
    assert_eq!(
        data.color_print_colors,
        vec![
            [51, 51, 51, 255],
            [255, 128, 64, 255],
            DUMMY_COLOR_WITH_ALPHA,
            [48, 48, 51, 255],
            [128, 128, 128, 255],
        ]
    );
    result.custom_gcode_per_print_z[0].kind = CustomGCodeType::PausePrint;
    let data = from_processor_result(&result);
    assert_eq!(
        data.color_print_colors,
        vec![
            [51, 51, 51, 255],
            [255, 128, 64, 255],
            DUMMY_COLOR_WITH_ALPHA,
            [128, 128, 128, 255],
        ]
    );
    result.custom_gcode_per_print_z.clear();
    let data = from_processor_result(&result);
    assert_eq!(data.color_print_colors, data.tools_colors);
}

/// Failure inventory for O(1) layer jumps, batched `set_visibility`, and fused passes:
/// 1. `ProcessorConversion::finish_with_counts` diverges from `move_type_counts` on `internal_only` or move 0.
/// 2. Hidden/travel-only intermediate layers or out-of-bounds top layers misplace `full` or `enabled` ranges.
/// 3. `spiral_vase_mode` single-layer `top_layer_start` misses the extra step back.
/// 4. Non-monotonic synthetic `layer_id` sequences truncate trailing vertices of earlier layers.
/// 5. Batched `ViewerImpl::set_visibility` clobbers `visible` range or diverges from option-toggle rules.
#[test]
fn fused_conversion_layer_jumps_and_batched_visibility_preserve_ranges_and_times() {
    let moves = vec![
        MoveVertex::default(),
        MoveVertex {
            move_type: EMoveType::Travel,
            layer_id: 0,
            position: [1.0, 0.0, 0.2],
            time: 1.25,
            ..MoveVertex::default()
        },
        MoveVertex {
            move_type: EMoveType::Extrude,
            extrusion_role: ExtrusionRole::Perimeter,
            layer_id: 0,
            position: [2.0, 0.0, 0.2],
            time: 2.5,
            ..MoveVertex::default()
        },
        MoveVertex {
            move_type: EMoveType::Travel,
            layer_id: 1,
            position: [3.0, 0.0, 0.4],
            time: 0.75,
            internal_only: true,
            ..MoveVertex::default()
        },
        MoveVertex {
            move_type: EMoveType::Extrude,
            extrusion_role: ExtrusionRole::ExternalPerimeter,
            layer_id: 2,
            position: [4.0, 0.0, 0.6],
            time: 3.5,
            ..MoveVertex::default()
        },
        MoveVertex {
            move_type: EMoveType::Travel,
            layer_id: 2,
            position: [5.0, 0.0, 0.6],
            time: 0.5,
            ..MoveVertex::default()
        },
    ];
    let result = GCodeProcessorResult {
        moves: moves.into(),
        spiral_vase_mode: true,
        ..Default::default()
    };
    let expected_counts = move_type_counts(&result.moves);
    let mut conversion = ProcessorConversion::new(&result);
    for chunk in result.moves.chunks() {
        conversion.extend(chunk);
    }
    let (data, counts) = conversion.finish_with_counts();
    assert_eq!(counts, expected_counts);
    let mut viewer = ViewerImpl::default();
    viewer.load(data);
    viewer.toggle_top_layer_only_view_range();

    // Layer 1 has only a hidden travel; single-layer [1, 1] jumps into layer 2's extrusion predecessor,
    // clamps full_range_end to `first`, and yields an empty full range `[0, 0]`.
    viewer.set_layers_view_range(1, 1);
    assert_eq!(viewer.get_view_full_range(), [0, 0]);

    // Spiral vase single-layer [2, 2] steps back one extra vertex before layer 2's first visible vertex.
    viewer.set_layers_view_range(2, 2);
    let full_2 = viewer.get_view_full_range();
    let enabled_2 = viewer.get_view_enabled_range();
    assert!(enabled_2[0] < full_2[0]);
    assert_eq!(enabled_2[1], full_2[1]);

    // Batched visibility: swap visible role from Perimeter+ExternalPerimeter to ExternalPerimeter only
    // and enable Travels simultaneously; visible range tracks enabled range when they matched.
    viewer.set_layers_view_range(0, 2);
    let mut roles = [false; GCodeExtrusionRole::COUNT];
    roles[GCodeExtrusionRole::ExternalPerimeter.index()] = true;
    let mut options = [false; OptionType::COUNT];
    options[OptionType::Travels.index()] = true;
    options[OptionType::Seams.index()] = true;
    viewer.set_visibility(roles, options);
    assert!(!viewer.is_extrusion_role_visible(GCodeExtrusionRole::Perimeter));
    assert!(viewer.is_extrusion_role_visible(GCodeExtrusionRole::ExternalPerimeter));
    assert!(viewer.is_option_visible(OptionType::Travels));
    assert_eq!(
        viewer.get_view_visible_range(),
        viewer.get_view_enabled_range()
    );
    assert_eq!(viewer.get_view_full_range()[1], viewer.vertices().len() - 1);
    assert!(!viewer.colors_top_layer_only());

    // Prefix times match exact sequential f32 accumulation across all vertices.
    let mut running = 0.0_f32;
    for (idx, v) in viewer.vertices().iter().enumerate() {
        running += v.times[0];
        assert_eq!(
            viewer.get_estimated_time_at(idx).to_bits(),
            running.to_bits()
        );
    }

    // Non-monotonic synthetic layer_ids (0, 1, 0) still include trailing layer-0 extrusions.
    let non_monotonic = GCodeInputData {
        vertices: vec![
            PathVertex {
                move_type: MoveType::Extrude,
                role: GCodeExtrusionRole::Perimeter,
                layer_id: 0,
                position: [0.0, 0.0, 0.2],
                ..Default::default()
            },
            PathVertex {
                move_type: MoveType::Extrude,
                role: GCodeExtrusionRole::Perimeter,
                layer_id: 1,
                position: [1.0, 0.0, 0.4],
                ..Default::default()
            },
            PathVertex {
                move_type: MoveType::Extrude,
                role: GCodeExtrusionRole::Perimeter,
                layer_id: 0,
                position: [2.0, 0.0, 0.2],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let mut fresh_viewer = ViewerImpl::default();
    fresh_viewer.load(non_monotonic);
    fresh_viewer.set_layers_view_range(0, 0);
    assert_eq!(fresh_viewer.get_view_full_range(), [0, 0]);
    fresh_viewer.set_layers_view_range(0, 1);
    assert_eq!(fresh_viewer.get_view_full_range(), [0, 2]);
}

#[test]
fn belt_xform_transforms_phantom_and_move_positions_preserving_machine_metrics() {
    let result = GCodeProcessorResult {
        moves: vec![
            MoveVertex {
                position: [1.0, 2.0, 3.0],
                ..MoveVertex::default()
            },
            MoveVertex {
                position: [4.0, 6.0, 8.0],
                height: 0.2,
                width: 0.45,
                feedrate: 60.0,
                actual_feedrate: 55.0,
                mm3_per_mm: 0.08,
                move_type: EMoveType::Extrude,
                extrusion_role: ExtrusionRole::ExternalPerimeter,
                layer_id: 2,
                time: 1.25,
                ..MoveVertex::default()
            },
            MoveVertex {
                position: [10.0, 12.0, 14.0],
                height: 0.2,
                width: 0.45,
                feedrate: 60.0,
                actual_feedrate: 58.0,
                mm3_per_mm: 0.08,
                move_type: EMoveType::Extrude,
                extrusion_role: ExtrusionRole::ExternalPerimeter,
                layer_id: 5,
                time: 2.5,
                ..MoveVertex::default()
            },
        ]
        .into(),
        extruder_colors: vec!["#FF8040".into()],
        belt_tilt_angle: 45.0,
        ..Default::default()
    };

    // `None` matches `from_processor_result` bit-for-bit.
    let plain = from_processor_result(&result);
    let none_xform = ares_vgcode::convert::from_processor_result_with_belt_xform(&result, None);
    assert_eq!(plain, none_xform);

    // General 45-degree X-axis belt back-transform with non-zero anchor translation.
    let (sin, cos) = (std::f64::consts::FRAC_PI_4).sin_cos();
    let belt_xform = [
        [1.0, 0.0, 0.0, 10.0],
        [0.0, cos, sin, -5.0],
        [0.0, -sin, cos, 2.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let expected_pos = |p: [f32; 3]| -> [f32; 3] {
        let [x, y, z] = p.map(f64::from);
        std::array::from_fn(|r| {
            let row = belt_xform[r];
            (row[0] * x + row[1] * y + row[2] * z + row[3]) as f32
        })
    };

    let transformed =
        ares_vgcode::convert::from_processor_result_with_belt_xform(&result, Some(belt_xform));
    let mut chunked =
        ares_vgcode::convert::ProcessorConversion::with_belt_xform(&result, Some(belt_xform));
    for chunk in result.moves.chunks() {
        chunked.extend(chunk);
    }
    assert_eq!(transformed, chunked.finish());

    assert_eq!(transformed.vertices.len(), 3);
    // Phantom start vertex (from move 0) and move vertices 1, 2 all transform display position.
    let raw_positions = [[1.0, 2.0, 3.0], [4.0, 6.0, 8.0], [10.0, 12.0, 14.0]];
    for (v, raw) in transformed.vertices.iter().zip(raw_positions) {
        assert_eq!(
            v.position.map(f32::to_bits),
            expected_pos(raw).map(f32::to_bits)
        );
    }
    // Machine-space metrics (layer_id, times, flow, height, width, feedrate) stay untouched.
    for (actual, base) in transformed.vertices.iter().zip(&plain.vertices) {
        assert_eq!(actual.layer_id, base.layer_id);
        assert_eq!(actual.times, base.times);
        assert_eq!(actual.mm3_per_mm.to_bits(), base.mm3_per_mm.to_bits());
        assert_eq!(actual.height.to_bits(), base.height.to_bits());
        assert_eq!(actual.width.to_bits(), base.width.to_bits());
        assert_eq!(actual.feedrate.to_bits(), base.feedrate.to_bits());
        assert_eq!(
            actual.actual_feedrate.to_bits(),
            base.actual_feedrate.to_bits()
        );
    }
}
