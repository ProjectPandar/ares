// Classic gap extrusion from OrcaSlicer v2.4.2 `PerimeterGenerator.cpp:1604-1624`
// and its reached variable-width, flow, entity, and open-offset helpers.

pub(in crate::project_slice) mod coverage;
mod entity;
pub(super) mod preflight;

mod types;
pub(in crate::project_slice) mod variable_width;

pub(in crate::project_slice) use entity::{GapFillCollection, GapFillEntity};
pub(in crate::project_slice) use types::{
    PreparedGapExtrusionObject, PreparedGapExtrusionRecord, PreparedGapExtrusionSurface,
    PreparedPostClassicGapExtrusion,
};

use crate::{
    SliceError,
    geometry::{ExPolygon, ThickPolyline, difference_ex_polygons},
};

use super::{
    hierarchy::{PreparedHierarchySurface, TopBands},
    materialize::{ExtrusionPath, ExtrusionRole, Point3, Polyline3},
    medial_gap::{
        PreparedMedialGapObject, PreparedMedialGapRecord, PreparedMedialGapSurface,
        PreparedPostClassicMedialGap,
    },
};
use preflight::{ValidatedObject, ValidatedRecord};

const FLOW_ERROR: &str = "Classic variable-width gap flow is invalid";
const GEOMETRY_ERROR: &str =
    "Classic gap-extrusion geometry is outside the supported Clipper range";

