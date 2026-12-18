use crate::SliceError;

use super::{
    PreparedPostClosing, PreparedPostRegions, closing, conical_overhang, largest_contours,
    pre_closing_unions, profile_entry, region_slices, simplification, slicing_mode_intersections,
    source::PlateInput, state, top_empty_layers, volume_bounds, volume_regions,
};

pub(super) fn prepare_post_closing(
    input: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
) -> Result<PreparedPostClosing, SliceError> {
    cancel.check()?;
    let state::ProjectSliceState {
        project,
        mut resolved,
        config_block,
        scale,
        mut looped_objects,
        validation_warnings,
        ..
    } = match input {
        PlateInput::Applied(plate) => plate.prepare(cancel, reuse_shared)?,
        PlateInput::Source {
            project: mut source,
            cli_manual_filament_check,
        } => {
            let mut report = source.sliced_plate.take();
            let state = if let Some(profile) = source.profile {
                profile_entry::prepare_profile_slice(
                    &mut source,
                    profile,
                    report
                        .as_deref_mut()
                        .map(|report| &mut report.upward_machines),
                    (cli_manual_filament_check, reuse_shared),
                    cancel,
                )?
            } else {
                state::prepare_project_source(
                    *source,
                    cli_manual_filament_check,
                    cancel,
                    reuse_shared,
                )?
            };
            if let Some(report) = report {
                state.report(report);
                if let Some(size) = &mut report.object_size {
                    let (min, max) = state.project.instances_world_bbox();
                    *size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
                }
            }
            state
        }
    };
    cancel.check()?;
    let mut extracted = Vec::with_capacity(looped_objects.len());
    for object in &mut looped_objects {
        let mut volumes = Vec::with_capacity(object.volumes.len());
        for volume in &mut object.volumes {
            let len = volume.layers.len();
            let raw_layers = std::mem::replace(
                &mut volume.layers,
                vec![crate::mesh_slicer::LoopedLayer::default(); len],
            );
            volumes.push((volume.volume_ordinal, raw_layers));
        }
        volumes.sort_by_key(|(ordinal, _)| *ordinal);
        extracted.push((object.plan.source_object_index, volumes));
    }
    let spiral_mode = resolved.views.full.process.print.spiral_mode.0;
    let slicing_mode_objects = slicing_mode_intersections::apply_project_slicing_modes(
        looped_objects,
        &resolved.objects,
        spiral_mode,
    )?;
    cancel.check()?;
    let pre_closing_objects =
        pre_closing_unions::apply_project_pre_closing_unions(slicing_mode_objects)?;
    cancel.check()?;
    let saved_radii: Vec<f64> = resolved
        .objects
        .iter()
        .map(|obj| obj.object.slice_closing_radius.0)
        .collect();
    for obj in &mut resolved.objects {
        obj.object.slice_closing_radius.0 = 0.0;
    }
    let objects_result =
        closing::apply_project_closing(pre_closing_objects, &resolved.objects, scale);
    for (obj, radius) in resolved.objects.iter_mut().zip(saved_radii) {
        obj.object.slice_closing_radius.0 = radius;
    }
    let mut objects = objects_result?;
    for (object, (source_object_index, obj_volumes)) in objects.iter_mut().zip(extracted) {
        let resolved_obj = resolved
            .objects
            .iter()
            .find(|item| item.source_object_index == source_object_index)
            .expect("pre-closing object must have resolved configuration");
        let deltas = closing::closing_deltas(resolved_obj.object.slice_closing_radius.0, scale)?;
        for (volume, (_, raw_layers)) in object.volumes_mut().iter_mut().zip(obj_volumes) {
            populate_closed_volume(volume, raw_layers, deltas, cancel)?;
        }
    }
    Ok(PreparedPostClosing {
        project,
        resolved,
        config_block,
        scale,
        objects,
        validation_warnings,
    })
}

