use crate::{
    Project, SliceError, geometry::CoordinateScale,
    project::effective_config::types::BoundedResolvedProjectConfig,
};

use super::compensation::{PreparedPostCompensation, prepare_post_compensation};
use super::{ProjectBytes, source::PlateInput};
use context::prepare_perimeter_contexts;

mod anchor_bridges;
pub(super) mod arachne;
pub(super) mod classic;
pub(super) mod layer_region;
use preflight::preflight_perimeter_flows;
use types::PostPerimeterInputPrintObject;

pub(super) mod context;
pub(super) mod flow;
mod groups;
pub(super) mod preflight;
mod printable_slices;
mod top_wall;
pub(super) mod types;
pub(super) mod unsupported;

pub(super) struct PreparedPostPerimeterInputs {
    pub(super) project: Project,
    pub(super) resolved: BoundedResolvedProjectConfig,
    pub(super) config_block: Option<Vec<u8>>,
    pub(super) scale: CoordinateScale,
    pub(super) objects: Vec<PostPerimeterInputPrintObject>,
    pub(super) validation_warnings: Vec<crate::ValidationWarning>,
    pub(super) loaded: Option<super::slicedata::load::LoadedSlice>,
}

pub(super) fn prepare_post_perimeter_inputs<'a>(
    project: impl ProjectBytes<'a>,
    context: &mut crate::SlicerContext,
) -> Result<PreparedPostPerimeterInputs, SliceError> {
    let cancel = context.cancel_token();
    finish_post_perimeter_inputs(prepare_post_compensation(project, context)?, &cancel)
}

fn classic_infill_boundary(
    prelude: classic::PreparedPostClassicPrelude,
    context: &mut crate::SlicerContext,
) -> Result<classic::PreparedPostClassicInfillBoundary, SliceError> {
    let cancel = context.cancel_token();
    let calibration = context.calibration.clone();
    let has_classic = prelude.objects.iter().any(|object| {
        object
            .object
            .as_parts()
            .1
            .iter()
            .flatten()
            .any(|record| record.dispatch == types::PerimeterDispatch::Classic)
    });
    if !has_classic {
        cancel.check()?;
        return classic::finish_arachne_only_infill_boundary(prelude, calibration);
    }
    let top_split = classic::finish_classic_top_split(prelude, &cancel)?;
    let onion = classic::finish_classic_onion(top_split, &cancel)?;
    let hierarchy = classic::finish_classic_hierarchy(onion, &cancel)?;
    let traversal = classic::finish_classic_traversal(hierarchy, &cancel, calibration)?;
    let raw_paths = classic::finish_classic_raw_paths(Box::new(traversal), context)?;
    let chained_loops = classic::finish_classic_chained_loops(raw_paths, &cancel)?;
    let entity_collections = classic::finish_classic_entity_collections(chained_loops, &cancel)?;
    let perimeter_append = classic::finish_classic_perimeter_append(entity_collections, &cancel)?;
    let gap_domain = classic::finish_classic_gap_domain(perimeter_append, &cancel)?;
    let medial_gap = classic::finish_classic_medial_gap(gap_domain, &cancel)?;
    let gap_extrusion = classic::finish_classic_gap_extrusion(medial_gap, &cancel)?;
    classic::finish_classic_infill_boundary(gap_extrusion, &cancel)
}

