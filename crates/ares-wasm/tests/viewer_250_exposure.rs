use ares_core::{
    ExtrusionRole, ProcessedGCode,
    gcode_processor::{EMoveType, GCodeProcessorResult, MoveVertex},
};
use ares_wasm::SliceOutput;

fn extrude(x: f32, y: f32, z: f32, layer_id: u32, extruder_id: u8) -> MoveVertex {
    MoveVertex {
        position: [x, y, z],
        height: 0.2,
        width: 0.4,
        move_type: EMoveType::Extrude,
        extrusion_role: ExtrusionRole::ExternalPerimeter,
        layer_id,
        extruder_id,
        cp_color_id: extruder_id,
        time: 1.0,
        ..MoveVertex::default()
    }
}

#[test]
fn translucent_filaments_rgba_colors_and_opacity_counts_are_exposed() {
    let mut output = SliceOutput::from_processed(ProcessedGCode {
        warnings: Vec::new(),
        validation_warnings: Vec::new(),
        gcode: Vec::new(),
        result: GCodeProcessorResult {
            moves: vec![
                MoveVertex {
                    position: [0.0, 0.0, 0.2],
                    ..MoveVertex::default()
                },
                extrude(10.0, 0.0, 0.2, 0, 0),
                MoveVertex {
                    position: [20.0, 0.0, 0.2],
                    move_type: EMoveType::Travel,
                    layer_id: 0,
                    extruder_id: 1,
                    cp_color_id: 1,
                    time: 0.5,
                    ..MoveVertex::default()
                },
                extrude(30.0, 0.0, 0.2, 0, 1),
            ]
            .into(),
            extruder_colors: vec!["#FF000080".into(), "#00FF00FF".into()],
            ..Default::default()
        },
        print_statistics: Default::default(),
        archive: None,
        prime_tower_outside: false,
    });
    let mut vertices = output.take_vertices();

    // Existing RGB palette getters stay intact alongside new RGBA getters.
    assert_eq!(vertices.take_tool_colors(), vec![255, 48, 48, 48, 255, 48]);
    assert_eq!(
        vertices.take_tool_colors_rgba(),
        vec![255, 48, 48, 128, 48, 255, 48, 255]
    );
    assert_eq!(
        vertices.take_color_print_colors_rgba(),
        vec![255, 48, 48, 128, 48, 255, 48, 255]
    );

    let all_roles = u32::MAX;
    let no_options = 0u16;
    // Upstream Settings.hpp:19 defaults translucent_filaments to true.
    assert!(vertices.is_translucent_filaments());
    vertices
        .prepare_vertex_colors("Tool", all_roles, no_options)
        .unwrap();
    let count = vertices.count() as u32;
    let rgba = vertices.vertex_colors_rgba_range(0, count).unwrap();
    assert_eq!(rgba.len(), 4 * count as usize);
    assert_eq!(&rgba[0..4], &[255, 48, 48, 128]);
    let last_px = rgba.len() - 4;
    assert_eq!(&rgba[last_px..], &[48, 255, 48, 255]);

    let counts = vertices.prepare_enabled_indices();
    assert_eq!(counts[0], 2);
    assert!(vertices.has_translucent_toolpaths());
    assert_eq!(vertices.enabled_translucent_segments_count(), 1);
    let segments = vertices.enabled_segments_range(0, counts[0]).unwrap();
    // Opaque extruder-1 segment precedes trailing translucent extruder-0 segment.
    let first_alpha = rgba[segments[0] as usize * 4 + 3];
    let second_alpha = rgba[segments[1] as usize * 4 + 3];
    assert_eq!((first_alpha, second_alpha), (255, 128));

    // Disabling translucent filaments forces alpha=255 and clears translucent count.
    vertices.set_translucent_filaments(false);
    assert!(!vertices.is_translucent_filaments());
    vertices
        .prepare_vertex_colors("Tool", all_roles, no_options)
        .unwrap();
    let opaque_rgba = vertices.vertex_colors_rgba_range(0, count).unwrap();
    assert!(opaque_rgba.as_chunks::<4>().0.iter().all(|px| px[3] == 255));
    assert!(!vertices.has_translucent_toolpaths());
    assert_eq!(vertices.enabled_translucent_segments_count(), 0);
}