fn populate_closed_volume(
    volume: &mut closing::PostClosingVolume,
    raw_layers: Vec<crate::mesh_slicer::LoopedLayer>,
    deltas: Option<closing::ClosingDeltas>,
    cancel: &crate::CancelToken,
) -> Result<(), SliceError> {
    let layers = volume.layers_mut();
    let inputs: Vec<_> = layers
        .iter()
        .zip(raw_layers)
        .map(|(layer, looped)| (layer.mode(), looped))
        .collect();
    let built = crate::parallel::par_map_try(inputs, cancel, |(mode, mut looped)| {
        let raw_mode = match mode {
            crate::mesh_slicer::SlicingMode::PositiveLargestContour => {
                crate::mesh_slicer::SlicingMode::Positive
            }
            other => other,
        };
        crate::mesh_slicer::apply_slicing_mode(&mut looped, raw_mode);
        let expolygons = pre_closing_unions::union_layer_polygons(mode, looped.polygons())?;
        closing::close_expolygons(expolygons, deltas)
    })?;
    for (layer, expolygons) in layers.iter_mut().zip(built) {
        *layer.expolygons_mut() = expolygons;
    }
    Ok(())
}

pub(super) fn prepare_post_largest_contours(
    project: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
) -> Result<PreparedPostClosing, SliceError> {
    let mut prepared = prepare_post_closing(project, cancel, reuse_shared)?;
    cancel.check()?;
    let has_largest_mode = prepared
        .objects
        .iter_mut()
        .flat_map(closing::PostClosingPrintObject::volumes_mut)
        .flat_map(closing::PostClosingVolume::layers_mut)
        .any(|layer| layer.mode() == crate::mesh_slicer::SlicingMode::PositiveLargestContour);
    if !has_largest_mode {
        largest_contours::apply_project_largest_contours(&mut prepared.objects);
        return Ok(prepared);
    }
    for volume in prepared
        .objects
        .iter_mut()
        .flat_map(closing::PostClosingPrintObject::volumes_mut)
    {
        crate::parallel::par_for_each_mut_try(volume.layers_mut(), cancel, |_, layer| {
            if layer.mode() == crate::mesh_slicer::SlicingMode::PositiveLargestContour {
                crate::geometry::keep_largest_contour_only(layer.expolygons_mut());
            }
            Ok(())
        })?;
    }
    Ok(prepared)
}

pub(super) fn prepare_post_simplification(
    project: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
) -> Result<PreparedPostClosing, SliceError> {
    let mut prepared = prepare_post_largest_contours(project, cancel, reuse_shared)?;
    cancel.check()?;
    let resolution = prepared.resolved.views.full.process.print.resolution.0;
    let Some(tolerance) = simplification::simplification_tolerance(resolution, prepared.scale)
    else {
        return simplification::apply_project_simplification(
            &mut prepared.objects,
            resolution,
            prepared.scale,
        )
        .map(|()| prepared);
    };
    for volume in prepared
        .objects
        .iter_mut()
        .flat_map(closing::PostClosingPrintObject::volumes_mut)
    {
        crate::parallel::par_for_each_mut_try(volume.layers_mut(), cancel, |_, layer| {
            simplify_post_closing_layer(layer, tolerance)
        })?;
    }
    Ok(prepared)
}

fn simplify_post_closing_layer(
    layer: &mut closing::PostClosingLayer,
    tolerance: f64,
) -> Result<(), SliceError> {
    let input = std::mem::take(layer.expolygons_mut());
    let mut output = Vec::with_capacity(input.len());
    for expolygon in input {
        crate::geometry::append_simplified_expolygon(expolygon, tolerance, &mut output).map_err(
            |_| {
                SliceError::InvalidInput(
                    "project simplification polygon coordinate is outside the supported Clipper range"
                        .to_owned(),
                )
            },
        )?;
    }
    *layer.expolygons_mut() = output;
    Ok(())
}