pub(super) fn prepare_post_layer_region_perimeters<'a>(
    project: impl ProjectBytes<'a>,
    context: &mut crate::SlicerContext,
) -> Result<layer_region::PreparedPostPerimeters, SliceError> {
    // `LayerRegion::make_perimeters` dispatches `process_arachne` per region
    // (`LayerRegion.cpp:104-115`); the classic chain remains the shared
    // context spine and arachne records materialize through
    // `PerimeterGenerator::process_arachne` (`PerimeterGenerator.cpp:2093`).
    context.check_canceled()?;
    let mut input = project.into_plate_input();
    if let PlateInput::Source {
        project,
        cli_manual_filament_check,
    } = &mut input
    {
        *cli_manual_filament_check = context.cli_manual_filament_check;
        project.allow_mix_temp |= context.allow_mix_temp();
    }
    let mut inputs = prepare_post_perimeter_inputs(input, context)?;
    inputs.project.validate_slice_custom_gcodes()?;
    if let Some(loaded) = inputs.loaded.take() {
        context.report_validation_warnings(&inputs.validation_warnings);
        let state = super::slicedata::load::LoadedPlateState {
            project: inputs.project,
            resolved: inputs.resolved,
            config_block: inputs.config_block,
            scale: inputs.scale,
            validation_warnings: inputs.validation_warnings,
            planned_objects: loaded.planned_objects,
            object: loaded.object,
        };
        return Ok(layer_region::PreparedPostPerimeters::loaded(state));
    }
    let validation_warnings = std::mem::take(&mut inputs.validation_warnings);
    context.report_validation_warnings(&validation_warnings);
    let prelude = classic::finish_classic_prelude(inputs, context.cancel_ref())?;
    // `Print.cpp:3420-3448` slices every object (`PrintObjectSlice.cpp:889`), then makes the
    // walls of every object (`PrintObject.cpp:528`).
    for _ in &prelude.objects {
        context.set_status(
            5,
            format_args!("Slicing mesh"),
            crate::SlicingStatus::RELOAD_SCENE,
        );
        context.check_canceled()?;
    }
    for _ in &prelude.objects {
        context.set_status(15, format_args!("Generating walls"), 0);
        context.check_canceled()?;
    }
    let arachne = arachne::materialize::finish(&prelude, context)?;
    context.check_canceled()?;
    let has_arachne = arachne
        .objects
        .iter()
        .any(|object| object.records.iter().any(Option::is_some));
    let infill_boundary = classic_infill_boundary(prelude, context)?;
    context.check_canceled()?;
    let mut prepared =
        layer_region::finish_with_arachne(infill_boundary, has_arachne.then_some(arachne));
    for (source, output) in prepared
        .predecessor
        .objects
        .iter()
        .zip(&mut prepared.objects)
    {
        context.check_canceled()?;
        let input = &source
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        groups::clip::apply(
            input,
            output,
            prepared.predecessor.scale,
            context.cancel_ref(),
        )?;
        groups::redistribute::apply(input, output, context.cancel_ref())?;
    }
    for object_index in 0..prepared.objects.len() {
        super::perimeter_plugin::run(context, &mut prepared, object_index)?;
    }
    Ok(layer_region::PreparedPostPerimeters::Classic(prepared))
}

pub(super) fn finish_post_perimeter_inputs(
    prepared: PreparedPostCompensation,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostPerimeterInputs, SliceError> {
    let PreparedPostCompensation {
        project,
        resolved,
        config_block,
        scale,
        objects,
        validation_warnings,
        reuse_shared,
        loaded,
    } = prepared;
    let resolved = *resolved;
    if loaded.is_some() {
        return Ok(PreparedPostPerimeterInputs {
            project,
            resolved,
            config_block,
            scale,
            objects: Vec::new(),
            validation_warnings,
            loaded,
        });
    }
    let initial_layer_width = resolved.views.full.process.print.initial_layer_line_width;
    let nozzle_diameters = resolved.nozzle_diameters(&resolved.applied_filament_map);
    let spiral_mode = resolved.views.full.process.print.spiral_mode.0;
    let flows = preflight_perimeter_flows(
        &objects,
        &resolved.objects,
        initial_layer_width,
        nozzle_diameters,
        reuse_shared,
        cancel,
    )?;
    let objects = prepare_perimeter_contexts(
        objects,
        flows,
        &resolved.objects,
        (
            spiral_mode,
            reuse_shared,
            scale,
            &resolved.views.full.project.gcode.filament_map.0,
        ),
        cancel,
    )?;
    Ok(PreparedPostPerimeterInputs {
        project,
        resolved,
        config_block,
        scale,
        objects,
        validation_warnings,
        loaded,
    })
}
