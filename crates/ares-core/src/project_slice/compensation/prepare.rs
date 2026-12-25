//! PrintObjectSlice.cpp:1250–1254 suppresses painted XY compensation, not elephant foot.

use super::{
    PostCompensationPrintObject, apply_object_compensation, prepare_object_compensation,
    validate_structures, validate_task22m_configs,
};
use crate::{
    FloatOrPercent, SliceError, geometry::CoordinateScale,
    print::nozzle_diameters::NozzleDiameters,
    project::effective_config::types::ResolvedProjectObject,
    project_slice::region_slices::PostRegionPrintObject,
};

pub(in crate::project_slice) fn apply_project_compensation(
    objects: Vec<PostRegionPrintObject>,
    resolved_objects: &[ResolvedProjectObject],
    initial_layer_width: FloatOrPercent,
    nozzle_diameters: NozzleDiameters<'_>,
    (scale, painting, resolution_mm, context): (
        CoordinateScale,
        impl Iterator<Item = bool>,
        f64,
        &mut crate::SlicerContext<'_>,
    ),
) -> Result<Vec<PostCompensationPrintObject>, SliceError> {
    let layout = crate::project_slice::shared::SharedLayout::new(
        resolved_objects,
        context.reuses_shared_clone_geometry(),
    );
    let contexts = resolved_objects
        .iter()
        .flat_map(|resolved| {
            resolved
                .print_objects
                .iter()
                .enumerate()
                .map(move |(transform_index, _)| (resolved, transform_index))
        })
        .filter(|(resolved, transform_index)| {
            layout.keeps(resolved.source_object_index, *transform_index)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        objects.len(),
        contexts.len(),
        "Task 22M objects must match resolved print-object contexts"
    );
    for (object, (resolved, transform_index)) in objects.iter().zip(&contexts) {
        assert_eq!(
            object.plan.source_object_index,
            resolved.source_object_index
        );
        assert_eq!(object.plan.transform_index, *transform_index);
    }

    let options = contexts
        .iter()
        .map(|(resolved, _)| &resolved.object)
        .collect::<Vec<_>>();
    let mut configs = validate_task22m_configs(&options)?;
    for (config, painted) in configs.iter_mut().zip(painting) {
        if painted {
            config.xy_contour_mm = 0.0;
            config.xy_hole_mm = 0.0;
        }
    }
    validate_structures(&objects);
    let prepared = objects
        .iter()
        .zip(&configs)
        .map(|(object, config)| {
            prepare_object_compensation(
                object,
                *config,
                initial_layer_width,
                nozzle_diameters,
                scale,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;

    let closing_epsilon = objects
        .iter()
        .zip(&prepared)
        .find(|(object, prep)| {
            object.regions.len() > 1
                && (prep.xy_contour.min(prep.xy_hole) < 0.0
                    || prep.layers.iter().any(Option::is_some))
        })
        .map(|(_, prep)| (scale.scaled_delta(prep.closing_radius_mm) * 1.5) as f32);
    objects
        .into_iter()
        .zip(prepared)
        .enumerate()
        .map(|(object_index, (object, prepared))| {
            apply_object_compensation(
                object,
                prepared,
                (
                    object_index,
                    nozzle_diameters.by_extruder,
                    scale,
                    closing_epsilon,
                    resolution_mm,
                    context,
                ),
            )
        })
        .collect()
}
