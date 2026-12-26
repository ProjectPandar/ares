use crate::{
    ObjectOptions, SliceError, SlicerContext,
    geometry::BoundingBox,
    project_slice::{
        perimeters::types::PostPerimeterInputPrintObject,
        prepare_infill::external_surfaces::PreparedPostExternalSurfaces,
    },
};

use super::{LayerFillEntities, ironing, object_bounds, plugin};

pub(super) fn observed_layers(
    prepared: &PreparedPostExternalSurfaces,
    objects: &mut [Vec<LayerFillEntities>],
    observe_ironing: bool,
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    let traversal = &prepared.predecessor.predecessor;
    for (object_index, layers) in objects.iter_mut().enumerate() {
        let prelude = &traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let (resolved, _) = traversal.print_object_config(object_index);
        let (plan, _, _) = prelude.as_parts().0.as_parts().0.as_parts();
        let object_bounding_box = object_bounds::object(
            &traversal.project.objects()[plan.source_object_index],
            resolved.print_objects[plan.transform_index].transform,
            traversal.scale,
        );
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
                        (&resolved.object, object_bounding_box),
                    )
                },
            )?;
            plugin::observe_ironing(prepared, object_index, layers, &range_starts, context)?;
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
                        (&resolved.object, object_bounding_box),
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
    object: (&ObjectOptions, BoundingBox),
) -> Result<(), SliceError> {
    append_ironing(output, prepared, location, prelude, object)
}

pub(super) fn ironing_only(
    prepared: &PreparedPostExternalSurfaces,
    location: (usize, usize),
    prelude: &PostPerimeterInputPrintObject,
    object: (&ObjectOptions, BoundingBox),
) -> Result<LayerFillEntities, SliceError> {
    let mut output = LayerFillEntities::default();
    append_ironing(&mut output, prepared, location, prelude, object)?;
    Ok(output)
}

fn append_ironing(
    output: &mut LayerFillEntities,
    prepared: &PreparedPostExternalSurfaces,
    (object_index, layer_index): (usize, usize),
    prelude: &PostPerimeterInputPrintObject,
    (object, object_bounding_box): (&ObjectOptions, BoundingBox),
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
        object_bounding_box,
        default_region: &process.region,
        nozzles: traversal
            .resolved
            .nozzle_diameters(&traversal.resolved.applied_filament_map),
        scale: traversal.scale,
    })
}
