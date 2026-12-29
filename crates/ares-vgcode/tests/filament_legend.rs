use ares_core::PrintEstimatedStatistics;
use ares_core::gcode_processor::{EMoveType, GCodeProcessorResult, MoveVertex};
use ares_vgcode::{
    DUMMY_COLOR, FilamentColumn, ViewerImpl, convert::from_processor_result, filament_legend,
};

// Failure modes beyond the single-extruder E2E: unused tools becoming rows,
// sparse tool ids losing order/colors, absent buckets showing columns, missing
// tool colors not padded, and Flushed/Tower ordering or Total visibility drifting.
#[test]
fn used_extruders_select_volume_columns_and_pad_colors() {
    let extrude = |extruder_id| MoveVertex {
        move_type: EMoveType::Extrude,
        extruder_id,
        position: [f32::from(extruder_id), 0.0, 0.2],
        ..MoveVertex::default()
    };
    let mut result = GCodeProcessorResult {
        moves: vec![MoveVertex::default(), extrude(2), extrude(0)].into(),
        print_statistics: PrintEstimatedStatistics {
            model_volumes_per_extruder: vec![1000.0, 5.0, 2000.0],
            support_volumes_per_extruder: vec![0.0, 0.0, 300.0],
            flush_per_filament: vec![40.0],
            wipe_tower_volumes_per_extruder: vec![0.0, 0.0, 50.0],
            ..Default::default()
        },
        extruder_colors: vec!["#FF0000".into()],
        filament_diameters: vec![1.75, 1.75, 2.85],
        filament_densities: vec![1.24, 1.0, 1.04],
        ..Default::default()
    };
    let mut viewer = ViewerImpl::default();
    viewer.load(from_processor_result(&result));
    let legend = filament_legend(&viewer, &result);
    use FilamentColumn::*;
    assert_eq!(viewer.get_used_extruders_ids(), [0, 2]);
    assert_eq!(legend.columns, [Model, Support, Flushed, Tower, Total]);
    assert_eq!(
        legend
            .rows
            .iter()
            .map(|row| row.extruder_id)
            .collect::<Vec<_>>(),
        [0, 2]
    );
    // LibVGCodeWrapper.cpp:58-61 clamps dark channels to 48.
    assert_eq!(legend.rows[0].color, [255, 48, 48]);
    assert_eq!(legend.rows[1].color, DUMMY_COLOR);
    assert_eq!(legend.rows[0].volumes, [1000.0, 0.0, 40.0, 0.0]);
    assert_eq!(legend.rows[1].volumes, [2000.0, 300.0, 0.0, 50.0]);
    assert_eq!(legend.filament_diameters, result.filament_diameters);
    assert_eq!(legend.filament_densities, result.filament_densities);

    result.print_statistics = PrintEstimatedStatistics {
        model_volumes_per_extruder: vec![1000.0],
        support_volumes_per_extruder: vec![0.0, 99.0], // unused extruder
        ..Default::default()
    };
    assert_eq!(filament_legend(&viewer, &result).columns, [Model]);
    // Empty input is a no-op upstream (ViewerImpl.cpp:990-991); a real reload resets.
    viewer.load(ares_vgcode::GCodeInputData {
        vertices: vec![ares_vgcode::PathVertex::default()],
        ..Default::default()
    });
    assert!(viewer.get_used_extruders_ids().is_empty());
    let empty = filament_legend(&viewer, &result);
    assert!(empty.columns.is_empty());
    assert!(empty.rows.is_empty());
}