pub(super) fn prepare_post_regions(
    project: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
) -> Result<PreparedPostRegions, SliceError> {
    let PreparedPostClosing {
        project,
        resolved,
        config_block,
        scale,
        objects,
        validation_warnings,
    } = prepare_post_simplification(project, cancel, reuse_shared)?;
    cancel.check()?;
    let mut painting = Vec::new();
    let layout = super::shared::SharedLayout::new(&resolved.objects, reuse_shared);
    let objects = {
        let contexts = resolved.objects.iter().flat_map(|resolved| {
            resolved
                .print_objects
                .iter()
                .enumerate()
                .map(move |(transform_index, _)| (resolved, transform_index))
        });
        let mut contexts = contexts.filter(|(resolved, transform_index)| {
            layout.keeps(resolved.source_object_index, *transform_index)
        });
        let objects = objects
            .into_iter()
            .map(|post_i| {
                let (resolved_object, _) = contexts
                    .next()
                    .expect("post-I object must have a resolved print-instance context");
                let source = &project.objects()[resolved_object.source_object_index];
                let mmu_painted = source.is_mm_painted(resolved.logical_filament_count);
                let bounded = if mmu_painted {
                    volume_bounds::build_volume_bounds_with_inflation(
                        source,
                        resolved_object,
                        post_i,
                        0.0,
                    )
                } else {
                    volume_bounds::build_volume_bounds(source, resolved_object, post_i)
                };
                let (graph, painted_regions) = volume_regions::build_volume_region_graph(
                    source,
                    resolved_object,
                    &bounded,
                    (
                        &resolved.views.full.filament.region,
                        resolved.logical_filament_count,
                        resolved.process_variant_indices.as_slice(),
                    ),
                );
                painting.push(region_slices::painted::ObjectRegions::new(
                    &graph,
                    painted_regions,
                    mmu_painted,
                ));
                region_slices::complex::compose_complex_region_slices(
                    region_slices::prepare_region_slices(bounded, graph),
                    scale,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        assert!(
            contexts.next().is_none(),
            "every resolved print-instance context must have one post-I object"
        );
        objects
    };
    Ok(PreparedPostRegions {
        painting,
        project,
        resolved,
        config_block,
        scale,
        objects,
        validation_warnings,
    })
}

pub(super) fn prepare_post_top_empty_layers(
    project: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
) -> Result<PreparedPostRegions, SliceError> {
    let mut prepared = prepare_post_regions(project, cancel, reuse_shared)?;
    cancel.check()?;
    top_empty_layers::remove_project_top_empty_layers(&mut prepared.objects);
    // PrintObjectSlice.cpp:958–960 rejects an empty sliced object before perimeters.
    if prepared
        .objects
        .iter()
        .any(|object| object.plan.layers.is_empty())
    {
        let settings = &prepared.resolved.views.full;
        return Err(SliceError::Slicing {
            message: "No layers were detected. You might want to repair the model or check its size or thickness and retry.
".into(),
            plate_index: prepared.project.first_plate_id(),
            layer_height: f64::from(settings.process.object.layer_height.0 as f32),
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
        });
    }
    Ok(prepared)
}

pub(super) fn prepare_post_conical_overhang(
    project: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
) -> Result<PreparedPostRegions, SliceError> {
    let mut prepared = prepare_post_top_empty_layers(project, cancel, reuse_shared)?;
    cancel.check()?;
    conical_overhang::apply_project_conical_overhang(
        &mut prepared.objects,
        &prepared.resolved.objects,
        prepared.scale,
        reuse_shared,
    )?;
    Ok(prepared)
}

pub(super) fn prepare_post_painted(
    project: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
) -> Result<PreparedPostRegions, SliceError> {
    let mut prepared = prepare_post_conical_overhang(project, cancel, reuse_shared)?;
    cancel.check()?;
    region_slices::painted::apply_project(&mut prepared, cancel)?;
    region_slices::painted::apply_fuzzy_project(&mut prepared, cancel)?;
    Ok(prepared)
}

pub(super) fn prepare_post_interlocking(
    project: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
) -> Result<PreparedPostRegions, SliceError> {
    let mut prepared = prepare_post_painted(project, cancel, reuse_shared)?;
    cancel.check()?;
    let layout = super::shared::SharedLayout::new(&prepared.resolved.objects, reuse_shared);
    let contexts = prepared.resolved.objects.iter().flat_map(|resolved| {
        resolved
            .print_objects
            .iter()
            .enumerate()
            .map(move |(transform_index, _)| (resolved, transform_index))
    });
    let contexts = contexts.filter_map(|(resolved, transform_index)| {
        layout
            .keeps(resolved.source_object_index, transform_index)
            .then_some(resolved)
    });
    // PrintObjectSlice.cpp:1243 consumes the post-MMU region surfaces before compensation.
    for (object, resolved) in prepared.objects.iter_mut().zip(contexts) {
        cancel.check()?;
        region_slices::interlocking::apply(
            object,
            &resolved.object,
            &prepared.resolved.views.full.project.print.nozzle_diameter,
            prepared.scale,
        )?;
    }
    Ok(prepared)
}