pub(in crate::project_slice) fn finish(
    prepared: PreparedPostClassicMedialGap,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicGapExtrusion, SliceError> {
    let scale = prepared.predecessor.scale;
    let validated = preflight::validate(&prepared, scale)?;
    let staged = stage(&prepared, &validated, cancel)?;
    let PreparedPostClassicMedialGap {
        predecessor,
        objects,
    } = prepared;
    let objects = objects
        .into_iter()
        .zip(staged)
        .map(|(source, staged)| move_object(source, staged))
        .collect();
    Ok(PreparedPostClassicGapExtrusion {
        predecessor,
        objects,
    })
}

fn stage(
    prepared: &PreparedPostClassicMedialGap,
    validated: &[ValidatedObject],
    cancel: &crate::CancelToken,
) -> Result<Vec<StagedObject>, SliceError> {
    let scale = prepared.predecessor.scale;
    prepared
        .objects
        .iter()
        .zip(&prepared.predecessor.objects)
        .zip(validated)
        .map(|((source, traversal), validated)| {
            let onion = &traversal.predecessor.predecessor;
            assert_eq!(source.records.len(), onion.records.len());
            assert_eq!(source.records.len(), validated.records.len());
            let records =
                crate::parallel::par_range_map_try(source.records.len(), cancel, |index| {
                    match (
                        &source.records[index],
                        &onion.records[index],
                        &validated.records[index],
                    ) {
                        (None, None, None) => Ok(None),
                        (Some(source), Some(onion), Some(validated)) => {
                            let hierarchy = traversal.predecessor.records[index].as_ref().unwrap();
                            stage_record(source, onion, &hierarchy.surfaces, *validated, scale)
                                .map(Some)
                        }
                        _ => panic!("O14 predecessor record alignment is invariant"),
                    }
                })?;
            Ok(StagedObject { records })
        })
        .collect()
}

fn stage_record(
    source: &PreparedMedialGapRecord,
    onion: &super::onion::ClassicOnionRecord,
    hierarchy: &[PreparedHierarchySurface],
    validated: ValidatedRecord,
    scale: crate::geometry::CoordinateScale,
) -> Result<StagedRecord, SliceError> {
    assert_eq!(source.surfaces.len(), onion.surfaces.len());
    let surfaces = source
        .surfaces
        .iter()
        .zip(&onion.surfaces)
        .enumerate()
        .map(|(i, (source, onion))| {
            assert_eq!(source.source_index, onion.source_index);
            stage_surface(
                source,
                &onion.last,
                hierarchy[i].top_bands.as_ref(),
                validated,
                scale,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(StagedRecord { surfaces })
}

fn stage_surface(
    source: &PreparedMedialGapSurface,
    last: &[ExPolygon],
    bands: Option<&TopBands>,
    validated: ValidatedRecord,
    scale: crate::geometry::CoordinateScale,
) -> Result<StagedSurface, SliceError> {
    let keep = source
        .medial
        .as_ref()
        .map(|medial| retention_mask(&medial.polylines, validated.threshold));
    let retained = source
        .medial
        .as_ref()
        .zip(keep.as_ref())
        .map(|(medial, keep)| {
            medial
                .polylines
                .iter()
                .zip(keep)
                .filter(|(_, keep)| **keep)
                .map(|(polyline, _)| polyline.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let gap_fill = variable_width::convert(&retained, validated.flow, scale)
        .map_err(|_| SliceError::InvalidInput(FLOW_ERROR.to_owned()))?;
    let covered = coverage::covered_polygons(&gap_fill, scale)
        .map_err(|_| SliceError::InvalidInput(GEOMETRY_ERROR.to_owned()))?;
    // PerimeterGenerator.cpp:2021–2024. Printed gaps also consume reclaimed wall area.
    let subtract_gaps = |area: &[ExPolygon]| {
        if retained.is_empty() || area.is_empty() {
            return Ok(area.to_vec());
        }
        difference_ex_polygons(area, &covered)
            .map_err(|_| SliceError::InvalidInput(GEOMETRY_ERROR.to_owned()))
    };
    Ok(StagedSurface {
        keep,
        gap_fill,
        remaining: subtract_gaps(last)?,
        top_bands: match bands {
            Some(bands) => Some(TopBands {
                kept: bands.kept.clone(),
                reclaimed: subtract_gaps(&bands.reclaimed)?,
            }),
            None => None,
        },
    })
}

pub(super) fn retention_mask(polylines: &[ThickPolyline], threshold: f64) -> Vec<bool> {
    polylines
        .iter()
        .map(|polyline| polyline.length() >= threshold)
        .collect()
}

fn move_object(
    source: PreparedMedialGapObject,
    staged: StagedObject,
) -> PreparedGapExtrusionObject {
    let records = source
        .records
        .into_iter()
        .zip(staged.records)
        .map(|(source, staged)| match (source, staged) {
            (None, None) => None,
            (Some(source), Some(staged)) => Some(move_record(source, staged)),
            _ => panic!("O14 staged record alignment is invariant"),
        })
        .collect();
    PreparedGapExtrusionObject { records }
}

fn move_record(
    source: PreparedMedialGapRecord,
    staged: StagedRecord,
) -> PreparedGapExtrusionRecord {
    let surfaces = source
        .surfaces
        .into_iter()
        .zip(staged.surfaces)
        .map(|(source, staged)| move_surface(source, staged))
        .collect();
    PreparedGapExtrusionRecord { surfaces }
}

fn move_surface(
    source: PreparedMedialGapSurface,
    staged: StagedSurface,
) -> PreparedGapExtrusionSurface {
    let medial = match (source.medial, staged.keep) {
        (None, None) => None,
        (Some(mut medial), Some(keep)) => {
            medial.polylines = medial
                .polylines
                .into_iter()
                .zip(keep)
                .filter_map(|(polyline, keep)| keep.then_some(polyline))
                .collect();
            Some(medial)
        }
        _ => panic!("O14 medial alignment is invariant"),
    };
    PreparedGapExtrusionSurface {
        source_index: source.source_index,
        inactive: source.inactive,
        appended: source.appended,
        medial,
        gap_fill: staged.gap_fill,
        remaining: staged.remaining,
        top_bands: staged.top_bands,
    }
}

struct StagedObject {
    records: Vec<Option<StagedRecord>>,
}
struct StagedRecord {
    surfaces: Vec<StagedSurface>,
}
struct StagedSurface {
    keep: Option<Vec<bool>>,
    gap_fill: GapFillCollection,
    remaining: Vec<ExPolygon>,
    top_bands: Option<TopBands>,
}

type VariableWidthFn = fn(
    &[ThickPolyline],
    crate::project_slice::perimeters::types::Flow,
    crate::geometry::CoordinateScale,
) -> Result<GapFillCollection, SliceError>;
const _: VariableWidthFn = variable_width::convert;
