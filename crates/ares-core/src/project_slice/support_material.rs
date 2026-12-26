//! Ordinary support rewrite of `Support/SupportMaterial.cpp`.
//! Geometry and toolpath generation; G-code integration remains open.

use super::belt::floor_context::BeltFloorContext;
pub(super) use extrusion_path::{SupportExtrusionEntity, SupportExtrusionPath};
pub(super) use install_layers::InstalledSupportLayer;
pub(super) use necessity::check as check_necessity;
pub(in crate::project_slice) use pattern::SupportPattern;
pub(super) use plugin::observe;
pub use plugin::{InstalledSupport, SupportLayerView, SupportPath};
pub(super) use project::generate;
pub(super) use style::resolve as resolve_style;

mod adhesion;
mod base_layers;
mod bottom_contacts;
mod bottom_projection;
mod bridging_perimeters;
mod contact_layer;
mod contact_placement;
mod contact_polygons;
mod detect_contacts;
pub(super) mod exclusion_volumes;
mod extruded_layer;
mod extrusion_path;
mod facet_projection;
mod first_layer;
mod grid_generation;
mod install_layers;
mod interface_counts;
mod interface_grid;
mod interface_loops;
mod intermediate_heights;
mod ironing;
mod layer_index;
mod layer_input;
mod necessity;
mod overhang_clusters;
pub(in crate::project_slice) mod overhangs;
mod overlap_modulation;
mod pattern;
mod plugin;
mod project;
mod remove_bridges;
mod sharp_tail_propagation;
mod style;
mod support_projection;
mod toolpath_cache;
mod toolpath_parameters;
mod toolpaths;
mod top_contacts;
mod tree;
mod trim_object;
mod trim_top_contacts;

// PrintObjectSlice.cpp:1034–1041 shifts the floor with the global layer Z.
fn global_belt_floor(
    plan: &super::layers::PlannedPrintObject,
    printer: &crate::options::PrinterRemainingOptions,
) -> Option<BeltFloorContext> {
    plan.belt_slice
        .and_then(|slice| slice.floor)
        .map(|floor| BeltFloorContext::new(floor, printer.belt_support_floor_offset.0))
}

/// `SupportCommon.cpp:2195–2198` maps each tilt angle to the other axis's slope.
fn build_plate_tilt_slope(printer: &crate::options::PrinterRemainingOptions) -> [f64; 2] {
    [printer.build_plate_tilt_y.0, printer.build_plate_tilt_x.0]
        .map(|tilt| (std::f64::consts::PI * tilt.clamp(-89.0, 89.0) / 180.0).tan())
}
