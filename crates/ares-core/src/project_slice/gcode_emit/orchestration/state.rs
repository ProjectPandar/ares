//! Initial `motion::EmitState` construction for `GCode::do_export`
//! (`GCode.cpp:2533-2534,3585`).

use super::super::*;
use crate::geometry::Point;
use crate::project_slice::island_print_order::PreparedPostIslandPrintOrder;
use crate::{GenerationMetadata, SliceError};

pub(super) struct EmitStateInputs<'a> {
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) prepared: &'a PreparedPostIslandPrintOrder,
    pub(super) schedule: &'a mut layers::Schedule,
    pub(super) metadata: GenerationMetadata,
    pub(super) seed: u32,
    pub(super) brim: &'a [Option<brim::BrimPlan>],
    pub(super) skirt: Option<&'a skirt::SkirtPlan>,
    pub(super) tower_corners: &'a [Point],
    pub(super) islands: &'a footprint::FirstLayerIslands,
    pub(super) observed_hull: Option<Vec<Point>>,
    pub(super) first_layer_bounds: Option<footprint::FirstLayerBounds>,
    pub(super) first_layer_center: Option<[f64; 2]>,
    pub(super) initial_filaments: machine::first_filaments::InitialFilaments,
    pub(super) sliced_layer_count: usize,
    pub(super) tail_layer_count: usize,
}

pub(super) fn build(inputs: EmitStateInputs<'_>) -> Result<motion::EmitState, SliceError> {
    let EmitStateInputs {
        traversal,
        prepared,
        schedule,
        metadata,
        seed,
        brim,
        skirt,
        tower_corners,
        islands,
        observed_hull,
        first_layer_bounds,
        first_layer_center,
        initial_filaments,
        sliced_layer_count,
        tail_layer_count,
    } = inputs;
    let non_support = initial_filaments.non_support();
    // GCode.cpp:3585: one stream per emission, seeded in the GCode constructor, so it
    // is available to file start (:4230-4231) before machine start (:4381) and is not
    // the fuzzy stream.
    let template_rng = std::rc::Rc::new(std::cell::RefCell::new(
        crate::slicer_context::Mt19937::new(seed),
    ));
    // `GCode.cpp:3646-3649,3676-3679`: sequential prints register the
    // pre-resolution `Print::extruders()` set, while by-layer prints use
    // the resolved `ToolOrdering::all_extruders()`.
    let registered_extruders = if traversal.resolved.views.full.process.print.print_sequence
        == crate::ProcessPrintSequence::ByObject
    {
        super::super::tool_ordering::print_extruders(traversal)
    } else {
        schedule.tool_ordering.all_extruders().to_vec()
    };
    let extruders = motion::ExtruderRegistry::new(
        registered_extruders,
        &traversal.resolved.views.runtime_gcode,
        traversal
            .resolved
            .views
            .full
            .project
            .print
            .nozzle_diameter
            .0
            .len(),
    );
    let writer_temperatures = machine::WriterTemperatures::new(traversal, extruders.ids());
    let layered_group = schedule.tool_ordering.layered_group.clone();
    let variant_placeholders = layered_group
        .as_ref()
        .map(|group| placeholders::VariantPlaceholders::new(traversal, group, non_support))
        .transpose()?;
    let travel_head = extruders.active_physical();
    let heads = motion::HeadSlots {
        process: motion::tool_selection::nozzle_config_index(
            traversal,
            layered_group.as_ref(),
            0,
            0,
        ),
        filament: motion::tool_selection::filament_config_index(
            traversal,
            layered_group.as_ref(),
            0,
            0,
        ),
        extruder: extruders.active_config_index(),
        live: travel_head,
        travel: travel_head,
    };
    let options = motion::MotionOptions::from_traversal(traversal, 0, heads);
    let small_area_flow = small_area::from_traversal(traversal)?;
    // `GCode.hpp:185-187`: origin starts at zero; real set_origin calls
    // accumulate the numeric generator cursor's local-frame translations.
    let origin = (0.0, 0.0);
    let extruder_offset = offset::extruder(traversal, initial_filaments.initial());
    let offset = (origin.0 - extruder_offset.0, origin.1 - extruder_offset.1);
    let extrusion_role_markers = options.extrusion_role_markers;
    let first_layer_hull = observed_hull.unwrap_or_else(|| {
        footprint::first_layer_convex_hull(traversal, skirt, brim, tower_corners, &islands.plate)
    });
    let in_head_wrap_detect_zone =
        placeholders::head_wrap_detect_zone(traversal, &first_layer_hull)?;
    let runtime = &traversal.resolved.views.runtime_gcode;
    let needed = !runtime.change_extrusion_role_gcode.0.is_empty()
        || !runtime.process_change_extrusion_role_gcode.0.is_empty()
        || runtime
            .filament_change_extrusion_role_gcode
            .0
            .iter()
            .any(|template| !template.is_empty());
    let role_change_config = needed
        .then(|| {
            placeholders::base_config(
                traversal,
                metadata,
                (
                    first_layer_bounds,
                    first_layer_center,
                    in_head_wrap_detect_zone,
                ),
                Some(&template_rng),
                (sliced_layer_count, writer_temperatures, non_support),
            )
        })
        .transpose()?;
    let initial_nozzle_id = initial_filaments.initial_nozzle_id();
    let initial_hotend = initial_filaments.initial_hotend();
    let mut state = motion::EmitState {
        belt: motion::BeltWriter::new(&traversal.resolved.views.full.printer.remaining),
        belt_fan_layers: motion::belt_fan_layers(traversal, initial_filaments.initial()),
        total_layer_count: tail_layer_count,
        // GCode.cpp:2533-2534 initializes the region state from defaults.
        current_seam_gap: traversal.resolved.views.full.process.region.seam_gap,
        current_support_speed: traversal
            .resolved
            .views
            .full
            .process
            .object
            .support_speed
            .clone(),
        current_brim_flow_ratio: traversal
            .resolved
            .views
            .full
            .process
            .object
            .brim_flow_ratio
            .0,
        template_rng: template_rng.clone(),
        template_context: template::ExportContext::new(traversal),
        writer_temperatures,
        first_layer_center,
        in_head_wrap_detect_zone,
        hold_chamber_temp_for_flat_print: chamber::hold_temperature(
            traversal,
            &prepared.support_layers,
            schedule,
            brim,
        )?,
        wipe_tower: schedule
            .tower
            .take()
            .map(|data| {
                let overlap =
                    super::tower::priming_overlaps(&data, traversal, prepared, schedule, skirt);
                wipe_tower::Integration::new(
                    data,
                    traversal,
                    schedule.tool_ordering.all_extruders(),
                    overlap,
                )
            })
            .transpose()?,
        auto_lift: motion::auto_lift::AutoLift::prepare(traversal)
            .map_err(|error| SliceError::InvalidInput(format!("auto lift geometry: {error:?}")))?,
        extruders,
        layered_group,
        installed_layer_heads: None,
        variant_placeholders,
        current_nozzle_id: initial_nozzle_id,
        current_hotend: initial_hotend,
        initial_filaments,
        offset,
        origin,
        xy_offset: motion::writer_xy_offset(traversal)?,
        extruder_offset,
        scale_factor: traversal.scale.factor(),
        travel_head,
        writer_first_layer: true,
        travel_feedrate: options.first_layer_travel_feedrate,
        extrusion_feedrate: 3600.0,
        options,
        small_area_flow,
        tags: tags::Tags::of(traversal),
        spiral_vase: traversal.resolved.views.full.process.print.spiral_mode.0,
        extrusion_role_markers,
        role_change_config,
        ..Default::default()
    };
    state.first_layer_hull_placeholder = motion::first_layer_hull_placeholder(
        &first_layer_hull,
        state.scale_factor,
        state.xy_offset,
    );
    state.apply_printable_area(&traversal.resolved.views.full)?;
    let exclusion_volumes =
        motion::exclusion::build_volumes(traversal, state.bed_printable_area.as_ref())?;
    state.exclusion_volumes = exclusion_volumes;
    Ok(state)
}

