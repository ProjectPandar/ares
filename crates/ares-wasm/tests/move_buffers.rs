use ares_core::{
    ProcessedGCode,
    gcode_processor::{EMoveType, GCodeProcessorResult, MoveVertex},
};
use ares_wasm::SliceOutput;

#[test]
fn processed_buffers_preserve_ids_and_owned_data() {
    let vertex = MoveVertex {
        gcode_id: 16777217,
        // libvgcode `Layers::update` requires layer ids to start at 0.
        layer_id: 0,
        internal_only: true,
        move_type: EMoveType::Extrude,
        position: [1.0, 2.0, 3.0],
        time: 7.0,
        ..MoveVertex::default()
    };
    let mut output = SliceOutput::from_processed(ProcessedGCode {
        warnings: Vec::new(),
        validation_warnings: Vec::new(),
        gcode: b"G1 X1\n".to_vec(),
        result: GCodeProcessorResult {
            moves: vec![MoveVertex::default(), vertex].into(),
            spiral_vase_mode: true,
            extruder_colors: vec!["#FF0000".into()],
            ..Default::default()
        },
        print_statistics: Default::default(),
        archive: None,
        prime_tower_outside: false,
    });
    assert_eq!(output.take_gcode(), b"G1 X1\n");
    assert!(output.take_gcode().is_empty());
    let mut vertices = output.take_vertices();
    let mut moves = output.take_moves();
    assert_eq!(moves.count(), 2);
    assert_eq!(moves.take_ids(), [0, 0, 16777217, 0]);
    assert_eq!(&moves.take_values()[12..15], &[1.0, 2.0, 3.0]);
    assert_eq!(&moves.take_tags()[5..], &[10, 0, 0, 0, 1]);
    assert!(moves.take_ids().is_empty());
    assert!(moves.take_values().is_empty());
    assert!(moves.take_tags().is_empty());
    let legend: serde_json::Value =
        serde_json::from_str(&vertices.filament_legend().unwrap()).unwrap();
    assert_eq!(legend["stats"]["totalFilamentChanges"], 0);
    assert_eq!(legend["stats"]["moveTypeTimes"][0], 0.0);
    assert_eq!(vertices.count(), 2);
    assert!(vertices.spiral_vase_mode());
    assert_eq!(
        vertices.ids_range(0, vertices.count() as u32).unwrap(),
        [16777217, 0, 16777217, 0]
    );
    let values = vertices.values_range(0, vertices.count() as u32).unwrap();
    assert_eq!(&values[..3], &[0.0; 3]);
    assert_eq!(&values[16..19], &[1.0, 2.0, 3.0]);
    assert_eq!(values[10], 0.0);
    assert_eq!(values[12], 7.0);
    assert_eq!(values[26], 7.0);
    assert_eq!(values[28], 7.0);
    assert_eq!(vertices.take_tool_colors(), [255, 48, 48]);
    assert_eq!(vertices.take_color_print_colors(), [255, 48, 48]);
    let mut empty = output.take_moves();
    assert_eq!(empty.count(), 0);
    assert!(empty.take_ids().is_empty());
    assert!(empty.take_values().is_empty());
    assert!(empty.take_tags().is_empty());
}

#[test]
fn vertex_buffers_carry_libvgcode_layer_zs() {
    let at = |move_type, layer_id, z| MoveVertex {
        move_type,
        layer_id,
        position: [0.0, 0.0, z],
        ..MoveVertex::default()
    };
    let mut output = SliceOutput::from_processed(ProcessedGCode {
        warnings: Vec::new(),
        validation_warnings: Vec::new(),
        gcode: Vec::new(),
        result: GCodeProcessorResult {
            moves: vec![
                MoveVertex::default(),
                at(EMoveType::Travel, 0, 5.0),
                at(EMoveType::Extrude, 0, 0.2),
                at(EMoveType::Travel, 1, 0.6),
                at(EMoveType::Extrude, 1, 0.4),
                at(EMoveType::Travel, 2, 0.8),
            ]
            .into(),
            spiral_vase_mode: false,
            ..Default::default()
        },
        print_statistics: Default::default(),
        archive: None,
        prime_tower_outside: false,
    });
    let mut vertices = output.take_vertices();
    assert_eq!(
        vertices.ids_range(0, vertices.count() as u32).unwrap()[1..]
            .iter()
            .step_by(2)
            .copied()
            .collect::<Vec<_>>(),
        [0, 0, 0, 0, 1, 1, 1, 1, 2, 2]
    );
    // Layers::update: the z of the layer's last non-custom extrusion, 0 without one.
    assert_eq!(vertices.take_layer_zs(), [0.2, 0.4, 0.0]);
}

