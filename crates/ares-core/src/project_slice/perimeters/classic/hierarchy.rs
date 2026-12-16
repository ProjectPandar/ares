mod materialize;
mod nest;
mod reduction;
mod types;

pub(in crate::project_slice) use types::{
    PerimeterGeneratorLoop, PostClassicHierarchyPrintObject, PreparedHierarchySurface,
    PreparedPostClassicHierarchy,
};

use super::onion::{PostClassicOnionPrintObject, PreparedPostClassicOnion};
use types::ClassicHierarchyRecord;
pub(super) use types::TopBands;

pub(super) fn finish(
    prepared: PreparedPostClassicOnion,
    cancel: &crate::CancelToken,
) -> Result<PreparedPostClassicHierarchy, crate::SliceError> {
    let PreparedPostClassicOnion {
        project,
        resolved,
        config_block,
        scale,
        objects,
    } = prepared;
    let objects = objects
        .into_iter()
        .map(|predecessor| {
            let records = prepare_object(&predecessor, scale, cancel)?;
            Ok(PostClassicHierarchyPrintObject {
                predecessor,
                records,
            })
        })
        .collect::<Result<Vec<_>, crate::SliceError>>()?;
    Ok(PreparedPostClassicHierarchy {
        project,
        resolved,
        config_block,
        scale,
        objects,
    })
}

fn prepare_object(
    predecessor: &PostClassicOnionPrintObject,
    scale: crate::geometry::CoordinateScale,
    cancel: &crate::CancelToken,
) -> Result<Vec<Option<ClassicHierarchyRecord>>, crate::SliceError> {
    crate::parallel::par_range_map_try(predecessor.records.len(), cancel, |index| {
        let Some(record) = &predecessor.records[index] else {
            return Ok(None);
        };
        let split = predecessor.predecessor.records[index].as_ref().unwrap();
        let prelude = predecessor.predecessor.predecessor.records[index]
            .as_ref()
            .unwrap();
        let surfaces = record
            .surfaces
            .iter()
            .enumerate()
            .map(|(i, surface)| {
                let mut loops = materialize::materialize(
                    surface.effective_loop_number,
                    &surface.shells,
                    &surface.thin_wall_holes,
                    &surface.narrow_wall_holes,
                );
                let top_bands = split.surfaces[i]
                    .one_wall_top_region
                    .as_deref()
                    .map(|region| reduction::reduce(&mut loops, region, prelude, scale))
                    .transpose()?;
                let nested = nest::nest(loops);
                Ok(PreparedHierarchySurface {
                    source_index: surface.source_index,
                    roots: nested.roots,
                    remaining_contours: nested.contours,
                    remaining_holes: nested.holes,
                    top_bands,
                })
            })
            .collect::<Result<Vec<_>, crate::SliceError>>()?;
        Ok(Some(ClassicHierarchyRecord { surfaces }))
    })
}
