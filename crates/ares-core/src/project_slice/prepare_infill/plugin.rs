use crate::{
    CancelToken, SliceError,
    geometry::{ExPolygon, Point, Polygon, union_expolygons},
    plugin::{
        FillSurface, HookEdit, HookInput, PluginError, PluginSliceSession, PreparedFillEdit,
        PreparedFillRegion, PreparedInfill, SlicingPipelineStep,
    },
    project_slice::{
        layers::PlannedLayer,
        perimeters::types::{PostPerimeterInputPrintObject, RegionLayerIndex},
        region_slices::RegionSurface,
    },
};

use super::{
    bridge_over_infill::transaction, combine_infill::PreparedPostInfillCombination,
    surface_type_detection::PreparedSurfaceTypeObject,
};

pub(in crate::project_slice) fn run(
    prepared: &mut PreparedPostInfillCombination,
    session: &mut PluginSliceSession,
    cancel: &CancelToken,
) -> Result<(), SliceError> {
    const STEP: SlicingPipelineStep = SlicingPipelineStep::PrepareInfill;
    let external = &prepared.predecessor.predecessor;
    let traversal = &external.predecessor.predecessor;
    session.select(
        &traversal
            .resolved
            .views
            .full
            .process
            .print
            .slicing_pipeline_plugin
            .0,
        traversal
            .project
            .documents()
            .project_settings_raw
            .get("plugins"),
    )?;
    if !session.uses(STEP) {
        return Ok(());
    }

    for object_index in 0..traversal.objects.len() {
        let external = &mut prepared.predecessor.predecessor;
        let traversal = &external.predecessor.predecessor;
        let prelude = &traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let (plan, _, _) = prelude.object.as_parts().0.as_parts();
        let object = &mut external.predecessor.objects[object_index];
        let mut edited = false;
        session.run_step(STEP, cancel, |hook| {
            let regions = project_regions(object, prelude, &plan.layers);
            match hook.run(HookInput::PrepareInfill(PreparedInfill {
                object: object_index,
                coordinate_scale: traversal.scale.factor(),
                regions: &regions,
            }))? {
                HookEdit::Unchanged => Ok(()),
                HookEdit::ReplacePreparedFill(edits) => {
                    edited |= !edits.is_empty();
                    apply_edits(object, prelude, &plan.layers, edits)
                }
            }
        })?;
        if edited {
            transaction::refresh_edited_object(&mut prepared.predecessor, object_index)?;
        }
    }
    Ok(())
}

fn project_regions<'a>(
    object: &'a PreparedSurfaceTypeObject,
    prelude: &PostPerimeterInputPrintObject,
    layers: &[PlannedLayer],
) -> Vec<PreparedFillRegion<'a>> {
    object
        .records
        .iter()
        .zip(&prelude.records)
        .filter_map(|(record, input)| {
            let input = input.as_ref()?;
            let record = record.as_ref()?;
            let layer = &layers[input.current.layer_index];
            Some(PreparedFillRegion {
                layer: input.current.layer_index,
                region: input.current.region_index,
                print_z: layer.print_z,
                slice_z: layer.slice_z,
                height: layer.height,
                surfaces: record
                    .fill_surfaces
                    .iter()
                    .map(|surface| {
                        let (kind, geometry, thickness, thickness_layers, bridge_angle, _) =
                            surface.as_parts();
                        FillSurface {
                            kind,
                            geometry,
                            thickness: (thickness > 0.0).then_some(thickness),
                            thickness_layers,
                            bridge_angle: (bridge_angle >= 0.0).then_some(bridge_angle),
                        }
                    })
                    .collect(),
            })
        })
        .collect()
}

fn apply_edits(
    object: &mut PreparedSurfaceTypeObject,
    prelude: &PostPerimeterInputPrintObject,
    layers: &[PlannedLayer],
    edits: Vec<PreparedFillEdit>,
) -> Result<(), PluginError> {
    let (_, _, regions) = prelude.object.as_parts().0.as_parts();
    for edit in edits {
        let invalid_slot = PluginError::InvalidEdit("no prepared fill for that layer and region");
        if edit.layer >= layers.len() || edit.region >= regions.len() {
            return Err(invalid_slot);
        }
        let slot = prelude.region_layer_record_index(RegionLayerIndex {
            region_index: edit.region,
            layer_index: edit.layer,
        });
        let record = object.records[slot].as_mut().ok_or(invalid_slot)?;
        record.fill_surfaces = edit
            .surfaces
            .into_iter()
            .map(|surface| checked_surface(surface, &layers[..=edit.layer]))
            .collect::<Result<_, _>>()?;
    }
    Ok(())
}

fn checked_surface(
    surface: FillSurface,
    layers: &[PlannedLayer],
) -> Result<RegionSurface, PluginError> {
    let covered = usize::from(surface.thickness_layers);
    if covered == 0 || covered > layers.len() {
        return Err(PluginError::InvalidEdit(
            "surface thickness spans nonexistent layers",
        ));
    }
    if let Some(thickness) = surface.thickness {
        let nominal: f64 = layers[layers.len() - covered..]
            .iter()
            .map(|layer| layer.height)
            .sum();
        if !thickness.is_finite() || thickness <= 0.0 || thickness > nominal + 1.0e-4 {
            return Err(PluginError::InvalidEdit("invalid prepared fill thickness"));
        }
    }
    if surface
        .bridge_angle
        .is_some_and(|angle| !angle.is_finite() || angle < 0.0)
    {
        return Err(PluginError::InvalidEdit(
            "invalid prepared fill bridge angle",
        ));
    }
    validate_polygon(&surface.geometry)?;
    let mut result = RegionSurface::new(surface.kind, surface.geometry);
    result.set_thickness(surface.thickness.unwrap_or(-1.0));
    result.set_thickness_layers(surface.thickness_layers);
    result.set_bridge_angle(surface.bridge_angle.unwrap_or(-1.0));
    Ok(result)
}

fn validate_polygon(geometry: &ExPolygon) -> Result<(), PluginError> {
    let invalid = PluginError::InvalidEdit("invalid prepared fill polygon");
    let normalized =
        union_expolygons(std::slice::from_ref(geometry), &[]).map_err(|_| invalid.clone())?;
    let [normalized] = normalized.as_slice() else {
        return Err(invalid);
    };
    let key = |polygon: &ExPolygon| {
        let mut holes: Vec<_> = polygon.holes().iter().map(ring_key).collect();
        holes.sort_unstable();
        (ring_key(polygon.contour()), holes)
    };
    if key(geometry) != key(normalized) {
        return Err(invalid);
    }
    Ok(())
}

// Clipper can rotate rings and omit collinear boundary samples without changing geometry.
fn ring_key(polygon: &Polygon) -> Vec<Point> {
    let points = polygon.points();
    let n = points.len();
    let mut key: Vec<_> = (0..n)
        .filter_map(|i| {
            let (a, b, c) = (points[(i + n - 1) % n], points[i], points[(i + 1) % n]);
            let (dx, dy) = (
                i128::from(b.x()) - i128::from(a.x()),
                i128::from(b.y()) - i128::from(a.y()),
            );
            let (ex, ey) = (
                i128::from(c.x()) - i128::from(b.x()),
                i128::from(c.y()) - i128::from(b.y()),
            );
            (dx * ey != dy * ex || dx * ex + dy * ey < 0).then_some(b)
        })
        .collect();
    if let Some((first, _)) = key.iter().enumerate().min_by_key(|(_, point)| *point) {
        key.rotate_left(first);
    }
    key
}