#[test]
fn dim_previous_layers_state_and_time_mode_are_exposed() {
    let mut output = SliceOutput::from_processed(ProcessedGCode {
        warnings: Vec::new(),
        validation_warnings: Vec::new(),
        gcode: Vec::new(),
        result: GCodeProcessorResult {
            moves: vec![
                MoveVertex {
                    position: [0.0, 0.0, 0.2],
                    ..MoveVertex::default()
                },
                extrude(5.0, 0.0, 0.2, 0, 0),
                extrude(10.0, 0.0, 0.4, 1, 0),
                extrude(15.0, 0.0, 0.4, 1, 0),
                extrude(20.0, 0.0, 0.6, 2, 0),
                extrude(25.0, 0.0, 0.6, 2, 0),
            ]
            .into(),
            spiral_vase_mode: true,
            extruder_colors: vec!["#C86432".into()],
            ..Default::default()
        },
        print_statistics: Default::default(),
        archive: None,
        prime_tower_outside: false,
    });
    let mut vertices = output.take_vertices();

    assert!(!vertices.is_dim_previous_layers());
    vertices.set_dim_previous_layers(true);
    assert!(vertices.is_dim_previous_layers());
    vertices.set_dim_previous_layers_brightness(0.5);
    assert_eq!(vertices.dim_previous_layers_brightness(), 0.5);

    let all_roles = u32::MAX;
    vertices.view_range(0, 1, all_roles, 0);
    vertices
        .prepare_vertex_colors("Tool", all_roles, 0)
        .unwrap();
    let state: serde_json::Value = serde_json::from_str(&vertices.layer_colors_state()).unwrap();
    assert_eq!(state["litLayers"], serde_json::json!([-1, 1]));
    assert_eq!(state["greyBelowLayer"], 0);
    assert_eq!(state["dimBrightness"], 0.5);
    assert_eq!(state["keptVertex"], 1);

    let rgba = vertices
        .vertex_colors_rgba_range(0, vertices.count() as u32)
        .unwrap();
    // Vertex 0 (layer 0, not keptVertex) is dimmed by 0.5: [200, 100, 50] -> [100, 50, 25].
    assert_eq!(&rgba[0..4], &[100, 50, 25, 255]);
    // Vertex 1 (keptVertex) stays full brightness.
    assert_eq!(&rgba[4..8], &[200, 100, 50, 255]);

    assert_eq!(vertices.time_mode(), "Normal");
    assert_eq!(vertices.time_modes(), vec!["Normal".to_owned()]);
    vertices.set_time_mode("Stealth").unwrap();
    assert_eq!(vertices.time_mode(), "Stealth");
    assert!(vertices.set_time_mode("Unknown").is_err());
}