pub(super) fn apply_post_filters(
    mut output: Vec<u8>,
    (filtered_layers_start, fan_chunks): (usize, &fan_chunks::LayerChunks),
    fan_mover_handle: Option<&mut fan_mover::FanMover>,
    traversal: &PreparedPostClassicTraversal,
    state: &motion::EmitState,
) -> Vec<u8> {
    let run_adaptive_pa = !traversal.resolved.views.full.process.print.spiral_mode.0
        && adaptive_pa::any_enabled(&traversal.resolved.views.full, state.extruders.ids());
    match (fan_mover_handle, run_adaptive_pa) {
        (None, false) => {}
        (Some(mover), false) => {
            let mut rebuilt = Vec::with_capacity(output.len());
            rebuilt.extend_from_slice(&output[..fan_chunks.start]);
            fan_chunks.process_into(mover, &output, &mut rebuilt);
            rebuilt.extend_from_slice(&output[fan_chunks.end..]);
            output = rebuilt;
        }
        (None, true) => {
            let mut rebuilt = Vec::with_capacity(output.len());
            rebuilt.extend_from_slice(&output[..filtered_layers_start]);
            adaptive_pa::process_into(
                &output[filtered_layers_start..fan_chunks.end],
                traversal,
                state,
                &mut rebuilt,
            );
            rebuilt.extend_from_slice(&output[fan_chunks.end..]);
            output = rebuilt;
        }
        (Some(mover), true) => {
            let mut fan_layers = Vec::with_capacity(fan_chunks.end - filtered_layers_start);
            fan_layers.extend_from_slice(&output[filtered_layers_start..fan_chunks.start]);
            fan_chunks.process_into(mover, &output, &mut fan_layers);
            let mut rebuilt = Vec::with_capacity(output.len());
            rebuilt.extend_from_slice(&output[..filtered_layers_start]);
            adaptive_pa::process_into(&fan_layers, traversal, state, &mut rebuilt);
            rebuilt.extend_from_slice(&output[fan_chunks.end..]);
            output = rebuilt;
        }
    }
    output
}
