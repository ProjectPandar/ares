//! Native per-instance support dispatch precedes object islands (`GCode.cpp:5390`).

use super::{
    super::{SliceError, motion, object::ObjectLabels, timelapse},
    entry::EntryGeometry,
    entry_builder::EntryBuilder,
    group::default_perimeter_spacing_scaled,
    layer_end,
};
use crate::project_slice::{
    perimeters::classic::traversal::PreparedPostClassicTraversal,
    support_material::InstalledSupportLayer,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Position {
    BeforeObject,
    Standalone,
    AfterObject,
}

#[expect(
    clippy::too_many_arguments,
    reason = "support shares the layer chunk's live writer and labels"
)]
pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    layer: &mut InstalledSupportLayer,
    selected_role: crate::ExtrusionRole,
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    object_layer: Option<usize>,
    entry_builder: &mut EntryBuilder<'_>,
    chunk_slices: &std::rc::Rc<[crate::geometry::ExPolygon]>,
    chunk_perimeter_spacing: f64,
    labels: Option<&ObjectLabels>,
    emit_labels: bool,
    position: Position,
    is_group_end: bool,
    traditional_timelapse: bool,
    timelapse_context: timelapse::Context<'_>,
) -> Result<(), SliceError> {
    let geometry = if let Some(index) = object_layer {
        entry_builder.geometry(object_index, index, chunk_perimeter_spacing)
    } else {
        EntryGeometry {
            previous_curled: &[],
            top_surfaces: Vec::new(),
            lower_boundary: None,
            nearest_penalties: None,
            layer_slices: layer.slices.clone().into(),
            internal_surfaces: Vec::new(),
            chunk_slices: std::rc::Rc::clone(chunk_slices),
            chunk_perimeter_spacing,
        }
    };
    // GCode.cpp:7858,8088-8099 keeps m_layer on layer_to_print.layer() (the object
    // layer when present) during mixed-sublayer support emission, so
    // dynamic_cast<const SupportLayer*>(m_layer) is null at GCode.cpp:10805.
    let active_object_layer = state.mixed_sublayer.is_some() && object_layer.is_some();
    let mut motion_geometry = if let Some(index) = object_layer {
        geometry.view(timelapse_context, object_index, index, active_object_layer)
    } else {
        geometry.view_raft(timelapse_context)
    };
    if !active_object_layer {
        motion_geometry.internal_surfaces = &[];
        motion_geometry.avoid_crossing.top_surfaces = &[];
        let owner = &traversal.objects[object_index];
        let spacing = default_perimeter_spacing_scaled(traversal, object_index);
        let normal_support_below = state.options.reduce_crossing_wall.then(|| {
            // PrintObject.cpp:5547–5552 searches the owner's object layers at support Z + EPSILON.
            let index = owner
                .physical_layers()
                .partition_point(|object| object.print_z < layer.print_z + 1.0e-4);
            index
                .checked_sub(1)
                .and_then(|index| owner.slices(index))
                .unwrap_or_default()
        });
        motion_geometry.support_islands = Some(motion::LayerAreas {
            scaled_default_perimeter_spacing: Some(spacing),
            slices: &layer.slices,
            normal_support_below,
            islands: &layer.support_islands,
            tree_base: layer.tree_base_areas.as_deref(),
        });
        state.layer_index = layer.id;
        // Native `add_support_layer` stores the constant `slice_z = -1` on loaded
        // support layers (`PrintObject.cpp:1443-1446`, `Print.cpp:7055-7056`).
        let _support_slice_z = layer.slice_z;
        state.active_layer_print_z = layer.print_z;
        state.on_first_layer = layer.id == 0 && (layer.print_z - layer.height).abs() < 1e-4;
        state.object_layer_over_raft = false;
        state.avoid_boundary = None;
    }
    state.spiral_vase_layer = false;
    state.path_scratch.containment_cache.clear();
    if position != Position::AfterObject
        && let Some(labels) = labels
    {
        labels.queue_start(traversal, output, state, emit_labels)?;
    }
    let phase = motion::EmissionPhase {
        geometry: motion_geometry,
        reversal: state.reversal_scope(
            traversal,
            object_index,
            motion::SharedLayerId::Support(layer.id),
        ),
    };
    let saved_bands = state.belt_bands;
    state.belt_bands = super::boundary::belt::bands(traversal, object_index, layer.print_z);
    let emitted = motion::emit_support(
        output,
        (&mut layer.support_fills, selected_role),
        phase,
        state,
    );
    state.belt_bands = saved_bands;
    emitted?;
    if position != Position::BeforeObject {
        if let Some(labels) = labels {
            labels.queue_stop(output, state, emit_labels && state.mixed_sublayer.is_none());
        }
        if is_group_end {
            layer_end::emit(
                output,
                state,
                layer_end::LayerTimelapse {
                    timelapse_inserted: false,
                    traditional_timelapse,
                },
                timelapse_context,
            )?;
        }
    }
    Ok(())
}
