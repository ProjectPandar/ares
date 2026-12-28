use super::Toggle;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue;

mod patterns;

use patterns::{
    adaptive_pattern, centered_fill, centered_pattern, multiline_pattern, separable_pattern,
    smoothable_pattern,
};

pub(super) fn run(t: &mut Toggle<'_>) {
    let have_infill = t.have_infill();
    for key in [
        "sparse_infill_pattern",
        "infill_combination",
        "fill_multiline",
        "infill_direction",
        "infill_complete_top",
        "minimum_sparse_infill_area",
        "sparse_infill_filament_id",
        "infill_shift_step",
        "sparse_infill_rotate_template",
        "symmetric_infill_y_axis",
    ] {
        t.line(
            key,
            have_infill,
            -1,
            "This setting is hidden because sparse infill density is zero.",
        );
    }

    let have_infill_anchor = have_infill
        && !t.enum_is("sparse_infill_pattern", "concentric")
        && !t.enum_is("sparse_infill_pattern", "spiralinset");
    let infill_anchor_reason = "Infill anchors require nonzero sparse infill density and a pattern other than Concentric or Spiral Inset.";
    t.line(
        "infill_anchor",
        have_infill_anchor,
        -1,
        infill_anchor_reason,
    );
    t.line(
        "infill_anchor_max",
        have_infill_anchor,
        -1,
        infill_anchor_reason,
    );

    let have_combined_infill = t.boolean("infill_combination") && have_infill;
    t.line(
        "infill_combination_max_layer_height",
        have_combined_infill,
        -1,
        "Enable infill combination and use nonzero sparse infill density to show this setting.",
    );

    let have_multiline = multiline_pattern(t);
    let density = t.float("sparse_infill_density");
    let have_adaptive_infill_pattern = have_infill && density < 100.0 && adaptive_pattern(t);
    t.line(
        "adaptive_infill_mode",
        have_adaptive_infill_pattern,
        -1,
        "Select Gyroid, TPMS-D or TPMS-FK infill with sparse infill density greater than zero and less than 100%.",
    );
    let have_adaptive_infill =
        have_adaptive_infill_pattern && !t.enum_is("adaptive_infill_mode", "disabled");
    let adaptive_density_reason = "Enable adaptive density for Gyroid, TPMS-D or TPMS-FK infill with sparse infill density greater than zero and less than 100%.";
    t.line(
        "adaptive_infill_interior_density",
        have_adaptive_infill,
        -1,
        adaptive_density_reason,
    );
    t.line(
        "adaptive_infill_gradient",
        have_adaptive_infill,
        -1,
        adaptive_density_reason,
    );
    t.line(
        "gyroid_optimized",
        have_infill && t.enum_is("sparse_infill_pattern", "gyroid") && !have_adaptive_infill,
        -1,
        "Select Gyroid infill with nonzero sparse infill density and disable adaptive density to use this setting.",
    );

    if have_infill {
        t.field(
            "fill_multiline",
            have_multiline,
            -1,
            "The selected sparse infill pattern does not support multiline infill.",
        );
        if !have_multiline {
            t.set_if_changed("fill_multiline", "1", ConfigValue::Int(1));
        }
        let infill_anchor = !t.enum_is("sparse_infill_pattern", "line");
        t.field(
            "infill_anchor_max",
            infill_anchor,
            -1,
            "The Line infill pattern does not support infill anchors.",
        );
        let has_infill_anchors = infill_anchor && t.float("infill_anchor_max") > 0.0;
        t.field(
            "infill_anchor",
            has_infill_anchors,
            -1,
            "Select an infill pattern other than Line and set the maximum infill anchor length above zero.",
        );
    }

    let is_cross_zag = t.enum_is("sparse_infill_pattern", "crosszag");
    let is_locked_zig = t.enum_is("sparse_infill_pattern", "lockedzag");
    t.line(
        "infill_shift_step",
        is_cross_zag || is_locked_zig,
        -1,
        "Select the Cross Zag or Locked Zag sparse infill pattern to use this setting.",
    );
    for key in [
        "skeleton_infill_density",
        "skin_infill_density",
        "infill_lock_depth",
        "skin_infill_depth",
        "skin_infill_line_width",
        "skeleton_infill_line_width",
    ] {
        t.line(
            key,
            is_locked_zig,
            -1,
            "Select the Locked Zag sparse infill pattern to use this setting.",
        );
    }
    let is_zig_zag = t.enum_is("sparse_infill_pattern", "zigzag");
    t.line(
        "symmetric_infill_y_axis",
        is_zig_zag || is_cross_zag || is_locked_zig,
        -1,
        "Select the Zig Zag, Cross Zag or Locked Zag sparse infill pattern to use this setting.",
    );
    let is_3d_honeycomb = t.enum_is("sparse_infill_pattern", "3dhoneycomb");
    t.line(
        "infill_complete_top",
        have_infill && is_3d_honeycomb,
        -1,
        "Select 3D Honeycomb infill with nonzero sparse infill density to use this setting.",
    );

    let has_spiral_vase = t.has_spiral_vase();
    let spiral_mode_reason = "Enable spiral vase mode to use this setting.";
    t.line(
        "spiral_mode_smooth",
        has_spiral_vase,
        -1,
        spiral_mode_reason,
    );
    t.line(
        "spiral_mode_max_xy_smoothing",
        has_spiral_vase && t.boolean("spiral_mode_smooth"),
        -1,
        "Enable spiral vase mode and spiral smoothing to use this setting.",
    );
    t.line(
        "spiral_starting_flow_ratio",
        has_spiral_vase,
        -1,
        spiral_mode_reason,
    );
    t.line(
        "spiral_finishing_flow_ratio",
        has_spiral_vase,
        -1,
        spiral_mode_reason,
    );
    let has_top_shell_layers =
        t.int("top_shell_layers") > 0 || (has_spiral_vase && t.int("bottom_shell_layers") > 1);
    let top_shell_layers_reason = "This setting requires top shell layers, or more than one bottom shell layer in spiral vase mode.";
    let has_top_shell = has_top_shell_layers && t.float("top_surface_density") > 0.0;
    let top_shell_reason = "This setting requires a top shell with nonzero top surface density.";
    let has_bottom_shell = t.int("bottom_shell_layers") > 0;
    let bottom_shell_reason = "Set bottom shell layers above zero to use this setting.";
    t.line(
        "sparse_infill_smooth_factor",
        have_infill && smoothable_pattern(t, t.int("fill_multiline")),
        -1,
        "Use nonzero sparse infill density and an infill pattern and multiline setting that support infill smoothing.",
    );
    t.field("top_surface_pattern", has_top_shell, -1, top_shell_reason);
    t.field(
        "bottom_surface_pattern",
        has_bottom_shell,
        -1,
        bottom_shell_reason,
    );
    t.field(
        "top_surface_density",
        has_top_shell_layers,
        -1,
        top_shell_layers_reason,
    );
    t.field(
        "bottom_surface_density",
        has_bottom_shell,
        -1,
        bottom_shell_reason,
    );
    t.field("top_layer_direction", has_top_shell, -1, top_shell_reason);
    t.field(
        "bottom_layer_direction",
        has_bottom_shell,
        -1,
        bottom_shell_reason,
    );
    t.line("top_surface_expansion", has_top_shell, -1, top_shell_reason);
    t.line(
        "top_surface_expansion_margin",
        has_top_shell,
        -1,
        top_shell_reason,
    );
    let has_top_surface_expansion = t.float("top_surface_expansion") > 0.0;
    let top_surface_expansion_reason = "Set top surface expansion above zero to use this setting.";
    t.field(
        "top_surface_expansion_margin",
        has_top_surface_expansion,
        -1,
        top_surface_expansion_reason,
    );
    t.line(
        "top_surface_expansion_direction",
        has_top_shell,
        -1,
        top_shell_reason,
    );
    t.field(
        "top_surface_expansion_direction",
        has_top_surface_expansion,
        -1,
        top_surface_expansion_reason,
    );

    let is_top_centered = centered_pattern(t, "top_surface_pattern");
    let is_bottom_centered = centered_pattern(t, "bottom_surface_pattern");
    let has_centered_surface =
        (has_top_shell && is_top_centered) || (has_bottom_shell && is_bottom_centered);
    t.line(
        "center_of_surface_pattern",
        has_centered_surface,
        -1,
        "Use a top or bottom shell with the Archimedean Chords or Octagram Spiral surface pattern.",
    );
    t.line(
        "separated_infills",
        separable_pattern(t),
        -1,
        "The selected sparse infill pattern does not support separated infills.",
    );
    t.line(
        "top_surface_fill_order",
        has_top_shell && centered_fill(t, "top_surface_pattern"),
        -1,
        "Use a top shell with nonzero surface density and the Concentric, Spiral Inset, Archimedean Chords or Octagram Spiral surface pattern.",
    );
    t.line(
        "bottom_surface_fill_order",
        has_bottom_shell && centered_fill(t, "bottom_surface_pattern"),
        -1,
        "Use bottom shell layers and the Concentric, Spiral Inset, Archimedean Chords or Octagram Spiral surface pattern.",
    );

    let infill_or_shell_reason =
        "Use nonzero sparse infill density or top or bottom shell layers to edit this setting.";
    let has_infill_or_shell = have_infill || has_top_shell_layers || has_bottom_shell;
    for key in [
        "infill_direction",
        "sparse_infill_line_width",
        "gap_fill_target",
        "filter_out_gap_fill",
        "infill_wall_overlap",
        "bridge_angle",
        "internal_bridge_angle",
        "relative_bridge_angle",
        "solid_infill_direction",
        "solid_infill_rotate_template",
        "internal_solid_infill_pattern",
        "internal_solid_filament_id",
        "top_surface_filament_id",
        "bottom_surface_filament_id",
    ] {
        t.field(key, has_infill_or_shell, -1, infill_or_shell_reason);
    }
    let variant_index = t.variant_index();
    for key in [
        "sparse_infill_speed",
        "bridge_speed",
        "internal_bridge_speed",
    ] {
        t.field(
            key,
            has_infill_or_shell,
            variant_index,
            infill_or_shell_reason,
        );
    }

    t.field(
        "top_shell_thickness",
        !has_spiral_vase && has_top_shell_layers,
        -1,
        "Disable spiral vase mode and set top shell layers above zero to edit top shell thickness.",
    );
    t.field(
        "bottom_shell_thickness",
        !has_spiral_vase && has_bottom_shell,
        -1,
        "Disable spiral vase mode and set bottom shell layers above zero to edit bottom shell thickness.",
    );
    t.field(
        "gap_infill_speed",
        t.have_perimeters(),
        variant_index,
        "Set wall loops above zero to use this setting.",
    );
    t.field(
        "top_surface_line_width",
        has_top_shell,
        -1,
        top_shell_reason,
    );
    t.field(
        "top_surface_speed",
        has_top_shell,
        variant_index,
        top_shell_reason,
    );
}
