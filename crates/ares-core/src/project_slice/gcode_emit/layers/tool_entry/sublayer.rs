//! Mixed-color sublayer instance emission (`GCode.cpp:8045-8122`): emit object
//! islands first, then shared support inside the same sublayer state.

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
    pub(super) last_layer: bool,
    pub(super) entry_builder: &'a mut EntryBuilder<'b>,
    pub(super) chunk_slices: &'a std::rc::Rc<[ExPolygon]>,
    pub(super) chunk_perimeter_spacing: f64,
    pub(super) spiral: &'a mut spiral_vase::SpiralVaseFilter,
    pub(super) layer_z: f64,
    pub(super) layer_height: f64,
    pub(super) layer_output_start: usize,
}

pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    ctx: Context<'_, '_>,
) -> Result<(), SliceError> {
    let Context {
        sublayer,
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
        last_layer,
        entry_builder,
        chunk_slices,
        chunk_perimeter_spacing,
        spiral,
        layer_z,
        layer_height,
        layer_output_start,
    } = ctx;
    let nominal_z = state.layer_z;
    state.mixed_sublayer = Some(sublayer);
    state.layer_z = sublayer.print_z;
    state.layer_change_travel_pending = true;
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
                layer_z,
                layer_height,
                is_group_end,
                last_layer,
                layer_output_start,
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
        labels.queue_start(output, state, emit_labels);
        labels.queue_stop(output, state, false);
    }
    state.mixed_sublayer = None;
    state.layer_z = nominal_z;
    state.layer_change_travel_pending = true;
    result
}
