use crate::SliceError;

use super::super::{
    PreparedPostRegions, closing, conical_overhang, pre_closing_unions, region_slices,
    source::PlateInput,
};

pub(super) fn populate_closed_volume(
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

pub(super) fn simplify_post_closing_layer(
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

pub(super) fn prepare_post_painted(
    project: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
    slicedata_load: super::super::slicedata::load::SliceDataAccess<'_>,
    bed_reduction: Option<&dyn Fn([i32; 3], [i32; 3])>,
) -> Result<PreparedPostRegions, SliceError> {
    let mut prepared = prepare_post_conical_overhang(
        project,
        cancel,
        reuse_shared,
        slicedata_load,
        bed_reduction,
    )?;
    cancel.check()?;
    if prepared.loaded.is_some() {
        return Ok(prepared);
    }
    region_slices::painted::apply_project(&mut prepared, cancel)?;
    region_slices::painted::apply_fuzzy_project(&mut prepared, cancel)?;
    Ok(prepared)
}

pub(super) fn prepare_post_conical_overhang(
    project: PlateInput<'_>,
    cancel: &crate::CancelToken,
    reuse_shared: bool,
    slicedata_load: super::super::slicedata::load::SliceDataAccess<'_>,
    bed_reduction: Option<&dyn Fn([i32; 3], [i32; 3])>,
) -> Result<PreparedPostRegions, SliceError> {
    let mut prepared = super::prepare_post_top_empty_layers(
        project,
        cancel,
        reuse_shared,
        slicedata_load,
        bed_reduction,
    )?;
    cancel.check()?;
    if prepared.loaded.is_some() {
        return Ok(prepared);
    }
    conical_overhang::apply_project_conical_overhang(
        &mut prepared.objects,
        &prepared.resolved.objects,
        prepared.scale,
        reuse_shared,
    )?;
    Ok(prepared)
}
