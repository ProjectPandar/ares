use crate::{
    ObjectOptions, SliceError, SlicerContext,
    project_slice::{
        perimeters::types::PostPerimeterInputPrintObject,
        prepare_infill::external_surfaces::PreparedPostExternalSurfaces,
    },
};

use super::{LayerFillEntities, ironing, plugin, simplify};

pub(super) fn observed_layers(
    prepared: &PreparedPostExternalSurfaces,
    objects: &mut [Vec<LayerFillEntities>],
    observe_ironing: bool,
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    let traversal = &prepared.predecessor.predecessor;
    let is_bbl = crate::print::validate::project_is_bbl(
        &traversal.resolved.views.full,
        &traversal.project.documents().project_settings_raw,
        None,
    )?;
    for (object_index, layers) in objects.iter_mut().enumerate() {
        let prelude = &traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let (resolved, _) = traversal.print_object_config(object_index);
        if observe_ironing {
            let range_starts = layers
                .iter()
                .map(|layer| layer.collection_ranges.len())
                .collect::<Vec<_>>();
            crate::parallel::par_for_each_mut_try(
                layers,
                context.cancel_ref(),
                |index, output| {
                    append_ironing(
                        output,
                        prepared,
                        (object_index, index),
                        prelude,
                        (&resolved.object, is_bbl),
                    )
                },
            )?;
            plugin::observe_ironing(prepared, object_index, layers, &range_starts, context)?;
            crate::parallel::par_for_each_mut_try(layers, context.cancel_ref(), |_, output| {
                simplify_layer(output, prepared);
                Ok(())
            })?;
        } else {
            crate::parallel::par_chunks_mut_try(
                layers,
                1,
                context.cancel_ref(),
                |index, chunk| {
                    layer(
                        &mut chunk[0],
                        prepared,
                        (object_index, index),
                        prelude,
                        (&resolved.object, is_bbl),
                    )
                },
            )?;
        }
    }
    Ok(())
}

pub(super) fn layer(
    output: &mut LayerFillEntities,
    prepared: &PreparedPostExternalSurfaces,
    location: (usize, usize),
    prelude: &PostPerimeterInputPrintObject,
    (object, is_bbl): (&ObjectOptions, bool),
) -> Result<(), SliceError> {
    append_ironing(output, prepared, location, prelude, (object, is_bbl))?;
    simplify_layer(output, prepared);
    Ok(())
}

pub(super) fn simplify_only(
    output: &mut LayerFillEntities,
    prepared: &PreparedPostExternalSurfaces,
) {
    simplify_layer(output, prepared);
}

pub(super) fn ironing_only(
    prepared: &PreparedPostExternalSurfaces,
    location: (usize, usize),
    prelude: &PostPerimeterInputPrintObject,
    (object, is_bbl): (&ObjectOptions, bool),
) -> Result<LayerFillEntities, SliceError> {
    let mut output = LayerFillEntities::default();
    append_ironing(&mut output, prepared, location, prelude, (object, is_bbl))?;
    if !output.collections.is_empty() {
        simplify_layer(&mut output, prepared);
    }
    Ok(output)
}

fn append_ironing(
    output: &mut LayerFillEntities,
    prepared: &PreparedPostExternalSurfaces,
    (object_index, layer_index): (usize, usize),
    prelude: &PostPerimeterInputPrintObject,
    (object, is_bbl): (&ObjectOptions, bool),
) -> Result<(), SliceError> {
    let traversal = &prepared.predecessor.predecessor;
    let (post_regions, object_slices) = prelude.as_parts().0.as_parts();
    let (plan, _, _) = post_regions.as_parts();
    let process = &traversal.resolved.views.full.process;
    ironing::append_spans(ironing::SpanGeneration {
        output,
        prepared,
        object_index,
        layer_index,
        prelude,
        layer: &plan.layers[layer_index],
        layers: &plan.layers,
        layer_slices: &object_slices[layer_index],
        object,
        default_region: &process.region,
        nozzles: &traversal.resolved.views.full.project.print.nozzle_diameter,
        filament_map: &traversal.resolved.applied_filament_map,
        is_bbl,
        scale: traversal.scale,
    })
}

fn simplify_layer(output: &mut LayerFillEntities, prepared: &PreparedPostExternalSurfaces) {
    let traversal = &prepared.predecessor.predecessor;
    let process = &traversal.resolved.views.full.process;
    simplify::apply(
        output,
        process.print.resolution.0.max(1.0e-4),
        traversal.scale,
        process.gcode.enable_arc_fitting,
        process.print.spiral_mode.0,
    );
}
