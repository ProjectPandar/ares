use crate::{
    SliceError, SlicerContext,
    geometry::{CoordinateScale, ExPolygon},
    plugin::{HookEdit, HookInput, SliceEdit, SliceInput, SliceRegion, SlicingPipelineStep},
};

use super::super::slice_ordering::make_slices;
use super::{PostRegionPrintObject, RegionSurface};

pub(super) fn run_slice_hook(
    object_index: usize,
    object: &mut PostRegionPrintObject,
    lslices: &mut Vec<Vec<ExPolygon>>,
    scale: CoordinateScale,
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    const STEP: SlicingPipelineStep = SlicingPipelineStep::Slice;
    if !context.uses_plugin_step(STEP) {
        return Ok(());
    }
    context.run_plugin_step(STEP, |hook, options| {
        let input_regions = slice_regions(object);
        let edit = hook.run(
            HookInput::Slice(SliceInput {
                object: object_index,
                coordinate_scale: scale.factor(),
                regions: &input_regions,
            }),
            options,
        )?;
        match edit {
            HookEdit::Unchanged => Ok(()),
            HookEdit::ReplaceSlices(edits) => apply_slice_edits(object, lslices, edits),
            HookEdit::ReplacePreparedFill(_)
            | HookEdit::ReplacePerimeters(_)
            | HookEdit::ReplaceGCode(_) => Err(crate::plugin::PluginError::InvalidEdit(
                "prepared fill edit is invalid at the slice step",
            )),
        }
    })
}

fn slice_regions(object: &PostRegionPrintObject) -> Vec<SliceRegion> {
    let (plan, _, regions) = object.as_parts();
    regions
        .iter()
        .flat_map(|region| {
            region
                .layers
                .iter()
                .enumerate()
                .map(|(layer, layer_data)| SliceRegion {
                    layer,
                    region: region.id,
                    print_z: plan.layers[layer].print_z,
                    slice_z: plan.layers[layer].slice_z,
                    height: plan.layers[layer].height,
                    polygons: layer_data
                        .surfaces
                        .iter()
                        .map(|surface| surface.as_parts().1.clone())
                        .collect(),
                })
        })
        .collect()
}

fn apply_slice_edits(
    object: &mut PostRegionPrintObject,
    lslices: &mut Vec<Vec<ExPolygon>>,
    edits: Vec<SliceEdit>,
) -> Result<(), crate::plugin::PluginError> {
    let invalid_slot =
        crate::plugin::PluginError::InvalidEdit("no slice for that layer and region");
    for edit in edits {
        let Some(region) = object.regions.get_mut(edit.region) else {
            return Err(invalid_slot);
        };
        let Some(layer) = region.layers.get_mut(edit.layer) else {
            return Err(invalid_slot);
        };
        layer.surfaces = edit
            .polygons
            .into_iter()
            .map(RegionSurface::internal)
            .collect();
    }
    *lslices = make_slices(object).map_err(|_| {
        crate::plugin::PluginError::InvalidEdit("slice edit produced invalid geometry")
    })?;
    Ok(())
}
