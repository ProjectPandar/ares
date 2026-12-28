//! Mixed-color sublayer instance emission (`GCode.cpp:8045-8122`): emit object
//! islands first, then shared support inside the same sublayer state.

use super::super::super::tool_transition;
use super::super::{
    super::{
        SliceError, motion, object::ObjectLabels, spiral_vase, timelapse,
        tool_ordering::mixed::Sublayer,
    },
    entry_builder::EntryBuilder,
    object_entry, support_entry, tool_buckets,
};
use crate::{
    ExtrusionRole,
    geometry::ExPolygon,
    project_slice::{
        island_print_order::{OrderedExtrusionLayer, visits::InstanceVisit},
        perimeters::classic::traversal::PreparedPostClassicTraversal,
        support_material::InstalledSupportLayer,
    },
};

pub(super) struct Context<'a, 'b> {
    pub(super) sublayer: Sublayer,
    pub(super) selects_tool: bool,
    pub(super) tool: usize,
    pub(super) body: &'a mut Option<OrderedExtrusionLayer>,
    pub(super) volume_passes: Option<&'a mut [tool_buckets::volume::Pass]>,
    pub(super) visit: &'a InstanceVisit,
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) object_index: usize,
    pub(super) object_layer: Option<usize>,
    pub(super) support_layer: Option<usize>,
    pub(super) support_role: Option<ExtrusionRole>,
    pub(super) support_layers: &'a mut [Vec<InstalledSupportLayer>],
    pub(super) labels: Option<&'a ObjectLabels>,
    pub(super) emit_labels: bool,
    pub(super) traditional_interlude: bool,
    pub(super) traditional_timelapse: bool,
    pub(super) timelapse_context: timelapse::Context<'a>,
    pub(super) is_group_end: bool,
    pub(super) entry_builder: &'a mut EntryBuilder<'b>,
    pub(super) chunk_slices: &'a std::rc::Rc<[ExPolygon]>,
    pub(super) chunk_perimeter_spacing: f64,
    pub(super) spiral: &'a spiral_vase::SpiralVaseFilter,
}

pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    ctx: Context<'_, '_>,
) -> Result<(), SliceError> {
    let Context {
        sublayer,
        selects_tool,
        tool,
        body,
        volume_passes,
        visit,
        traversal,
        object_index,
        object_layer,
        support_layer,
        support_role,
        support_layers,
        labels,
        emit_labels,
        traditional_interlude,
        traditional_timelapse,
        timelapse_context,
        is_group_end,
        entry_builder,
        chunk_slices,
        chunk_perimeter_spacing,
        spiral,
    } = ctx;
    let nominal_z = state.layer_z;
    state.mixed_sublayer = Some(sublayer);
    state.layer_z = sublayer.print_z;
    state.layer_change_travel_pending = true;
    if selects_tool && (!state.extruder_selected || state.extruders.active_id() != tool) {
        tool_transition::set_extruder(
            output,
            state,
            tool,
            tool_transition::Context {
                traversal,
                tool_ordering: Some(timelapse_context.tool_ordering),
                metadata: timelapse_context.metadata,
                first_layer_bounds: timelapse_context.first_layer_bounds,
                layer_num: timelapse_context.layer.index as i64,
                print_z: sublayer.print_z,
                max_z: timelapse_context.layer.max_z,
                temperature_override: None,
                defer_temp_wait: false,
                by_object: false,
            },
        )?;
    }
    let has_volume_passes = volume_passes.is_some();
    let has_object = object_layer.is_some() && body.is_some();
    let mut result = Ok(());
    if let (Some(layer_index), Some(layer)) = (object_layer, body.as_mut()) {
        result = object_entry::emit(
            output,
            state,
            object_entry::Input {
                layer,
                visit,
                volume_passes,
                spiral,
                entry_builder,
                traversal,
                object_index,
                layer_index,
                starts_after_support: false,
                has_trailing_support: support_role.is_some(),
                chunk_perimeter_spacing,
                labels,
                emit_labels,
                traditional_interlude,
                traditional_timelapse,
                timelapse_context,
                is_group_end,
            },
        );
    }
    if result.is_ok()
        && let Some(selected_role) = support_role
    {
        let support_index = support_layer.expect("support bucket retains layer");
        state.mixed_sublayer = Some(sublayer);
        state.layer_z = sublayer.print_z;
        if has_volume_passes {
            state.layer_change_travel_pending = true;
        }
        let position = if has_object {
            support_entry::Position::AfterObject
        } else {
            support_entry::Position::Standalone
        };
        result = support_entry::emit(
            output,
            state,
            &mut support_layers[object_index][support_index],
            selected_role,
            traversal,
            object_index,
            object_layer,
            entry_builder,
            chunk_slices,
            chunk_perimeter_spacing,
            labels,
            emit_labels,
            position,
            is_group_end,
            traditional_timelapse,
            timelapse_context,
        );
    } else if result.is_ok()
        && !has_object
        && let Some(labels) = labels
    {
        result = labels.queue_start(traversal, output, state, emit_labels);
        if result.is_ok() {
            labels.queue_stop(output, state, false);
        }
    }
    state.mixed_sublayer = None;
    state.layer_z = nominal_z;
    state.layer_change_travel_pending = true;
    result
}
