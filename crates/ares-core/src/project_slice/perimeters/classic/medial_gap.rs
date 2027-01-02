// Classic gap medial axis from OrcaSlicer v2.4.2
// `PerimeterGenerator.cpp:1586`, `ExPolygon.cpp:261-369`, and
// `Geometry/MedialAxis.cpp:458-707`.

mod types;

pub(in crate::project_slice) use types::{
    MedialGapDomain, PreparedMedialGapObject, PreparedMedialGapRecord, PreparedMedialGapSurface,
    PreparedPostClassicMedialGap,
};

use crate::{
    SliceError,
    geometry::{CoordinateScale, ThickPolyline, medial_axis},
};

use super::gap_domain::{
    PreparedGapDomainObject, PreparedGapDomainRecord, PreparedGapDomainSurface,
    PreparedPostClassicGapDomain,
};

const VORONOI_ERROR: &str = "Classic medial-axis Voronoi construction failed";

pub(in crate::project_slice) fn finish(
    prepared: PreparedPostClassicGapDomain,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicMedialGap, SliceError> {
    let staged = stage(&prepared, cancel)?;
    let PreparedPostClassicGapDomain {
        predecessor,
        objects,
    } = prepared;
    let objects = objects
        .into_iter()
        .zip(staged)
        .map(|(source, staged)| move_object(source, staged))
        .collect();
    Ok(PreparedPostClassicMedialGap {
        predecessor,
        objects,
    })
}

fn stage(
    prepared: &PreparedPostClassicGapDomain,
    cancel: &crate::CancelToken,
) -> Result<Vec<StagedObject>, SliceError> {
    let scale = prepared.predecessor.scale;
    prepared
        .objects
        .iter()
        .map(|object| {
            let records =
                crate::parallel::par_range_map_try(object.records.len(), cancel, |index| {
                    object.records[index]
                        .as_ref()
                        .map(|record| stage_record(record, scale))
                        .transpose()
                })?;
            Ok(StagedObject { records })
        })
        .collect()
}

fn stage_record(
    record: &PreparedGapDomainRecord,
    scale: CoordinateScale,
) -> Result<StagedRecord, SliceError> {
    let surfaces = record
        .surfaces
        .iter()
        .map(|surface| stage_surface(surface, scale))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(StagedRecord { surfaces })
}

fn stage_surface(
    surface: &PreparedGapDomainSurface,
    scale: CoordinateScale,
) -> Result<StagedSurface, SliceError> {
    let polylines = surface
        .pre_medial
        .as_ref()
        .map(|domain| {
            let mut output = Vec::new();
            for expolygon in &domain.expolygons {
                output.extend(
                    medial_axis(expolygon, domain.min, domain.max, scale)
                        .map_err(|_| SliceError::InvalidInput(VORONOI_ERROR.to_owned()))?,
                );
            }
            Ok::<_, SliceError>(output)
        })
        .transpose()?;
    Ok(StagedSurface { polylines })
}

fn move_object(source: PreparedGapDomainObject, staged: StagedObject) -> PreparedMedialGapObject {
    let records = source
        .records
        .into_iter()
        .zip(staged.records)
        .map(|(source, staged)| match (source, staged) {
            (Some(source), Some(staged)) => Some(move_record(source, staged)),
            (None, None) => None,
            _ => panic!("O13 staged record alignment is invariant"),
        })
        .collect();
    PreparedMedialGapObject { records }
}

fn move_record(source: PreparedGapDomainRecord, staged: StagedRecord) -> PreparedMedialGapRecord {
    let surfaces = source
        .surfaces
        .into_iter()
        .zip(staged.surfaces)
        .map(|(source, staged)| move_surface(source, staged))
        .collect();
    PreparedMedialGapRecord { surfaces }
}

fn move_surface(
    source: PreparedGapDomainSurface,
    staged: StagedSurface,
) -> PreparedMedialGapSurface {
    let medial = match (source.pre_medial, staged.polylines) {
        (Some(predecessor), Some(polylines)) => Some(MedialGapDomain {
            predecessor,
            polylines,
        }),
        (None, None) => None,
        _ => panic!("O13 staged surface alignment is invariant"),
    };
    PreparedMedialGapSurface {
        source_index: source.source_index,
        inactive: source.inactive,
        appended: source.appended,
        medial,
    }
}

struct StagedObject {
    records: Vec<Option<StagedRecord>>,
}

struct StagedRecord {
    surfaces: Vec<StagedSurface>,
}

struct StagedSurface {
    polylines: Option<Vec<ThickPolyline>>,
}
