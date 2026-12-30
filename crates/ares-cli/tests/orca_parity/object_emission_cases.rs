//! GCode object emission and writer-motion parity cases.

#[path = "bbl_absolute_e_end_label_reset.rs"]
mod bbl_absolute_e_end_label_reset;
#[path = "bbl_layer_object_labels.rs"]
mod bbl_layer_object_labels;
#[path = "belt_frame_tilt_decouple.rs"]
mod belt_frame_tilt_decouple;
#[path = "belt_print.rs"]
mod belt_print;
#[path = "byobject_transition_lift_gate.rs"]
mod byobject_transition_lift_gate;
#[path = "mm_flush_into_infill_labels.rs"]
mod mm_flush_into_infill_labels;
#[path = "p1s_bylayer_brim.rs"]
mod p1s_bylayer_brim;
#[path = "print_order_as_obj_list.rs"]
mod print_order_as_obj_list;
#[path = "print_order_strategies.rs"]
mod print_order_strategies;
#[path = "retract_internal_regions_routed.rs"]
mod retract_internal_regions_routed;

#[path = "deferred_lift_epsilon.rs"]
mod deferred_lift_epsilon;

#[path = "jerk_dedup_tolerance.rs"]
mod jerk_dedup_tolerance;

#[path = "pa_signed_zero.rs"]
mod pa_signed_zero;

#[path = "runner/custom_temperature_command_scan.rs"]
mod custom_temperature_command_scan;

#[path = "avoid_once_ankermake5.rs"]
mod avoid_once_ankermake5;

#[path = "velocity_limit_comments.rs"]
mod velocity_limit_comments;

#[path = "first_layer_travel_acceleration_predicate.rs"]
mod first_layer_travel_acceleration_predicate;

#[path = "first_layer_travel_jerk.rs"]
mod first_layer_travel_jerk;

#[path = "merged_jerk_tolerance.rs"]
mod merged_jerk_tolerance;

#[path = "merged_jerk_precision.rs"]
mod merged_jerk_precision;

#[path = "accel_to_decel_precision.rs"]
mod accel_to_decel_precision;

#[path = "machine_jerk_rounding.rs"]
mod machine_jerk_rounding;

#[path = "repetier_jerk_precision.rs"]
mod repetier_jerk_precision;

#[path = "klipper_separate_jerk_precision.rs"]
mod klipper_separate_jerk_precision;

#[path = "klipper_separate_jerk_xy_clamp.rs"]
mod klipper_separate_jerk_xy_clamp;

#[path = "bbl_jerk_tail_precision.rs"]
mod bbl_jerk_tail_precision;

#[path = "machine_acceleration_cache_rounding.rs"]
mod machine_acceleration_cache_rounding;

#[path = "bbl_separate_jerk_tail_gate.rs"]
mod bbl_separate_jerk_tail_gate;

#[path = "repetier_travel_cache_gate.rs"]
mod repetier_travel_cache_gate;

#[path = "bbl_pressure_advance_precedence.rs"]
mod bbl_pressure_advance_precedence;

#[path = "bbl_jerk_tail_signed_zero.rs"]
mod bbl_jerk_tail_signed_zero;

#[path = "scan_unretract_comment.rs"]
mod scan_unretract_comment;

#[path = "thin_gap_seam_embedding.rs"]
mod thin_gap_seam_embedding;

#[path = "fuzzy_allwalls_rng_order.rs"]
mod fuzzy_allwalls_rng_order;

#[path = "startup_extruder_temperatures.rs"]
mod startup_extruder_temperatures;

#[path = "arrange_final_centering.rs"]
mod arrange_final_centering;
#[path = "brim_seam_local_frame.rs"]
mod brim_seam_local_frame;
#[path = "gap_closing_lookup_order.rs"]
mod gap_closing_lookup_order;
