use crate::SliceError;
use crate::geometry::{Coord, CoordinateScale};
use crate::project::effective_config::types::ResolvedProjectObject;
use crate::project_slice::perimeters::{
    classic::{
        ClassicPreludeRecord,
        traversal::{ClassicTraversalRecord, PendingPathBranch},
    },
    types::PerimeterInputRecord,
};

use super::super::ConvertedObject;

pub(super) fn flow_coord(scale: CoordinateScale, value: f32) -> Result<Coord, SliceError> {
    let mm = f64::from(value);
    scale.checked_scale(mm).ok_or_else(|| {
        SliceError::InvalidInput(
            "slicedata flow coordinate is outside the supported range".to_owned(),
        )
    })?;
    Ok((mm / scale.factor()) as Coord)
}

pub(super) fn prelude_record(
    record: &PerimeterInputRecord,
    scale: CoordinateScale,
) -> Result<ClassicPreludeRecord, SliceError> {
    let spacing = flow_coord(scale, record.perimeter_flow.spacing)?;
    let external_width = flow_coord(scale, record.ext_perimeter_flow.width)?;
    let external_spacing = flow_coord(scale, record.ext_perimeter_flow.spacing)?;
    Ok(ClassicPreludeRecord {
        spiral_mode: record.spiral_mode,
        perimeter_width: flow_coord(scale, record.perimeter_flow.width)?,
        perimeter_spacing: spacing,
        external_width,
        external_spacing,
        external_to_internal_spacing: external_spacing,
        solid_infill_spacing: flow_coord(scale, record.solid_infill_flow.spacing)?,
        minimum_spacing: spacing.min(external_spacing),
        external_minimum_spacing: external_spacing,
        smaller_external_minimum_spacing: external_spacing,
        has_gap_fill: false,
        detect_thin_wall: false,
        ext_perimeter_flow: record.ext_perimeter_flow,
        smaller_external_flow: record.ext_perimeter_flow,
        printable_lower_slices: None,
        lower_slices_polygons: Vec::new(),
        lower_polygons_series: Vec::new(),
        external_lower_polygons_series: Vec::new(),
        smaller_external_lower_polygons_series: Vec::new(),
        surface_simplify_resolution: 0.0,
        counterbore_fill: Vec::new(),
        surfaces: Vec::new(),
    })
}

pub(super) fn traversal_record(
    record: &PerimeterInputRecord,
    resolved: &ResolvedProjectObject,
    object: &ConvertedObject,
    scale: CoordinateScale,
    raft_layers: i32,
) -> Result<ClassicTraversalRecord, SliceError> {
    let region = resolved
        .all_regions
        .get(record.current.region_index)
        .ok_or_else(|| {
            SliceError::InvalidInput("loaded perimeter region index is out of range".to_owned())
        })?;
    let layer = object
        .layers
        .get(record.current.layer_index)
        .ok_or_else(|| {
            SliceError::InvalidInput("loaded perimeter layer index is out of range".to_owned())
        })?;
    Ok(ClassicTraversalRecord {
        surfaces: Vec::new(),
        layer_index: record.current.layer_index,
        layer_id: record.layer_id,
        layer_height: record.layer_height,
        slice_z: layer.slice_z,
        fuzzy_skin: crate::project_slice::perimeters::arachne::fuzzy::Regions::empty(),
        overhang_flow: record.overhang_flow,
        ext_perimeter_flow: record.ext_perimeter_flow,
        scale,
        branch: PendingPathBranch::from_operands(
            region.detect_overhang_wall.0,
            record.layer_id,
            raft_layers,
        ),
    })
}
