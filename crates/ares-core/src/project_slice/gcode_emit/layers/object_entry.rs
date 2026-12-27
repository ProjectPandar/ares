//! Object entry emission inside the per-chunk object loop — geometry
//! build, labels, `emit_layer`, layer-end timelapse, and the spiral-vase
//! layer accounting (`GCode.cpp:5380-5560`, `SpiralVase.cpp:137-187`).

use super::super::{
    SliceError, motion, object::ObjectLabels, spiral_vase, timelapse as timelapse_core,
};
use super::entry_builder::EntryBuilder;
use super::{layer_end, tool_buckets::volume};
use crate::project_slice::island_print_order::{OrderedExtrusionLayer, visits::InstanceVisit};
use crate::project_slice::perimeters::classic::traversal::types::PreparedPostClassicTraversal;

pub(super) fn prepare_spiral_layer(
    spiral: &mut spiral_vase::SpiralVaseFilter,
    traversal: &PreparedPostClassicTraversal,
    entries: &[super::schedule::LayerToPrint],
    objects: &[Vec<OrderedExtrusionLayer>],
) {
    spiral.begin_layer();
    if entries.len() != 1 || entries[0].support_layer.is_some() {
        return;
    }
    let Some(layer_index) = entries[0].object_layer else {
        return;
    };
    let object_index = entries[0].object_index;
    let physical_layer = &traversal.objects[object_index].physical_layers()[layer_index];
    let regions = traversal.objects[object_index].regions();
    spiral.prepare_body_layer(
        &objects[object_index][layer_index],
        physical_layer.id,
        true,
        regions,
    );
}

pub(super) struct Input<'a, 'b> {
    pub(super) layer: &'a mut OrderedExtrusionLayer,
    pub(super) visit: &'a InstanceVisit,
    pub(super) volume_passes: Option<&'a mut [volume::Pass]>,
    pub(super) spiral: &'a mut spiral_vase::SpiralVaseFilter,
    pub(super) entry_builder: &'a mut EntryBuilder<'b>,
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) object_index: usize,
    pub(super) layer_index: usize,
    pub(super) starts_after_support: bool,
    pub(super) has_trailing_support: bool,
    pub(super) chunk_perimeter_spacing: f64,
    pub(super) labels: Option<&'a ObjectLabels>,
    pub(super) emit_labels: bool,
    pub(super) traditional_interlude: bool,
    pub(super) traditional_timelapse: bool,
    pub(super) timelapse_context: timelapse_core::Context<'a>,
    pub(super) is_group_end: bool,
    pub(super) last_layer: bool,
    pub(super) layer_output_start: usize,
}

pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut motion::EmitState,
    input: Input<'_, '_>,
) -> Result<(), SliceError> {
    let Input {
        layer,
        visit,
        volume_passes,
        spiral,
        entry_builder,
        traversal,
        object_index,
        layer_index,
        starts_after_support,
        has_trailing_support,
        chunk_perimeter_spacing,
        labels,
        emit_labels,
        traditional_interlude,
        traditional_timelapse,
        timelapse_context,
        is_group_end,
        last_layer,
        layer_output_start,
    } = input;
    let physical_layer = &traversal.objects[object_index].physical_layers()[layer_index];
    let regions = traversal.objects[object_index].regions();
    let spiral_body_layer = spiral.body_layer();
    state.spiral_vase_layer = spiral_body_layer;
    let geometry = entry_builder.geometry(object_index, layer_index, chunk_perimeter_spacing);
    let motion_geometry = geometry.view(timelapse_context, object_index, layer_index, true);
    let entry_output_start = output.len();
    if !starts_after_support && let Some(labels) = labels {
        labels.queue_start(traversal, output, state, emit_labels)?;
    }
    let first_layer =
        physical_layer.id == 0 && (physical_layer.print_z - physical_layer.height).abs() < 0.0001;
    state.options.seam_position = traversal
        .print_object_config(object_index)
        .0
        .object
        .seam_position;
    let reversal = state.reversal_scope(
        traversal,
        object_index,
        motion::SharedLayerId::Object(layer_index),
    );
    let mut emit_pass = |layer: &mut OrderedExtrusionLayer, state: &mut motion::EmitState| {
        motion::emit_layer(
            output,
            (
                layer,
                visit,
                traversal.objects[object_index].slices(layer_index),
            ),
            (
                motion::EmissionPhase {
                    geometry: motion_geometry,
                    reversal,
                },
                first_layer,
                |region: usize, state: &mut motion::EmitState| {
                    let options = &regions[region].options;
                    // GCode.cpp:6136/6163 `m_config.apply(region.config())`:
                    // one region apply refreshes every region-scoped
                    // `MotionOptions` field before the phase emits.
                    state.apply_region(traversal, object_index, region, options);
                    (
                        options.sparse_infill_density.0,
                        options.is_infill_first.0,
                        super::super::small_area::Gate {
                            enabled: options.small_area_infill_flow_compensation.0,
                            bottom: options.bottom_surface_pattern,
                            internal: options.internal_solid_infill_pattern,
                            top: options.top_surface_pattern,
                        },
                    )
                },
            ),
            state,
            |output, state| {
                timelapse_core::append_traditional(
                    traditional_interlude,
                    output,
                    state,
                    timelapse_context,
                )
            },
        )
    };
    let timelapse_inserted = if let Some(passes) = volume_passes {
        let mut inserted = false;
        for pass in passes {
            state.mixed_sublayer = Some(pass.sublayer);
            state.layer_z = pass.sublayer.print_z;
            state.layer_change_travel_pending = true;
            inserted |= emit_pass(&mut pass.body, state)?;
        }
        inserted
    } else {
        emit_pass(layer, state)?
    };
    if !has_trailing_support {
        if let Some(labels) = labels {
            labels.queue_stop(output, state, emit_labels && state.mixed_sublayer.is_none());
        }
        if is_group_end {
            layer_end::emit(
                output,
                state,
                layer_end::LayerTimelapse {
                    timelapse_inserted,
                    traditional_timelapse,
                },
                timelapse_context,
            )?;
        }
    }
    state.feedrate.check(traversal)?;
    spiral.process_layer(
        output,
        spiral_vase::Layer {
            // The upstream filter consumes the FULL layer chunk
            // (change_layer header + Z move + content): the header
            // lines duplicate into the transition_out layer and the
            // chunk's Z-only move is the one rewritten to base_z
            // (`SpiralVase.cpp:137-141`, `:184-187`).
            start: if spiral.covers_chunk() {
                layer_output_start
            } else {
                entry_output_start
            },
            enabled: spiral_body_layer && !spiral.toolchange_disabled(),
            // `GCode.cpp:5196-5198` (and `:5292-5294`) compares the
            // LayerResult object layer id from `process_layer`
            // (`GCode.cpp:6638`) with `layers_to_print.size() - 1`.
            // It is intentionally not the final merged print chunk.
            final_layer: last_layer,
        },
    );
    Ok(())
}
