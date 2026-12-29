//! `Model.cpp:2177-2218,2322-2333,3000-3034`: split painting copy/remap.

use super::super::{ProjectVolume, ProjectVolumeType, remap_painting_spatial};
use super::Component;
use crate::SliceError;

pub(super) fn remap_component_painting(
    source: &ProjectVolume,
    component: &mut Component,
    keep_painting: bool,
) -> Result<(), SliceError> {
    if !keep_painting
        || source.volume_type() != ProjectVolumeType::ModelPart
        || !source.mesh().has_painted_facets()
    {
        return Ok(());
    }
    let source_vertices: Vec<[f32; 3]> = source
        .mesh()
        .vertices()
        .iter()
        .map(|point| [point.x as f32, point.y as f32, point.z as f32])
        .collect();
    // `restore_painting` remaps with translation(init_shift): the split
    // component mesh is centered, so translate it back into the source frame.
    let target_vertices: Vec<[f32; 3]> = component
        .mesh
        .vertices()
        .iter()
        .map(|point| {
            [
                (point.x + component.center.x) as f32,
                (point.y + component.center.y) as f32,
                (point.z + component.center.z) as f32,
            ]
        })
        .collect();
    let source_triangles = source.mesh().triangles();
    let target_triangles = component.mesh.triangles().to_vec();
    let remap = |annotation| {
        remap_painting_spatial(
            annotation,
            &source_vertices,
            source_triangles,
            &target_vertices,
            &target_triangles,
        )
    };
    component.mesh.supported_facets = remap(&source.mesh().supported_facets)?;
    component.mesh.seam_facets = remap(&source.mesh().seam_facets)?;
    component.mesh.mmu_segmentation_facets = remap(&source.mesh().mmu_segmentation_facets)?;
    component.mesh.fuzzy_skin_facets = remap(&source.mesh().fuzzy_skin_facets)?;
    Ok(())
}
