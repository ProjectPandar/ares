use super::Toggle;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue;

pub(super) fn run(t: &mut Toggle<'_>) {
    let extrusion_smoothing_reason = "Set the maximum volumetric extrusion rate slope above zero to use extrusion rate smoothing.";
    let have_volumetric_extrusion_rate_slope = t.float("max_volumetric_extrusion_rate_slope") > 0.0;
    let have_volumetric_extrusion_rate_slope_segment_length =
        t.float("max_volumetric_extrusion_rate_slope_segment_length") as f32;
    t.field(
        "enable_arc_fitting",
        !have_volumetric_extrusion_rate_slope && !t.is_belt_printer(),
        -1,
        "Arc fitting is unavailable for belt printers and when extrusion rate smoothing is enabled.",
    );
    t.line(
        "max_volumetric_extrusion_rate_slope_segment_length",
        have_volumetric_extrusion_rate_slope,
        -1,
        extrusion_smoothing_reason,
    );
    t.line(
        "extrusion_rate_smoothing_external_perimeter_only",
        have_volumetric_extrusion_rate_slope,
        -1,
        extrusion_smoothing_reason,
    );
    if have_volumetric_extrusion_rate_slope {
        t.set_if_changed(
            "enable_arc_fitting",
            "disabled",
            ConfigValue::Enum("disabled".to_owned()),
        );
    }
    if have_volumetric_extrusion_rate_slope_segment_length < 0.5 {
        t.set_if_changed(
            "max_volumetric_extrusion_rate_slope_segment_length",
            "1",
            ConfigValue::Float(1.0),
        );
    }

    let have_perimeters = t.have_perimeters();
    let wall_loops_reason = "Set wall loops above zero to use this setting.";
    for key in [
        "extra_perimeters_on_overhangs",
        "ensure_vertical_shell_thickness",
        "detect_thin_wall",
        "detect_overhang_wall",
        "seam_position",
        "staggered_inner_seams",
        "wall_sequence",
        "outer_wall_line_width",
    ] {
        t.field(key, have_perimeters, -1, wall_loops_reason);
    }
    let variant_index = t.variant_index();
    for key in [
        "inner_wall_speed",
        "outer_wall_speed",
        "small_perimeter_speed",
        "small_perimeter_threshold",
    ] {
        t.field(key, have_perimeters, variant_index, wall_loops_reason);
    }
}