#[test]
fn packed_vec4_positions_hwa_and_radii_are_exposed() {
    let mut output = SliceOutput::from_processed(ProcessedGCode {
        warnings: Vec::new(),
        validation_warnings: Vec::new(),
        gcode: Vec::new(),
        result: GCodeProcessorResult {
            moves: vec![
                MoveVertex {
                    position: [0.0, 0.0, 0.2],
                    ..MoveVertex::default()
                },
                extrude(10.0, 0.0, 0.2, 0, 0),
                extrude(10.0, 10.0, 0.2, 0, 0),
                MoveVertex {
                    position: [12.0, 10.0, 0.2],
                    move_type: EMoveType::Wipe,
                    layer_id: 0,
                    time: 0.1,
                    ..MoveVertex::default()
                },
                MoveVertex {
                    position: [15.0, 10.0, 0.2],
                    move_type: EMoveType::Travel,
                    layer_id: 0,
                    time: 0.1,
                    ..MoveVertex::default()
                },
                MoveVertex {
                    position: [15.0, 10.0, 0.2],
                    move_type: EMoveType::Retract,
                    layer_id: 0,
                    time: 0.05,
                    ..MoveVertex::default()
                },
            ]
            .into(),
            ..Default::default()
        },
        print_statistics: Default::default(),
        archive: None,
        prime_tower_outside: false,
    });
    let mut vertices = output.take_vertices();
    let count = vertices.count() as u32;

    let pos4 = vertices.positions_vec4_range(0, count).unwrap();
    assert_eq!(pos4.len(), 4 * count as usize);
    // Vertex 0: phantom start of extrusion at (0, 0, 0.2 - 0.1), not a joint (w = 0.0).
    assert_eq!(&pos4[0..4], &[0.0, 0.0, 0.1, 0.0]);
    // Vertex 1: corner (10, 0, 0.1) is a joint between two valid extrusions (w = 0.5).
    assert_eq!(&pos4[4..8], &[10.0, 0.0, 0.1, 0.5]);

    assert_eq!(vertices.travels_radius(), 0.1);
    assert_eq!(vertices.wipes_radius(), 0.1);
    vertices.set_travels_radius(0.35);
    vertices.set_wipes_radius(0.25);
    assert_eq!(vertices.travels_radius(), 0.35);
    assert_eq!(vertices.wipes_radius(), 0.25);

    let hwa = vertices.heights_widths_angles_range(0, count).unwrap();
    assert_eq!(hwa.len(), 4 * count as usize);
    // Extrusion depth bias = 0.0; corner angle = +pi/2 at vertex 1.
    assert_eq!(hwa[0], 0.2);
    assert_eq!(hwa[1], 0.4);
    assert_eq!(hwa[3], 0.0);
    assert!((hwa[6] - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    // Wipe vertices use wipes_radius = 0.25 and depth bias = 0.05.
    let tags = vertices.tags_range(0, count).unwrap();
    let wipe_idx = (0..count as usize)
        .find(|&i| tags[4 * i + 1] == 9)
        .expect("wipe vertex");
    assert_eq!(&hwa[4 * wipe_idx..4 * wipe_idx + 2], &[0.25, 0.25]);
    assert_eq!(hwa[4 * wipe_idx + 3], 0.05);
    // Travel vertices use travels_radius = 0.35 and depth bias = 0.0.
    let travel_idx = (0..count as usize)
        .find(|&i| tags[4 * i + 1] == 8)
        .expect("travel vertex");
    assert_eq!(&hwa[4 * travel_idx..4 * travel_idx + 2], &[0.35, 0.35]);
    assert_eq!(hwa[4 * travel_idx + 3], 0.0);
    // Retract option vertex uses depth bias = 0.1.
    let retract_idx = (0..count as usize)
        .find(|&i| tags[4 * i + 1] == 1)
        .expect("retract vertex");
    assert_eq!(hwa[4 * retract_idx + 3], 0.1);
}

#[test]
fn unset_color_range_returns_null_json_for_empty_or_hidden_ranges() {
    // 1. Empty VertexBuffers: every range view is unset and must serialize to JSON null.
    let mut empty = ares_wasm::VertexBuffers::default();
    empty
        .prepare_vertex_colors("Height", u32::MAX, u16::MAX)
        .unwrap();
    for view in ["Height", "Width", "PressureAdvance", "LayerTimeLinear"] {
        assert_eq!(empty.color_range(view).unwrap(), "null", "empty {view}");
    }

    // 2. Custom-only extrusion with Custom role hidden leaves Width / Flow ranges unset.
    let mut output = SliceOutput::from_processed(ProcessedGCode {
        warnings: Vec::new(),
        validation_warnings: Vec::new(),
        gcode: Vec::new(),
        result: GCodeProcessorResult {
            moves: vec![
                MoveVertex {
                    position: [0.0, 0.0, 0.2],
                    ..MoveVertex::default()
                },
                MoveVertex {
                    position: [10.0, 0.0, 0.2],
                    height: 0.2,
                    width: 0.4,
                    move_type: EMoveType::Extrude,
                    extrusion_role: ExtrusionRole::Custom,
                    layer_id: 0,
                    time: 1.0,
                    ..MoveVertex::default()
                },
            ]
            .into(),
            ..Default::default()
        },
        print_statistics: Default::default(),
        archive: None,
        prime_tower_outside: false,
    });
    let mut vertices = output.take_vertices();
    let hide_custom = !(1u32 << ares_vgcode::GCodeExtrusionRole::Custom.index());
    vertices
        .prepare_vertex_colors("Width", hide_custom, 0)
        .unwrap();
    for view in ["Width", "VolumetricFlowRate", "ActualVolumetricFlowRate"] {
        assert_eq!(
            vertices.color_range(view).unwrap(),
            "null",
            "hidden custom {view}"
        );
    }
    // Height is still populated for Custom extrusions even when Custom role is hidden.
    let height: serde_json::Value =
        serde_json::from_str(&vertices.color_range("Height").unwrap()).unwrap();
    let values = height["values"].as_array().unwrap();
    assert_eq!(values.len(), 1);
    assert!((values[0].as_f64().unwrap() - 0.2).abs() < 1e-6);
}
