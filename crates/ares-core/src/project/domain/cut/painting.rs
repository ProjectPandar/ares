use super::super::{Point3d, ProjectVolume, ProjectVolumeType, Transform3d};
use crate::SliceError;
use crate::project::facets_annotation::{FacetsAnnotation, remap_painting_onto};

#[derive(Clone)]
pub(super) struct SavedPainting {
    pub(super) supported: FacetsAnnotation,
    pub(super) seam: FacetsAnnotation,
    pub(super) mmu: FacetsAnnotation,
    pub(super) fuzzy: FacetsAnnotation,
    pub(super) vertices: Vec<[f32; 3]>,
    pub(super) triangles: Vec<[u32; 3]>,
}

pub(super) fn transform_its(vertices: &[Point3d], transform: Transform3d) -> Vec<[f32; 3]> {
    vertices
        .iter()
        .map(|vertex| {
            let point = Point3d::new(
                f64::from(vertex.x as f32),
                f64::from(vertex.y as f32),
                f64::from(vertex.z as f32),
            );
            let point = transform.transform_point(point);
            [point.x as f32, point.y as f32, point.z as f32]
        })
        .collect()
}

pub(super) fn swap_triangle_winding(triangles: &mut [[u32; 3]]) {
    for triangle in triangles {
        triangle.swap(1, 2);
    }
}

pub(super) fn is_paint_target(volume: &ProjectVolume) -> bool {
    volume.volume_type == ProjectVolumeType::ModelPart && volume.cut_connector.is_none()
}

pub(super) fn remap_saved_painting(
    source: &FacetsAnnotation,
    target: &mut FacetsAnnotation,
    painting: &SavedPainting,
    target_vertices: &[[f32; 3]],
    target_triangles: &[[u32; 3]],
) -> Result<(), SliceError> {
    if source.codes.is_empty() {
        return Ok(());
    }
    let result = remap_painting_onto(
        (source, &painting.vertices, &painting.triangles),
        (target_vertices, target_triangles),
        Some(target),
    )?;
    if !result.codes.is_empty() {
        target.set(result);
    }
    Ok(())
}

pub(super) fn restore_volume_paintings(
    volume: &mut ProjectVolume,
    saved: &[SavedPainting],
) -> Result<(), SliceError> {
    let shift = volume
        .paint_origin
        .take()
        .unwrap_or_else(|| Point3d::new(0.0, 0.0, 0.0));
    let target_transform = Transform3d::IDENTITY.pretranslated(shift);
    let target_vertices = transform_its(volume.mesh.vertices(), target_transform);
    let target_triangles = volume.mesh.triangles().to_vec();
    for painting in saved {
        remap_saved_painting(
            &painting.supported,
            &mut volume.mesh.supported_facets,
            painting,
            &target_vertices,
            &target_triangles,
        )?;
        remap_saved_painting(
            &painting.seam,
            &mut volume.mesh.seam_facets,
            painting,
            &target_vertices,
            &target_triangles,
        )?;
        remap_saved_painting(
            &painting.mmu,
            &mut volume.mesh.mmu_segmentation_facets,
            painting,
            &target_vertices,
            &target_triangles,
        )?;
        remap_saved_painting(
            &painting.fuzzy,
            &mut volume.mesh.fuzzy_skin_facets,
            painting,
            &target_vertices,
            &target_triangles,
        )?;
    }
    Ok(())
}