#[test]
fn filament_legend_carries_move_type_stats_and_processor_totals() {
    use ares_core::gcode_processor::{EMoveType, GCodeProcessorResult, MoveVertex};
    use ares_core::{ExtrusionRole, PrintEstimatedStatistics};
    use ares_vgcode::{
        GCodeExtrusionRole, MoveType, ViewerImpl, convert::from_processor_result, filament_legend,
    };
    use std::collections::BTreeMap;
    let at = |move_type, time, delta, travel| MoveVertex {
        move_type,
        time,
        delta_extruder: delta,
        travel_dist: travel,
        ..MoveVertex::default()
    };
    let mut result = GCodeProcessorResult {
        moves: vec![
            MoveVertex::default(),
            at(EMoveType::Retract, 1.0, -2.0, 0.0),
            at(EMoveType::Unretract, 0.5, 2.0, 0.0),
            at(EMoveType::Travel, 1.25, 0.0, 7.5),
            at(EMoveType::ToolChange, 0.25, 0.0, 0.0),
            at(EMoveType::Travel, 0.0, 0.0, 3.0),
            MoveVertex {
                internal_only: true,
                move_type: EMoveType::Travel,
                time: 9.0,
                travel_dist: 99.0,
                ..MoveVertex::default()
            },
            at(EMoveType::Wipe, 0.75, 0.0, 1.25),
            at(EMoveType::Seam, 0.125, 0.0, 0.0),
        ]
        .into(),
        print_statistics: PrintEstimatedStatistics {
            used_filaments_per_role: BTreeMap::from([
                (ExtrusionRole::Perimeter, (1.234, 2.5)),
                (ExtrusionRole::WipeTower, (0.5, 1.0)),
            ]),
            total_travel_distance: 10.5,
            total_travel_moves: 2,
            total_filament_changes: 3,
            total_extruder_changes: 1,
            total_filament_load_time: 0.5,
            total_filament_unload_time: 0.75,
            total_tool_change_time: 1.25,
            total_seam_gap_distance: 0.4,
            total_seam_scarf_distance: 0.6,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut viewer = ViewerImpl::default();
    viewer.load(from_processor_result(&result));
    let stats = filament_legend(&viewer, &result).stats;
    let idx = |kind: MoveType| kind.index();
    assert_eq!(stats.move_type_times[idx(MoveType::Retract)], 1.0);
    assert_eq!(stats.move_type_times[idx(MoveType::Unretract)], 0.5);
    assert_eq!(stats.move_type_times[idx(MoveType::Travel)], 1.25);
    assert_eq!(stats.move_type_times[idx(MoveType::Wipe)], 0.75);
    assert_eq!(stats.move_type_times[idx(MoveType::Seam)], 0.125);
    assert_eq!(stats.move_type_distances[idx(MoveType::Retract)], 2.0);
    assert_eq!(stats.move_type_distances[idx(MoveType::Unretract)], 2.0);
    assert_eq!(stats.move_type_distances[idx(MoveType::Travel)], 10.5);
    assert_eq!(stats.move_type_distances[idx(MoveType::ToolChange)], 0.0);
    assert_eq!(stats.move_type_distances[idx(MoveType::Wipe)], 1.25);
    assert_eq!(stats.total_travel_distance, 10.5);
    assert_eq!(stats.total_travel_moves, 2);
    assert_eq!(stats.total_filament_changes, 3);
    assert_eq!(stats.total_extruder_changes, 1);
    assert_eq!(stats.total_filament_load_time, 0.5);
    assert_eq!(stats.total_filament_unload_time, 0.75);
    assert_eq!(stats.total_tool_change_time, 1.25);
    assert_eq!(stats.total_seam_gap_distance, 0.4);
    assert_eq!(stats.total_seam_scarf_distance, 0.6);
    let usage = |role: GCodeExtrusionRole| {
        stats
            .role_usages
            .iter()
            .find(|item| item.role_id == role as u8)
            .map(|item| (item.meters, item.grams))
            .unwrap()
    };
    assert_eq!(usage(GCodeExtrusionRole::Perimeter), (1.234, 2.5));
    assert_eq!(usage(GCodeExtrusionRole::WipeTower), (0.5, 1.0));
    // A second legend build reads the changed totals from the result again.
    result.print_statistics.total_extruder_changes = 7;
    assert_eq!(
        filament_legend(&viewer, &result)
            .stats
            .total_extruder_changes,
        7
    );
}
