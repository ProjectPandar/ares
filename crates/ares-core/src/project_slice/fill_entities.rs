pub(in crate::project_slice) mod adaptive;
mod concentric;
mod crosshatch;
pub(in crate::project_slice) mod cubic;
mod finish;
mod flow;
mod gap_residual;
pub(in crate::project_slice) mod grid;
pub(in crate::project_slice) mod gyroid;
mod honeycomb;
mod ironing;
mod join_close_ends;
mod lateral_honeycomb;
mod lateral_lattice;
pub(in crate::project_slice) mod lightning;
mod line;
mod locked_zag;
mod monotonic;
mod object_bounds;
mod origin_aligned;
mod plane_path;
mod plugin;
pub(in crate::project_slice) mod quartercubic;
mod simplify;
mod spiral_inset;
pub(in crate::project_slice) mod stars;
mod surface;
pub(in crate::project_slice) mod tpms_d;
pub(in crate::project_slice) mod tpms_fk;

pub(in crate::project_slice) use flow::materialized_flow;
pub use plugin::{GeneratedInfill, GeneratedIroning, InfillPath};

pub(in crate::project_slice) use object_bounds::object as print_object_bounds;

pub(in crate::project_slice) use surface::{SurfaceRequest, surface_polylines};

mod generate;

mod three_d_honeycomb;
pub(in crate::project_slice) mod triangles;
mod types;

pub(in crate::project_slice) use types::{
    FillExtrusionCollection, FillExtrusionEntity, FillExtrusionPath, LayerFillEntities, SurfaceCall,
};

use crate::{
    CancelToken, SliceError, SlicerContext,
    plugin::SlicingPipelineStep,
    project_slice::prepare_infill::{
        combine_infill::PreparedPostInfillCombination,
        external_surfaces::PreparedPostExternalSurfaces,
    },
};

pub(in crate::project_slice) struct PreparedPostFillEntities {
    pub(in crate::project_slice) predecessor: PreparedPostInfillCombination,
    pub(in crate::project_slice) objects: Vec<Vec<LayerFillEntities>>,
}

pub(in crate::project_slice) fn prepare(
    mut predecessor: PreparedPostInfillCombination,
    context: &mut SlicerContext<'_>,
) -> Result<PreparedPostFillEntities, SliceError> {
    let observe_infill = context.uses_plugin_step(SlicingPipelineStep::Infill);
    let observe_ironing = context.uses_plugin_step(SlicingPipelineStep::Ironing);
    let mut objects = if observe_infill || observe_ironing {
        let external = &predecessor.predecessor.predecessor;
        let mut objects = prepare_objects::<false>(&predecessor, context.cancel_ref())?;
        if observe_infill {
            plugin::observe(external, &objects, context)?;
        }
        finish::observed_layers(external, &mut objects, observe_ironing, context)?;
        objects
    } else {
        prepare_objects::<true>(&predecessor, context.cancel_ref())?
    };
    move_thin_fills(&mut objects, &mut predecessor.predecessor.predecessor);
    Ok(PreparedPostFillEntities {
        predecessor,
        objects,
    })
}

fn prepare_objects<const FINISH: bool>(
    predecessor: &PreparedPostInfillCombination,
    cancel: &CancelToken,
) -> Result<Vec<Vec<LayerFillEntities>>, SliceError> {
    let external = &predecessor.predecessor.predecessor;
    let traversal = &external.predecessor.predecessor;
    let any_random = (0..traversal.objects.len()).any(|index| {
        let (resolved, _) = traversal.print_object_config(index);
        resolved.all_regions.iter().any(|region| {
            region.sparse_infill_rotate_template.0.contains(['~', '^'])
                || region.solid_infill_rotate_template.0.contains(['~', '^'])
        })
    });
    if any_random {
        (0..traversal.objects.len())
            .map(|index| prepare_object_layers::<FINISH>(predecessor, external, index, cancel))
            .collect()
    } else {
        crate::parallel::par_range_map_ordered_try(traversal.objects.len(), cancel, |index| {
            prepare_object_layers::<FINISH>(predecessor, external, index, cancel)
        })
    }
}

