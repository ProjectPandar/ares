use std::collections::BTreeSet;

use crate::{
    SliceError, SlicerContext,
    geometry::{CoordinateScale, ExPolygon},
    plugin::{
        HookEdit, HookInput, PluginError, SliceEdit, SliceInput, SliceRegion, SlicingPipelineStep,
    },
};

use super::super::prepare_infill::plugin::validate_polygon;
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
            | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                "slice hook requires a slice replacement",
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
) -> Result<(), PluginError> {
    let invalid_slot = PluginError::InvalidEdit("no slice for that layer and region");
    let mut seen = BTreeSet::new();
    let mut staged = Vec::with_capacity(edits.len());
    for edit in edits {
        let Some(region) = object.regions.get(edit.region) else {
            return Err(invalid_slot);
        };
        if edit.layer >= region.layers.len() {
            return Err(invalid_slot);
        }
        if !seen.insert((edit.region, edit.layer)) {
            return Err(PluginError::InvalidEdit(
                "slice slot is edited more than once",
            ));
        }
        let mut surfaces = Vec::with_capacity(edit.polygons.len());
        for polygon in edit.polygons {
            validate_polygon(&polygon, "invalid slice polygon")?;
            surfaces.push(RegionSurface::internal(polygon));
        }
        staged.push((edit.region, edit.layer, surfaces));
    }
    let mut previous = Vec::with_capacity(staged.len());
    for (region, layer, surfaces) in staged {
        let prior = std::mem::replace(&mut object.regions[region].layers[layer].surfaces, surfaces);
        previous.push((region, layer, prior));
    }
    match make_slices(object) {
        Ok(updated) => {
            *lslices = updated;
            Ok(())
        }
        Err(_) => {
            for (region, layer, prior) in previous {
                object.regions[region].layers[layer].surfaces = prior;
            }
            Err(PluginError::InvalidEdit(
                "slice edit produced invalid geometry",
            ))
        }
    }
}