#[test]
fn vertex_buffers_view_range_follows_the_layer_range() {
    let at = |move_type, layer_id| MoveVertex {
        move_type,
        layer_id,
        ..MoveVertex::default()
    };
    let mut output = SliceOutput::from_processed(ProcessedGCode {
        warnings: Vec::new(),
        validation_warnings: Vec::new(),
        gcode: Vec::new(),
        result: GCodeProcessorResult {
            moves: vec![
                MoveVertex::default(),
                at(EMoveType::Travel, 0),
                at(EMoveType::Extrude, 0),
                at(EMoveType::Travel, 1),
                at(EMoveType::Extrude, 1),
                at(EMoveType::Travel, 2),
            ]
            .into(),
            spiral_vase_mode: false,
            ..Default::default()
        },
        print_statistics: Default::default(),
        archive: None,
        prime_tower_outside: false,
    });
    let mut vertices = output.take_vertices();
    let tags = vertices.tags_range(0, vertices.count() as u32).unwrap();
    let ids = vertices.ids_range(0, vertices.count() as u32).unwrap();
    let all_roles = u32::MAX;
    let (travels, seams) = (1 << 0, 1 << 4);
    for (layers, current_layer) in [([0, 0], 0), ([0, 1], 1)] {
        let [first, last, current] =
            vertices.view_range(layers[0], layers[1], all_roles, seams)[..]
        else {
            panic!("three indices");
        };
        assert_eq!(last, current);
        assert!(first < last);
        // libvgcode `update_view_full_range`: with travels hidden the range ends
        // at the last extrusion of the top layer.
        let current = current as usize;
        assert_eq!(tags[4 * current + 1], 10, "extrusion at {current}");
        assert_eq!(ids[2 * current + 1], current_layer);
    }
    // Top layer only (the GCodeViewer default): a top layer without visible
    // vertices walks the enabled start to the last vertex (ViewerImpl.cpp:1796-1808).
    let [_, last, current] = vertices.view_range(1, 9, all_roles, seams)[..] else {
        panic!("three indices");
    };
    assert_eq!(
        [last, current].map(|id| id as usize),
        [ids.len() / 2 - 1; 2]
    );
    // Visible travels extend the range over the trailing travel of the top layer.
    let [_, last, _] = vertices.view_range(0, 2, all_roles, travels | seams)[..] else {
        panic!("three indices");
    };
    assert_eq!(last as usize, ids.len() / 2 - 1);
    // Hiding every role leaves nothing visible: `Range()`.
    assert_eq!(vertices.view_range(0, 2, 0, seams), [0, 0, 0]);
}

#[test]
fn filament_legend_json_carries_core_legend_stats() {
    let result = GCodeProcessorResult {
        moves: vec![
            MoveVertex::default(),
            MoveVertex {
                move_type: EMoveType::Travel,
                time: 2.0,
                travel_dist: 15.0,
                ..MoveVertex::default()
            },
        ]
        .into(),
        print_statistics: ares_core::PrintEstimatedStatistics {
            total_travel_distance: 15.0,
            total_travel_moves: 1,
            total_filament_changes: 2,
            total_extruder_changes: 1,
            total_filament_load_time: 0.5,
            total_filament_unload_time: 0.25,
            total_tool_change_time: 1.5,
            total_seam_gap_distance: 0.4,
            total_seam_scarf_distance: 0.6,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut output = SliceOutput::from_processed(ProcessedGCode {
        warnings: Vec::new(),
        validation_warnings: Vec::new(),
        gcode: Vec::new(),
        prime_tower_outside: false,
        result,
        print_statistics: Default::default(),
        archive: None,
    });
    let vertices = output.take_vertices();
    let legend: serde_json::Value =
        serde_json::from_str(&vertices.filament_legend().unwrap()).unwrap();
    assert!(legend.get("colorPrint").is_none());
    let stats = &legend["stats"];
    assert_eq!(stats["totalFilamentChanges"], 2);
    assert_eq!(stats["totalExtruderChanges"], 1);
    assert_eq!(stats["totalFilamentLoadTime"], 0.5);
    assert_eq!(stats["totalFilamentUnloadTime"], 0.25);
    assert_eq!(stats["totalToolChangeTime"], 1.5);
    assert_eq!(stats["totalTravelDistance"], 15.0);
    assert_eq!(stats["totalTravelMoves"], 1);
    assert_eq!(stats["totalSeamGapDistance"], 0.4);
    assert_eq!(stats["totalSeamScarfDistance"], 0.6);
    assert_eq!(stats["moveTypeTimes"][8], 2.0);
    assert_eq!(stats["moveTypeDistances"][8], 15.0);
    assert_eq!(stats["roleUsages"], serde_json::json!([]));
}
