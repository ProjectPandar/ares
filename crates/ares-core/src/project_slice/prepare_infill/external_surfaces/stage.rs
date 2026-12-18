use crate::{
    CancelToken, SliceError,
    geometry::ClipperError,
    parallel::{par_for_each_mut_try, par_range_map_ordered_try},
    project_slice::prepare_infill::horizontal_shell_propagation::PreparedPostHorizontalShellPropagation,
};

use super::body_bounds::{BodyBounds, LayerBodyBounds};
use super::{parameters::ProcessExternalSurfacesConfig, process::process_external_surfaces};

pub(in crate::project_slice) struct PreparedPostExternalSurfaces {
    pub(in crate::project_slice) predecessor: PreparedPostHorizontalShellPropagation,
    pub(in crate::project_slice) object_spacings:
        Vec<crate::project_slice::fill_entities::adaptive::ObjectSpacing>,
    body_bounds: Vec<Option<BodyBounds>>,
}

impl PreparedPostExternalSurfaces {
    pub(in crate::project_slice) fn from_loaded(
        predecessor: PreparedPostHorizontalShellPropagation,
        object_spacings: Vec<crate::project_slice::fill_entities::adaptive::ObjectSpacing>,
    ) -> Self {
        Self {
            predecessor,
            object_spacings,
            body_bounds: Vec::new(),
        }
    }

    pub(in crate::project_slice) fn body_bounds(
        &self,
        object: usize,
        layer: usize,
    ) -> LayerBodyBounds<'_> {
        BodyBounds::layer(
            self.body_bounds[object].as_ref(),
            layer,
            self.predecessor.predecessor.objects[object]
                .slices(layer)
                .unwrap_or_default(),
        )
    }
}

pub(in crate::project_slice) fn prepare(
    mut predecessor: PreparedPostHorizontalShellPropagation,
    cancel: &CancelToken,
) -> Result<PreparedPostExternalSurfaces, SliceError> {
    process_records(&mut predecessor, cancel)?;
    cancel.check()?;
    let object_spacings =
        par_range_map_ordered_try(predecessor.objects.len(), cancel, |object_index| {
            let object = &predecessor.objects[object_index];
            let traversal = &predecessor.predecessor;
            let prelude = &traversal.objects[object_index]
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .object;
            let (plan, _, _) = prelude.as_parts().0.as_parts().0.as_parts();
            Ok(
                crate::project_slice::fill_entities::adaptive::object_spacings(
                    traversal,
                    prelude,
                    &object.records,
                    plan.layers.len(),
                ),
            )
        })?;
    let traversal = &predecessor.predecessor;
    let body_bounds = par_range_map_ordered_try(traversal.objects.len(), cancel, |index| {
        let print_object = &traversal.objects[index];
        let (source, _) = traversal.print_object_config(index);
        if source.all_regions.iter().any(|region| {
            region.separated_infills.0
                || region.center_of_surface_pattern
                    == crate::ProcessCenterOfSurfacePattern::EachModel
        }) {
            BodyBounds::prepare(
                &traversal.project.objects()[source.source_object_index],
                print_object,
                cancel,
            )
        } else {
            Ok(None)
        }
    })?;
    Ok(PreparedPostExternalSurfaces {
        predecessor,
        object_spacings,
        body_bounds,
    })
}

fn process_records(
    predecessor: &mut PreparedPostHorizontalShellPropagation,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    cancel.check()?;
    let scale = predecessor.predecessor.scale;
    let spiral_mode = predecessor
        .predecessor
        .resolved
        .views
        .full
        .process
        .print
        .spiral_mode
        .0;

    let traversal_objects = &predecessor.predecessor.objects;
    par_for_each_mut_try(&mut predecessor.objects, cancel, |object_index, object| {
        let traversal = &traversal_objects[object_index];
        let prelude = &traversal.predecessor.predecessor.predecessor.predecessor;
        let (_, inputs) = prelude.object.as_parts();
        par_for_each_mut_try(&mut object.records, cancel, |index, record| {
            match (record, &inputs[index]) {
                (Some(record), Some(input)) => {
                    let options = prelude.object.region_options(input);
                    process_external_surfaces(
                        &mut record.fill_surfaces,
                        ProcessExternalSurfacesConfig {
                            wall_loops: options.wall_loops.0,
                            perimeter_spacing: input.perimeter_flow.scaled_spacing(scale),
                            external_width: input.ext_perimeter_flow.scaled_width(scale),
                            external_spacing: input.ext_perimeter_flow.scaled_spacing(scale),
                            solid_infill_spacing: input.solid_infill_flow.scaled_spacing(scale),
                            bridge_angle_degrees: options.bridge_angle.0,
                            relative_bridge_angle: options.relative_bridge_angle.0,
                            model_rotation_radians: input.model_rotation_rad,
                            sparse_infill_density_percent: options.sparse_infill_density.0,
                            minimum_sparse_infill_area_mm2: options.minimum_sparse_infill_area.0,
                            spiral_mode,
                            scale,
                        },
                    )
                    .map_err(geometry_error)?;
                }
                (None, None) => {}
                _ => unreachable!("validated O26 record slots remain aligned"),
            }
            Ok(())
        })
    })
}

fn geometry_error(error: ClipperError) -> SliceError {
    match error {
        ClipperError::CoordinateOutOfRange => SliceError::InvalidInput(
            "external-surface polygon coordinate is outside the supported Clipper range".to_owned(),
        ),
    }
}
