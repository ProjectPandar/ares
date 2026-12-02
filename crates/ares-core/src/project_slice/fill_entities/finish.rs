use crate::{
    CancelToken, ObjectOptions, SliceError,
    project_slice::{
        perimeters::types::PostPerimeterInputPrintObject,
        prepare_infill::external_surfaces::PreparedPostExternalSurfaces,
    },
};

use super::{LayerFillEntities, ironing, simplify};

pub(super) fn observed_layers(
    prepared: &PreparedPostExternalSurfaces,
    objects: &mut [Vec<LayerFillEntities>],
    cancel: &CancelToken,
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
        crate::parallel::par_chunks_mut_try(layers, 1, cancel, |layer_index, chunk| {
            layer(
                &mut chunk[0],
                prepared,
                (object_index, layer_index),
                prelude,
                &resolved.object,
            )
        })?;
    }
    Ok(())
}

pub(super) fn layer(
    output: &mut LayerFillEntities,
    prepared: &PreparedPostExternalSurfaces,
    (object_index, layer_index): (usize, usize),
    prelude: &PostPerimeterInputPrintObject,
    object: &ObjectOptions,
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
        is_bbl: crate::print::validate::project_is_bbl(
            &traversal.resolved.views.full,
            &traversal.project.documents().project_settings_raw,
            None,
        )?,
        scale: traversal.scale,
    })?;
    simplify::apply(
        output,
        process.print.resolution.0.max(1.0e-4),
        traversal.scale,
        process.gcode.enable_arc_fitting,
        process.print.spiral_mode.0,
    );
    Ok(())
}
