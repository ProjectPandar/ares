use crate::{
    CancelToken, SliceError,
    geometry::CoordinateScale,
    parallel::par_range_map_ordered_try,
    project_slice::{
        perimeters::types::{PerimeterInputRecord, RegionLayerIndex},
        prepare_infill::{
            bridge_over_infill::types::{BridgeCandidateObject, CandidateSurface},
            external_surfaces::PreparedPostExternalSurfaces,
            surface_type_detection::types::PreparedSurfaceTypeRecord,
        },
        region_slices::RegionSurface,
    },
};

use super::super::{
    bridge_rewrite_areas::{
        BridgeRewriteAreas, UpperBridgeEnsuringInput, collect_bridge_rewrite_areas,
    },
    internal_bridge_surfaces::build_internal_bridge_surfaces,
    internal_infill_rebuild::rebuild_internal_infills,
    internal_solid_recomposition::recompose_internal_solids,
    region_bridge_ensuring_areas::prepare_region_bridge_ensuring_areas,
    region_bridge_surface_commit::commit_region_bridge_surfaces,
};
use super::geometry_error;

pub(super) fn prepare(
    predecessor: &mut PreparedPostExternalSurfaces,
    candidate_objects: &[BridgeCandidateObject],
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    let horizontal = &mut predecessor.predecessor;
    let traversal = &horizontal.predecessor;
    let scale = traversal.scale;
    crate::parallel::par_for_each_mut_try(
        &mut horizontal.objects,
        cancel,
        |object_index, object| {
            let candidates = &candidate_objects[object_index];
            let surfaces_by_layer = &candidates.surfaces_by_layer;
            if surfaces_by_layer.is_empty() {
                return Ok(());
            }
            let traversal_object = &traversal.objects[object_index];
            let prelude = &traversal_object
                .predecessor
                .predecessor
                .predecessor
                .predecessor;
            let (compensated, inputs) = prelude.object.as_parts();
            let (post_regions, _) = compensated.as_parts();
            let (plan, _, regions) = post_regions.as_parts();
            let layer_count = plan.layers.len();
            let staged = par_range_map_ordered_try(layer_count, cancel, |layer_index| {
                let current = surfaces_by_layer.get(&layer_index).map(Vec::as_slice);
                let upper = surfaces_by_layer.get(&(layer_index + 1));
                let upper_inputs = upper.map(|surfaces| {
                    surfaces
                        .iter()
                        .map(|surface| UpperBridgeEnsuringInput {
                            surface,
                            solid_infill_flow: inputs[prelude.object.region_layer_record_index(
                                RegionLayerIndex {
                                    region_index: surface.source.region_index,
                                    layer_index: surface.source.layer_index,
                                },
                            )]
                            .as_ref()
                            .expect("upper bridge source retains its perimeter input")
                            .solid_infill_flow,
                        })
                        .collect::<Vec<_>>()
                });
                let Some(areas) =
                    collect_bridge_rewrite_areas(current, upper_inputs.as_deref(), scale)
                        .map_err(geometry_error)?
                else {
                    return Ok(Vec::new());
                };
                let mut layer = Vec::new();
                for region_index in 0..regions.len() {
                    let slot = region_index * layer_count + layer_index;
                    let (input, record) = match (&inputs[slot], &object.records[slot]) {
                        (Some(input), Some(record)) => (input, record),
                        (None, None) => continue,
                        _ => unreachable!("scheduled bridge region/layer records remain aligned"),
                    };
                    let fill =
                        rewrite_region(input, record, current.unwrap_or(&[]), &areas, scale)?;
                    layer.push((slot, fill));
                }
                Ok(layer)
            })?;
            for (slot, fill) in staged.into_iter().flatten() {
                cancel.check()?;
                let record = object.records[slot].as_mut().expect("staged bridge record");
                let original = std::mem::take(&mut record.fill_surfaces);
                record.fill_surfaces = commit_region_bridge_surfaces(original, &fill);
            }
            Ok(())
        },
    )
}

fn rewrite_region(
    input: &PerimeterInputRecord,
    record: &PreparedSurfaceTypeRecord,
    current: &[CandidateSurface],
    areas: &BridgeRewriteAreas,
    scale: CoordinateScale,
) -> Result<Vec<RegionSurface>, SliceError> {
    let ensuring = prepare_region_bridge_ensuring_areas(
        &record.fill_surfaces,
        &areas.additional_ensuring_areas,
        input.solid_infill_flow,
        scale,
    )
    .map_err(geometry_error)?;
    let mut new_surfaces = rebuild_internal_infills(
        &record.fill_surfaces,
        &areas.cut_from_infill,
        &ensuring.additional_ensuring,
    )
    .map_err(geometry_error)?;
    new_surfaces.extend(
        build_internal_bridge_surfaces(input.current.region_index, &record.fill_surfaces, current)
            .map_err(geometry_error)?,
    );
    new_surfaces.extend(
        recompose_internal_solids(
            &record.fill_surfaces,
            &ensuring.additional_ensuring,
            &areas.cut_from_infill,
        )
        .map_err(geometry_error)?,
    );
    Ok(new_surfaces)
}
