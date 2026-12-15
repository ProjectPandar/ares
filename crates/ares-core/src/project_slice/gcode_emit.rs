use crate::project_slice::{
    island_print_order::PreparedPostIslandPrintOrder,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
};
use crate::{GenerationMetadata, SliceError};

mod adaptive_pa;
mod archive;
mod brim;
mod chamber;
mod conflict;
mod emit_helpers;
use emit_helpers::{append_layer_end_timelapse, layer_boundary_slices_rc, trailing_gcode_xy};
mod cooling;
pub(crate) mod expression;
mod fan_chunks;
mod fan_mover;
mod file_start;
mod finish;
pub(super) mod footprint;
mod header;
mod hybrid;
mod klipper_acceleration;
mod layer_filaments;
mod layer_gcode;
mod layers;
pub(crate) mod lexer;
mod machine;
pub(in crate::project_slice) mod motion;
mod object;
mod object_mass;
mod offset;
pub(in crate::project_slice) mod placeholders;
mod preamble;
mod pressure_advance;
pub(crate) mod processor;
mod retained_output;
mod simplify_plugin;
pub use simplify_plugin::{
    SimplifiedArc, SimplifiedExtrusions, SimplifiedFit, SimplifiedLayer, SimplifiedPath,
};
mod skirt;
pub use skirt::{ObservedBrim, ObservedSkirtBrim, SkirtBrimGroup};
mod small_area;
mod spiral_vase;
mod tags;
mod temperature;
mod template;
mod template_failure;

mod timelapse;
mod timelapse_pos;
mod tool_ordering;
mod tool_transition;

mod orchestration;
mod orchestration_finish;
pub(super) use orchestration_finish::{FinalAnalysis, final_gcode_replacement};

pub(crate) mod value;
mod wipe_tower;
pub(super) use orchestration::emit_to_sink;
pub use wipe_tower::{
    ConventionalWipeTower, ObservedWipeTower, WipeTowerExtrusion, WipeTowerToolLayer,
    WipeTowerTransition,
};
pub(crate) use wipe_tower::{
    estimate as wipe_tower_estimate, sparse_layers_skipped as wipe_tower_sparse_layers_skipped,
};

pub(in crate::project_slice) use emit_helpers::format_processor_float;
