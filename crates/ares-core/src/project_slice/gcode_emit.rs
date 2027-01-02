use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::{GenerationMetadata, SliceError};

pub(crate) mod adaptive_pa;
mod archive;
mod brim;
mod calibration;
mod calibration_pa_line;
pub(in crate::project_slice) use brim::{first_layer_groups, first_layer_groups_for_volumes};
mod chamber;
mod close_fan;
mod conflict;
mod emit_helpers;
use emit_helpers::{append_layer_end_timelapse, layer_boundary_slices_rc, trailing_gcode_xy};
pub(crate) mod cooling;
pub(crate) mod expression;
mod fan;
mod fan_mover;
mod file_start;
mod filename;
mod finish;
pub(super) mod footprint;
pub(crate) use footprint::instance_name;
mod header;
mod hybrid;
pub(crate) mod klipper_acceleration;
mod layer_filaments;
mod layer_gcode;
mod layers;
pub(crate) mod lexer;
mod machine;
pub(crate) mod motion;
mod nil_admission;
mod object;
mod object_mass;
mod offset;
mod pipeline;
pub(in crate::project_slice) mod placeholders;
mod preamble;
pub(crate) mod pressure_advance;
pub(crate) mod processor;
mod progress;
mod retained_output;
mod simplify_plugin;
pub use simplify_plugin::{
    SimplifiedArc, SimplifiedExtrusions, SimplifiedFit, SimplifiedLayer, SimplifiedPath,
};
mod skirt;
pub use skirt::{ObservedBrim, ObservedSkirtBrim, SkirtBrimGroup};
mod small_area;
mod spiral_vase;
pub(crate) mod tags;
mod temperature;
mod template;
mod template_failure;

mod timelapse;
mod timelapse_pos;
mod tool_ordering;
mod tool_transition;

mod orchestration;
mod orchestration_finish;

/// `Plater::export_gcode_3mf`'s filename (`Plater.cpp:19696`): the finished
/// G-code name with `.gcode.3mf` replacing its extension.
pub fn sliced_export_filename(gcode_filename: &str) -> String {
    filename::sliced_name(gcode_filename)
}
pub(super) use orchestration_finish::{FinalAnalysis, final_gcode_replacement};

pub(crate) mod value;
pub(crate) mod wipe_tower;
pub(super) use orchestration::emit_to_sink;
pub use wipe_tower::{
    ConventionalWipeTower, ObservedWipeTower, WipeTowerExtrusion, WipeTowerToolLayer,
    WipeTowerTransition,
};
pub(crate) use wipe_tower::{
    estimate as wipe_tower_estimate, sparse_layers_skipped as wipe_tower_sparse_layers_skipped,
};

pub(in crate::project_slice) use emit_helpers::{format_processor_float, push_processor_float};

pub(crate) fn wrap_custom_gcode_for_fan_mover(
    full: &crate::options::ProjectSettings,
    gcode: String,
) -> String {
    let config = &full.printer.gcode;
    if config.fan_speedup_time.0 == 0.0 && config.fan_kickstart.0 <= 0.0 {
        return gcode;
    }
    let mut wrapped = String::with_capacity(gcode.len() + 51);
    wrapped.push_str(";_FAN_MOVER_SKIP_START\n");
    wrapped.push_str(&gcode);
    wrapped.push_str(";_FAN_MOVER_SKIP_END\n");
    wrapped
}

fn slicing_error_with(
    traversal: &PreparedPostClassicTraversal,
    message: String,
    export_started: bool,
) -> SliceError {
    let process = &traversal.resolved.views.full.process;
    SliceError::Slicing {
        message,
        plate_index: traversal.project.first_plate_id(),
        layer_height: f64::from(process.object.layer_height.0 as f32),
        wall_loops: process.region.wall_loops.0,
        sparse_infill_density: f64::from(process.region.sparse_infill_density.0 as f32),
        export_started,
    }
}

fn slicing_error(traversal: &PreparedPostClassicTraversal, message: String) -> SliceError {
    slicing_error_with(traversal, message, true)
}

fn empty_print_error(traversal: &PreparedPostClassicTraversal) -> SliceError {
    slicing_error_with(
        traversal,
        "The print is empty. The model is not printable with current print settings.".to_owned(),
        false,
    )
}
