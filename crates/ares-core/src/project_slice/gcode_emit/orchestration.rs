mod export_config;
mod state;
mod tower;
use super::*;
use crate::project_slice::island_print_order::PreparedPostIslandPrintOrder;
use crate::project_slice::{ArchiveSource, SlicedPlate};
use crate::{
    GCodeSink, GenerationMetadata, PrintWarning, SliceError, SlicingNotificationType,
    StreamedGCode, WarningLevel,
};

pub(in crate::project_slice) fn emit_to_sink(
    prepared: &mut PreparedPostIslandPrintOrder,
    (metadata, record_moves): (GenerationMetadata, bool),
    (context, sink): (&mut crate::SlicerContext, &mut dyn GCodeSink),
    warnings: &mut Vec<crate::PrintWarning>,
    (archive, mut sliced_plate): (Option<ArchiveSource>, Option<&mut SlicedPlate>),
) -> Result<StreamedGCode, SliceError> {
    let record_moves = record_moves || context.export_statistics;
    let traversal = &prepared
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    super::nil_admission::check(traversal)?;
    let instances = layers::instances::collect(traversal);
    let farthest_object_targets =
        layers::farthest::ObjectTargets::capture(traversal, &prepared.objects, &instances);
    // `Print.cpp:3540-3550` detects auto-lift overhangs per object (`PrintObject.cpp:940`; Ares runs
    // the detection in `AutoLift::prepare`), then makes the skirt and brim (`Print.cpp:3638`).
    for _ in &prepared.objects {
        context.set_status(71, format_args!("Detect overhangs for auto-lift"), 0);
    }
    context.set_status(70, format_args!("Generating skirt & brim"), 0);
    let mut schedule = layers::build_schedule(prepared, instances, context)?;
    crate::project_slice::slicedata::snapshot(prepared, &mut sliced_plate, context)?;
    warnings.append(&mut schedule.warnings);
    prepared
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .resolve_grouped_wall_flows()?;
    // `GCode.cpp:4498` places the seams after filament grouping.
    let precise_seam_warning =
        crate::project_slice::seam_placement::apply(prepared, context.cancel_ref())?;
    let traversal = &prepared
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    wipe_tower::observe(&schedule, &traversal.resolved.views.full, context)?;
    let tower_exclusions = schedule.tower.as_ref().map_or_else(Vec::new, |tower| {
        tower.brim_exclusions(wipe_tower::plate_position(traversal), traversal.scale)
    });
    let brim::GeneratedBrims {
        plans: brim,
        owner_area_bounds,
    } = brim::BrimPlan::generate_all(
        traversal,
        &prepared.support_layers,
        &tower_exclusions,
        &schedule,
        |index| &prepared.objects[index][0].tool_regions,
    )?;
    let islands =
        footprint::FirstLayerIslands::collect(traversal, &prepared.support_layers, &schedule)?;
    let tower_corners = schedule.tower.as_ref().map_or_else(Vec::new, |tower| {
        let [x, y] = wipe_tower::plate_position(traversal);
        let origin = traversal.project.plate_origin();
        tower.first_layer_corners(
            &traversal.resolved.views.full,
            traversal.scale,
            [x + origin.0, y + origin.1],
        )
    });
    let archive_facts = archive
        .map(|source| {
            archive::facts(
                traversal,
                &schedule,
                &brim,
                &islands.support_spacing,
                (source, &tower_corners),
            )
        })
        .transpose()?;
    let skirt =
        skirt::SkirtPlan::generate(traversal, &prepared.support_layers, &brim, &tower_corners)?;
    let first_layer_center = footprint::first_layer_object_center(
        traversal,
        &schedule,
        &owner_area_bounds,
        &islands.support_spacing,
    );
    let observed_hull = skirt::observe(
        traversal,
        skirt.as_ref(),
        &brim,
        || {
            footprint::first_layer_convex_hull(
                traversal,
                skirt.as_ref(),
                &brim,
                &tower_corners,
                &islands.plate,
            )
        },
        context,
    )?;
    // `PrintObject.cpp:1061,1079,1097`: three per object; walls and infill ran in `path_simplification`.
    for _ in 0..3 * prepared.objects.len() {
        context.set_status(75, format_args!("Optimizing toolpath"), 0);
    }
    let process = &traversal.resolved.views.full.process;
    crate::project_slice::path_simplification::simplify_support_layers(
        &mut prepared.support_layers,
        traversal.scale,
        process.print.resolution.0,
        process.gcode.enable_arc_fitting == crate::ArcFittingMode::Enabled
            && !process.print.spiral_mode.0,
    );
    simplify_plugin::observe(traversal, prepared, context)?;
    let mut path_conflict = conflict::check_print(
        traversal,
        &prepared.objects,
        &prepared.support_layers,
        &schedule,
        context,
    )?;
    context.prepend_pending_export_warnings(warnings);
    if let Some(sliced_plate) = sliced_plate {
        sliced_plate.warnings.clone_from(warnings);
    }
    context.check_export_warnings(warnings)?;
    context.set_status(80, format_args!("Generating G-code"), 0);
    if let Some(message) = precise_seam_warning {
        context.record_export_warning(PrintWarning {
            level: WarningLevel::NonCritical,
            message_type: SlicingNotificationType::SlicingPreciseSeamWarning,
            message,
            link: None,
        });
    }
    let sliced_layer_count = schedule.layer_count();
    // `m_layer_count` is mode-dependent (`GCode.cpp:2487-2528`): the
    // sequential by-object branch accumulates each object's layer count
    // per instance (:2505), the by-layer branch counts merged print-z
    // across all objects once (:2522). The compatible tail (:3542) and
    // the `total_layer_count` placeholder (:2890) both print it.
    let by_object = traversal.resolved.views.full.process.print.print_sequence
        == crate::ProcessPrintSequence::ByObject;
    let tail_layer_count = if by_object {
        let belt = traversal
            .resolved
            .views
            .full
            .printer
            .remaining
            .belt_printer
            .0;
        let sequential_count = schedule.m73_layer_count();
        if belt {
            sequential_count
        } else {
            sequential_count.max(sliced_layer_count)
        }
    } else {
        sliced_layer_count
    };
    let first_layer_hull = observed_hull.unwrap_or_else(|| {
        footprint::first_layer_convex_hull(
            traversal,
            skirt.as_ref(),
            &brim,
            &tower_corners,
            &islands.plate,
        )
    });
    let first_layer_bounds = footprint::first_layer_bounds(&first_layer_hull, traversal.scale);
    let initial_filaments = machine::first_filaments::resolve(traversal, &schedule)?;
    let nozzle_groups = std::mem::take(&mut schedule.tool_ordering.nozzle_groups);
    let compat_temperatures = initial_filaments.compat_temperatures(traversal);
    let export_config = export_config::build(
        traversal,
        (archive, archive_facts.as_ref()),
        compat_temperatures,
    )?;
    export_config::validate_refusal_before_start(traversal, export_config.is_some())?;
    let mut state = state::build(state::EmitStateInputs {
        traversal,
        prepared,
        schedule: &mut schedule,
        metadata,
        seed: context.seed(),
        cancel: context.cancel_ref(),
        brim: &brim,
        skirt: skirt.as_ref(),
        first_layer_hull,
        first_layer_bounds,
        first_layer_center,
        initial_filaments,
        sliced_layer_count,
        tail_layer_count,
    })?;
    let mut saved_diagnostics = std::mem::take(&mut schedule.tool_ordering.saved_diagnostics);
    state.auto_lift.observe(traversal, context)?;
    let output_capacity = sliced_layer_count
        .saturating_mul(24_576)
        .clamp(4096, 64 << 20);
    let mut startup = Vec::with_capacity(8192);
    let start = file_start::FileStart {
        traversal,
        metadata,
        first_layer_bounds,
        layer_count: sliced_layer_count,
    };
    if let Some((input_file, name)) = context.gcode_filename {
        name.replace(Some(filename::render(&start, &state, input_file)));
    }
    let mode_gcode = file_start::append(&mut startup, start, &mut state)?;
    let tags = preamble::append(
        &mut startup,
        traversal,
        &schedule,
        export_config.as_deref(),
        context,
    )?;
    startup.extend_from_slice(b"; EXECUTABLE_BLOCK_START\n");
    object::append_definitions(&mut startup, traversal, state.xy_offset);
    machine::append_first_line_m73(&mut startup);
    // Writer registration precedes machine-start and its output-variable
    // refresh/write-back (`GCode.cpp:2791,2829,3118`). No extruder is selected yet.
    machine::append_limits(
        &mut startup,
        traversal,
        state.initial_filaments.initial(),
        state.extruders.ids(),
    )?;
    let hybrid = hybrid::HybridLookups::new(traversal, context.gcode_diagnostic);
    let bed_cache = machine::append_start(
        &mut startup,
        &mut state,
        traversal,
        metadata,
        (first_layer_bounds, &mode_gcode),
    )?;
    // GCode.cpp:4715,4744 collects layers again in the export print step. Use
    // the retained schedule warnings without re-running geometry or adding report entries.
    let mut previous = None;
    for warning in warnings
        .iter()
        .filter(|warning| warning.message_type == SlicingNotificationType::EmptyGcodeLayers)
    {
        if previous != Some(warning) {
            context.report_print_warning(warning);
            previous = Some(warning);
        }
    }
    let filtered_layers_start = startup.len();
    let used_filaments = schedule.slice_used_filaments.clone();
    let run_adaptive_pa = state::uses_adaptive_pa(traversal);
    let cooling = cooling::CoolingState::from_traversal(traversal, &state, hybrid);
    let fan_mover = layers::fan_mover_gate(traversal);
    let nozzle_counts = tool_ordering::nozzle_count(traversal);
    let layered_group = state.layered_group.clone();
    let (limits, processor_config) = super::orchestration_finish::build_processor_config(
        (
            state.tags.is_bbl(),
            state.extruders.ids().to_vec(),
            layered_group.as_ref(),
        ),
        traversal,
        &nozzle_groups,
        &nozzle_counts,
        record_moves,
    )?;
    let full = &traversal.resolved.views.full;
    let load_time = full.printer.gcode.machine_load_filament_time.0;
    let inline_only = context.gcode_diagnostic.is_some();
    let stream_processor =
        (!run_adaptive_pa && !inline_only).then_some((&processor_config, load_time));
    let (
        tower_statistics,
        pipeline::PipelineOutput {
            mut output,
            fan_end,
            hybrid,
            precomputed,
        },
    ) = pipeline::run(
        pipeline::PipelineConfig {
            cooling,
            fan_mover,
            output_capacity,
            processor: stream_processor,
            inline_only,
        },
        |pipe| {
            let max_layer_z = layers::append(
                layers::PreparedBuffers {
                    objects: &mut prepared.objects,
                    support_layers: &mut prepared.support_layers,
                    top_surfaces: &prepared.top_surfaces,
                    curled_lines: &prepared.curled_lines,
                    nearest_seam_plans: &prepared.nearest_seam_plans,
                    island_predecessor: &prepared.predecessor,
                    traversal,
                },
                (startup, pipe),
                &mut state,
                layers::Context {
                    metadata,
                    first_layer_bounds,
                    bed_cache,
                    brim: &brim,
                    skirt: &skirt,
                    schedule,
                    farthest_object_targets: farthest_object_targets.as_ref(),
                },
                context,
            )?;
            export_config::validate_refusal_after_layers(
                traversal,
                export_config.is_some(),
                state.failed_templates.is_empty(),
            )?;
            prepared.objects.clear();
            prepared.support_layers.clear();
            let (tail, tower_statistics) = super::orchestration_finish::emit_tail(
                &mut state,
                super::orchestration_finish::TailInputs {
                    traversal,
                    metadata,
                    first_layer_bounds,
                    max_layer_z,
                    tail_layer_count,
                    is_bbl: tags.is_bbl(),
                    export_config: export_config.as_deref(),
                },
            )?;
            pipe.send(pipeline::Stage1Msg::Direct {
                bytes: tail,
                filter_fan: false,
            });
            Ok(tower_statistics)
        },
    )?;
    // Release consumed per-layer geometry before post-processing and streaming.
    prepared.objects = Vec::new();
    prepared.support_layers = Vec::new();
    prepared.top_surfaces = Vec::new();
    prepared.curled_lines = Vec::new();
    prepared.nearest_seam_plans = Vec::new();
    drop((
        export_config,
        farthest_object_targets,
        brim,
        skirt,
        tower_corners,
        islands,
    ));
    if run_adaptive_pa {
        output =
            state::apply_adaptive_pa(output, (filtered_layers_start, fan_end), traversal, &state);
    }
    let mut result = super::orchestration_finish::finish_to_sink(
        output,
        &state,
        traversal,
        (limits, &processor_config, precomputed, &hybrid),
        ((record_moves, tower_statistics), context, sink),
    )?;
    if let Some(conflict) = path_conflict.as_mut() {
        conflict.layer = viewer_layer_id_at(&result.result.moves, conflict.bottom_z_mm);
    }
    result.result.path_conflict = path_conflict;
    result.result.traditional_timelapse_unsupported = state.traditional_timelapse_unsupported;
    archive::attach_result_archive(
        &mut result,
        archive_facts,
        traversal,
        &used_filaments,
        context.export_statistics,
    )?;
    saved_diagnostics.append(&mut state.saved_diagnostics);
    result.saved_diagnostics = saved_diagnostics;
    Ok(result)
}

/// `libvgcode Layers::get_layer_id_at`: count of viewer layers whose extrusion Z is
/// at or below `z`. The conversion skips the dummy first move and updates a layer's
/// Z on each non-custom extrusion vertex (`ares-vgcode convert.rs`, `layers.rs`).
fn viewer_layer_id_at(moves: &crate::gcode_processor::ChunkedMoves, z: f32) -> u32 {
    let mut layers: Vec<f32> = Vec::new();
    for vertex in moves.iter().skip(1) {
        let id = vertex.layer_id as usize;
        if id >= layers.len() {
            layers.resize(id + 1, 0.0);
        }
        if vertex.move_type == crate::gcode_processor::EMoveType::Extrude
            && vertex.extrusion_role != crate::ExtrusionRole::Custom
        {
            layers[id] = vertex.position[2];
        }
    }
    layers.iter().filter(|&&layer_z| layer_z <= z).count() as u32
}
