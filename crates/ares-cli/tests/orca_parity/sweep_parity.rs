//! Native-backed parity cases for the option sweep root causes.
#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Output,
};

use crate::{
    artifacts,
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

#[path = "sweep_parity/cli_preset_saved_project.rs"]
mod cli_preset_saved_project;

#[path = "sweep_parity/cli_preset_downward.rs"]
mod cli_preset_downward;

#[path = "sweep_parity/cli_preset_downward_cases.rs"]
mod cli_preset_downward_cases;

#[path = "sweep_parity/cli_preset_downward_routes.rs"]
mod cli_preset_downward_routes;

#[path = "sweep_parity/cli_preset_flush_table.rs"]
mod cli_preset_flush_table;

#[path = "sweep_parity/adaptive_pa_loop_tags.rs"]
mod adaptive_pa_loop_tags;
#[path = "sweep_parity/archimedean_top_surface.rs"]
mod archimedean_top_surface;
#[path = "sweep_parity/extra_perimeters_overhang.rs"]
mod extra_perimeters_overhang;

#[path = "sweep_parity/gyroid_arc_rounding.rs"]
mod gyroid_arc_rounding;

#[path = "sweep_parity/hilbert_scaled_bounds.rs"]
mod hilbert_scaled_bounds;

#[path = "sweep_parity/large_models.rs"]
mod large_models;
#[path = "sweep_parity/perobject_draft_skirt.rs"]
mod perobject_draft_skirt;
#[path = "sweep_parity/perobject_draft_skirt_flow.rs"]
mod perobject_draft_skirt_flow;
#[path = "sweep_parity/perobject_draft_skirt_travel.rs"]
mod perobject_draft_skirt_travel;
#[path = "sweep_parity/witness.rs"]
mod witness;

#[path = "sweep_parity/a1_timelapse_toolchange.rs"]
mod a1_timelapse_toolchange;

#[path = "sweep_parity/n1_seam_mesh.rs"]
mod n1_seam_mesh;

#[path = "sweep_parity/n2_auto_brim.rs"]
mod n2_auto_brim;

#[path = "sweep_parity/b3_raft_empty_first.rs"]
mod b3_raft_empty_first;

#[path = "sweep_parity/validate_order.rs"]
mod validate_order;

#[path = "sweep_parity/b1_validate_tower_checks.rs"]
mod b1_validate_tower_checks;

#[path = "sweep_parity/b2_tower_fit.rs"]
mod b2_tower_fit;

#[path = "sweep_parity/d1_saved_tower_reports.rs"]
mod d1_saved_tower_reports;

#[path = "sweep_parity/d2_refusal_warnings.rs"]
mod d2_refusal_warnings;

#[path = "sweep_parity/d3_saved_membership_reload.rs"]
mod d3_saved_membership_reload;

#[path = "sweep_parity/b4_medial_axis_retry.rs"]
mod b4_medial_axis_retry;

#[path = "sweep_parity/b5_zaa_min_z.rs"]
mod b5_zaa_min_z;

#[path = "sweep_parity/b6_archive_empty_footprint.rs"]
mod b6_archive_empty_footprint;

#[path = "sweep_parity/nil_flow_ratio.rs"]
mod nil_flow_ratio;

#[path = "sweep_parity/c2_gyroid_grid.rs"]
mod c2_gyroid_grid;
#[path = "sweep_parity/warning_order.rs"]
mod warning_order;

#[path = "sweep_parity/validate_warnings.rs"]
mod validate_warnings;

#[path = "sweep_parity/c3_lockedzag_symmetric.rs"]
mod c3_lockedzag_symmetric;
#[path = "sweep_parity/object_belt_brim.rs"]
mod object_belt_brim;

#[path = "sweep_parity/c4_gap_fill_loop.rs"]
mod c4_gap_fill_loop;

#[path = "sweep_parity/c5_support_crossing.rs"]
mod c5_support_crossing;

#[path = "sweep_parity/c6_belt_scarf.rs"]
mod c6_belt_scarf;

#[path = "sweep_parity/a_by_layer_brim_travel.rs"]
mod a_by_layer_brim_travel;

#[path = "sweep_parity/a_by_object_external_holes.rs"]
mod a_by_object_external_holes;

#[path = "sweep_parity/a_by_object_approach_travel.rs"]
mod a_by_object_approach_travel;

#[path = "sweep_parity/a_raft_crossing_travel.rs"]
mod a_raft_crossing_travel;

#[path = "sweep_parity/c1_tower_fit_flush.rs"]
mod c1_tower_fit_flush;

#[path = "sweep_parity/c7_adhesiveness_category.rs"]
mod c7_adhesiveness_category;

#[path = "sweep_parity/c8_zaa_seam.rs"]
mod c8_zaa_seam;

#[path = "sweep_parity/c9_first_layer_center.rs"]
mod c9_first_layer_center;

#[path = "sweep_parity/c10_fan_support_layer.rs"]
mod c10_fan_support_layer;

#[path = "sweep_parity/c11_toolchanges_tower.rs"]
mod c11_toolchanges_tower;

#[path = "sweep_parity/extra_bridge_layer_leftover.rs"]
mod extra_bridge_layer_leftover;

#[path = "sweep_parity/extra_bridge_region0_flow.rs"]
mod extra_bridge_region0_flow;

#[path = "sweep_parity/bridge_postprocess_empty_top_diff.rs"]
mod bridge_postprocess_empty_top_diff;

#[path = "sweep_parity/c12_exhaust_fan_comment.rs"]
mod c12_exhaust_fan_comment;

#[path = "sweep_parity/s028_empty_layer_timelapse.rs"]
mod s028_empty_layer_timelapse;

#[path = "sweep_parity/type1_contact_wipe_ironing_guard.rs"]
mod type1_contact_wipe_ironing_guard;

#[path = "sweep_parity/s336_overhang_wall_tool.rs"]
mod s336_overhang_wall_tool;

#[path = "sweep_parity/s519_support_zero_length_speed.rs"]
mod s519_support_zero_length_speed;

#[path = "sweep_parity/s062_zaa_wipe_arc.rs"]
mod s062_zaa_wipe_arc;

#[path = "sweep_parity/raft_support_walls.rs"]
mod raft_support_walls;

#[path = "sweep_parity/belt_support_crossing.rs"]
mod belt_support_crossing;
#[path = "sweep_parity/initial_filament.rs"]
mod initial_filament;
#[path = "sweep_parity/legacy_brackets.rs"]
mod legacy_brackets;

#[path = "sweep_parity/header_print_regions.rs"]
mod header_print_regions;

#[path = "sweep_parity/mixed_sublayer_labels.rs"]
mod mixed_sublayer_labels;

#[path = "sweep_parity/mixed_sublayer_support.rs"]
mod mixed_sublayer_support;

#[path = "sweep_parity/estimated_tower_mixed.rs"]
mod estimated_tower_mixed;

#[path = "sweep_parity/mixed_gradient_whole_layer.rs"]
mod mixed_gradient_whole_layer;

#[path = "sweep_parity/mixed_filament_maps.rs"]
mod mixed_filament_maps;

#[path = "sweep_parity/support_zero_spacing.rs"]
mod support_zero_spacing;

#[path = "sweep_parity/printable_object_placeholders.rs"]
mod printable_object_placeholders;

#[path = "sweep_parity/by_object_pressure_equalizer.rs"]
mod by_object_pressure_equalizer;

#[path = "sweep_parity/raft_infill_layer_parity.rs"]
mod raft_infill_layer_parity;

#[path = "sweep_parity/single_layer_raft_heights.rs"]
mod single_layer_raft_heights;

#[path = "sweep_parity/support_cubic_frame.rs"]
mod support_cubic_frame;

#[path = "sweep_parity/contour_before_simplify.rs"]
mod contour_before_simplify;

#[path = "sweep_parity/brim_support_extruder.rs"]
mod brim_support_extruder;

#[path = "sweep_parity/brim_plate_frame.rs"]
mod brim_plate_frame;

#[path = "sweep_parity/adaptive_infill_lobe_tie.rs"]
mod adaptive_infill_lobe_tie;

#[path = "sweep_parity/spiral_vase_smooth.rs"]
mod spiral_vase_smooth;

#[path = "sweep_parity/wipe_tower_cone_brim.rs"]
mod wipe_tower_cone_brim;

#[path = "sweep_parity/seam_query_unscaled_float.rs"]
mod seam_query_unscaled_float;

#[path = "sweep_parity/multi_region_efc_closing_radius.rs"]
mod multi_region_efc_closing_radius;

#[path = "sweep_parity/precise_z_height_saturation.rs"]
mod precise_z_height_saturation;

#[path = "sweep_parity/floating_layer_config_ranges.rs"]
mod floating_layer_config_ranges;

#[path = "sweep_parity/model_settings_element_order.rs"]
mod model_settings_element_order;

#[path = "sweep_parity/scarf_z_contoured_length.rs"]
mod scarf_z_contoured_length;

#[path = "sweep_parity/painted_used_filament_extruders.rs"]
mod painted_used_filament_extruders;

#[path = "sweep_parity/object_filament_extruders.rs"]
mod object_filament_extruders;

#[path = "sweep_parity/mixed_sublayer_emitted_flow.rs"]
mod mixed_sublayer_emitted_flow;

#[path = "sweep_parity/travel_lift_band_restore.rs"]
mod travel_lift_band_restore;

#[path = "sweep_parity/additional_fan_tool_ordering.rs"]
mod additional_fan_tool_ordering;

#[path = "sweep_parity/lightning_off_origin_peak.rs"]
mod lightning_off_origin_peak;

include!("sweep_parity_more.rs");

#[path = "sweep_parity/arachne_junction_bead_diff.rs"]
mod arachne_junction_bead_diff;

#[path = "sweep_parity/arachne_transition_end_guards.rs"]
mod arachne_transition_end_guards;

#[path = "sweep_parity/dynamic_flush_matrix_stride.rs"]
mod dynamic_flush_matrix_stride;

#[path = "sweep_parity/outer_wall_volumetric_speed_f32.rs"]
mod outer_wall_volumetric_speed_f32;

#[path = "sweep_parity/base_support_caps_clip_end.rs"]
mod base_support_caps_clip_end;

#[path = "sweep_parity/by_object_spiral_transition_lift.rs"]
mod by_object_spiral_transition_lift;

#[path = "sweep_parity/flush_table_refusal.rs"]
mod flush_table_refusal;
#[path = "sweep_parity/plate_checks_before_slicing.rs"]
mod plate_checks_before_slicing;

pub(super) const N3MAX10: [&str; 3] = [
    "Elegoo/machine/EN3SERIES/Elegoo Neptune 3 Max 1.0 nozzle.json",
    "Elegoo/process/EN3SERIES/0.50mm Standard @Elegoo N3Max 1.0 nozzle.json",
    "Elegoo/filament/EN3SERIES/Elegoo PLA @EN3 Series.json",
];

pub(super) const K1: [&str; 3] = [
    "Creality/machine/Creality K1 (0.4 nozzle).json",
    "Creality/process/0.20mm Standard @Creality K1 (0.4 nozzle).json",
    "Creality/filament/Generic PLA HF @Creality.json",
];

pub(super) fn temp_root(prefix: &str) -> PathBuf {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

pub(super) fn normal_gcode(path: &Path) -> Vec<u8> {
    fs::read(path)
        .unwrap()
        .split_inclusive(|byte| *byte == b'\n')
        .filter(|line| !line.starts_with(b"; generated by "))
        .flatten()
        .copied()
        .collect()
}

pub(super) fn compare_slice(
    runner: &OrcaRunner,
    root: &Path,
    argv: &[OsString],
) -> (Output, Output) {
    let native = run(runner.bin(), root, "native", argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native failed at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    assert_eq!(
        normal_gcode(&ares_cwd.join("out/plate_1.gcode")),
        normal_gcode(&native_cwd.join("out/plate_1.gcode")),
        "complete G-code differs at {root:?}"
    );
    (native, ares)
}

pub(super) fn compare_refusal(
    runner: &OrcaRunner,
    root: &Path,
    argv: &[OsString],
    code: i32,
) -> (Output, Output) {
    let native = run(runner.bin(), root, "native", argv);
    let native_out = root.join("native/cwd/out");
    assert_eq!(
        native.status.code(),
        Some(code),
        "Native exit at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(inventory(&native_out), ["result.json"], "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", argv);
    let ares_out = root.join("ares/cwd/out");
    assert_eq!(
        ares.status.code(),
        Some(code),
        "Ares exit at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(ares.stdout, native.stdout, "stdout differs at {root:?}");
    assert_eq!(ares.stderr, native.stderr, "stderr differs at {root:?}");
    assert_eq!(inventory(&ares_out), ["result.json"], "{root:?}");
    let native_report = fs::read(native_out.join("result.json")).unwrap();
    let ares_report = fs::read(ares_out.join("result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    (native, ares)
}

pub(super) fn compare_stock_model(
    runner: &OrcaRunner,
    label: &str,
    [machine, process, filament]: [&str; 3],
    model: &str,
) {
    let root = temp_root(&format!("sweep-stock-{label}-"));
    let resources = crate::runner::repo_root().join("OrcaSlicer/resources");
    let profiles = resources.join("profiles");
    let argv = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!(
            "{};{}",
            profiles.join(machine).display(),
            profiles.join(process).display()
        )
        .into(),
        "--load-filaments".into(),
        profiles.join(filament).into_os_string(),
        resources.join("handy_models").join(model).into_os_string(),
    ];
    compare_slice(runner, &root, &argv);
}