fn prepare_object_layers<const FINISH: bool>(
    predecessor: &PreparedPostInfillCombination,
    external: &PreparedPostExternalSurfaces,
    object_index: usize,
    cancel: &CancelToken,
) -> Result<Vec<LayerFillEntities>, SliceError> {
    cancel.check()?;
    let traversal = &external.predecessor.predecessor;
    let object = &traversal.objects[object_index];
    let prelude = &object
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let (compensated, _) = prelude.as_parts();
    let (post_regions, _) = compensated.as_parts();
    let (plan, _, _) = post_regions.as_parts();
    let Some(resolved) = traversal
        .resolved
        .objects
        .iter()
        .find(|resolved| resolved.source_object_index == plan.source_object_index)
    else {
        unreachable!("fill object retains its resolved configuration");
    };
    // Fill.cpp:1224/1237 -> PrintObject::bounding_box, once per object.
    // Grid multiline reads this box; other generators keep their adapters.
    let grid_bounds = resolved
        .all_regions
        .iter()
        .any(|region| {
            region.sparse_infill_pattern == crate::ProcessInfillPattern::Grid
                && region.fill_multiline.0 > 1
        })
        .then(|| {
            object_bounds::object(
                &traversal.project.objects()[plan.source_object_index],
                resolved.print_objects[plan.transform_index].transform,
                traversal.scale,
            )
        });
    // `prepare_lightning_infill_data` — reuse the generator built
    // in `bridge_over_infill` on the expanded surfaces
    // (`PrintObject.cpp:2711` builds it once, `make_fills` reuses).
    let lightning_generator = predecessor
        .predecessor
        .lightning_generators
        .get(object_index)
        .and_then(|g| g.as_ref());
    let adaptive_fields = &predecessor.predecessor.adaptive_infill_fields[object_index];
    let uses_random_rotate_template = resolved.all_regions.iter().any(|region| {
        region.sparse_infill_rotate_template.0.contains(['~', '^'])
            || region.solid_infill_rotate_template.0.contains(['~', '^'])
    });
    let is_bbl = if FINISH && !plan.layers.is_empty() {
        crate::print::validate::project_is_bbl(
            &traversal.resolved.views.full,
            &traversal.project.documents().project_settings_raw,
            None,
        )?
    } else {
        false
    };
    let generate = |layer_index, lightning| {
        let mut output = generate::generate_layer(
            external,
            object_index,
            layer_index,
            layer_options(
                external,
                object_index,
                (lightning, adaptive_fields),
                grid_bounds,
            ),
        )?;
        if FINISH {
            finish::layer(
                &mut output,
                external,
                (object_index, layer_index),
                prelude,
                (&resolved.object, is_bbl),
            )?;
        }
        Ok(output)
    };
    let lightning_ref = lightning_generator.map(std::sync::Arc::as_ref);
    let any_ironing = FINISH
        && resolved
            .all_regions
            .iter()
            .any(|region| region.ironing_type != crate::ProcessIroningType::NoIroning);
    if !uses_random_rotate_template && any_ironing {
        let layer_count = plan.layers.len();
        let mut combined = crate::parallel::par_range_map_try(2 * layer_count, cancel, |task| {
            if task < layer_count {
                let mut output = generate::generate_layer(
                    external,
                    object_index,
                    task,
                    layer_options(
                        external,
                        object_index,
                        (lightning_ref, adaptive_fields),
                        grid_bounds,
                    ),
                )?;
                finish::simplify_only(&mut output, external);
                Ok(output)
            } else {
                finish::ironing_only(
                    external,
                    (object_index, task - layer_count),
                    prelude,
                    (&resolved.object, is_bbl),
                )
            }
        })?;
        let ironing_layers = combined.split_off(layer_count);
        for (base, iron) in combined.iter_mut().zip(ironing_layers) {
            merge_ironing_layer(base, iron);
        }
        Ok(combined)
    } else if !uses_random_rotate_template {
        crate::parallel::par_range_map_try(plan.layers.len(), cancel, |index| {
            generate(index, lightning_ref)
        })
    } else {
        (0..plan.layers.len())
            .map(|layer_index| {
                cancel.check()?;
                generate(layer_index, lightning_ref)
            })
            .collect()
    }
}

fn merge_ironing_layer(base: &mut LayerFillEntities, mut iron: LayerFillEntities) {
    if iron.collections.is_empty() && iron.collection_ranges.is_empty() {
        return;
    }
    let offset = base.collections.len();
    base.collections.append(&mut iron.collections);
    base.collection_ranges.extend(
        iron.collection_ranges
            .into_iter()
            .map(|(region, range)| (region, (range.start + offset)..(range.end + offset))),
    );
}

fn move_thin_fills(
    objects: &mut [Vec<LayerFillEntities>],
    external: &mut PreparedPostExternalSurfaces,
) {
    for (output, source) in objects.iter_mut().zip(&mut external.predecessor.objects) {
        let layer_count = output.len();
        for (slot, record) in source.records.iter_mut().enumerate() {
            let layer = &mut output[slot % layer_count];
            let start = layer.perimeters.len();
            let thin_start = layer.thin_fills.len();
            let Some(record) = record else {
                layer.perimeter_ranges.push(start..start);
                layer.thin_fill_ranges.push(thin_start..thin_start);
                continue;
            };
            if layer.perimeters.is_empty() {
                layer.perimeters = std::mem::take(&mut record.perimeters);
            } else {
                layer.perimeters.append(&mut record.perimeters);
            }
            layer.thin_fills.append(&mut record.thin_fills);
            layer.perimeter_ranges.push(start..layer.perimeters.len());
            layer
                .thin_fill_ranges
                .push(thin_start..layer.thin_fills.len());
        }
    }
}

pub(in crate::project_slice) fn simplify_before_ordering(
    arc_fitting: crate::ArcFittingMode,
    spiral_mode: bool,
    is_sparse_infill: bool,
) -> bool {
    // LayerRegion.cpp (345efec64c7b):1104-1112.
    !arc_fitting.fits(is_sparse_infill) || spiral_mode
}

fn layer_options<'a>(
    prepared: &'a PreparedPostExternalSurfaces,
    object_index: usize,
    generators: (
        Option<&'a crate::fill::lightning::generator::Generator>,
        &'a crate::fill::adaptive_infill_field::AdaptiveInfillFields,
    ),
    grid_bounds: Option<crate::geometry::BoundingBox>,
) -> generate::LayerGenerationOptions<'a> {
    generate::LayerGenerationOptions {
        lightning_generator: generators.0,
        adaptive_fields: generators.1,
        grid_bounds,
        object_spacing: &prepared.object_spacings[object_index],
    }
}

pub(in crate::project_slice) fn geometry_error(error: crate::geometry::ClipperError) -> SliceError {
    match error {
        crate::geometry::ClipperError::CoordinateOutOfRange => SliceError::InvalidInput(
            "fill generation coordinate is outside the supported Clipper range".to_owned(),
        ),
    }
}
