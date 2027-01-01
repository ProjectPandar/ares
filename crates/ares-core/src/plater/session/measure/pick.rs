//! Per-volume partition cache construction and feature picking.

use super::*;
use crate::measure::{SurfaceFeature, SurfaceFeatureType, Vec3};
use crate::plater::selection::{SelectionKey, instance_frame};

pub(super) fn build_cache(
    project: &crate::Project,
    key: VolumeKey,
    frame: SelectionFrame,
) -> Result<VolumeCache, SliceError> {
    let object = project
        .objects()
        .get(key.0)
        .ok_or_else(|| SliceError::InvalidInput(format!("no object {}", key.0)))?;
    if key.1 >= object.instances().len() {
        return Err(SliceError::InvalidInput(format!(
            "no instance {} of object {}",
            key.1, key.0
        )));
    }
    let volume = object.volumes().get(key.2).ok_or_else(|| {
        SliceError::InvalidInput(format!("no volume {} of object {}", key.2, key.0))
    })?;
    let world = instance_frame(
        project,
        SelectionKey {
            object: key.0,
            volume: key.2,
            instance: key.1,
        },
        frame,
    )
    .then(volume.transform());
    let base = world.without_translation();
    let determinant = world.linear_determinant();
    let mesh = volume.mesh();
    let vertices: Vec<Point3d> = mesh
        .vertices()
        .iter()
        .map(|&vertex| {
            let p = base.transform_point(vertex);
            Point3d::new(
                f64::from(p.x as f32),
                f64::from(p.y as f32),
                f64::from(p.z as f32),
            )
        })
        .collect();
    let mut triangles = mesh.triangles().to_vec();
    if determinant < 0.0 {
        for tri in &mut triangles {
            tri.swap(1, 2);
        }
    }
    Ok(VolumeCache {
        measuring: Measuring::new_owned(vertices, triangles),
        base,
        world,
    })
}

pub(super) fn feature_at(
    cache: &mut VolumeCache,
    face: usize,
    world_point: Vec3,
    only_select_plane: bool,
) -> Result<(Option<SurfaceFeature>, Option<PlaneOverlay>), SliceError> {
    let world_inv = cache
        .world
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("measure world transform is singular".into()))?;
    let base_inv = cache
        .base
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("measure base transform is singular".into()))?;
    let local_world = world_inv.transform_point(Point3d::new(
        world_point.0[0],
        world_point.0[1],
        world_point.0[2],
    ));
    let point = cache.base.transform_point(local_world);
    let point = Vec3::new(point.x, point.y, point.z);
    let feature_tran = cache.world.then(base_inv);
    let Some(mut feature) =
        cache
            .measuring
            .get_feature(face, point, feature_tran, only_select_plane)
    else {
        return Ok((None, None));
    };
    let mut overlay: Option<PlaneOverlay> = None;
    if feature.get_type() == SurfaceFeatureType::Plane {
        let plane_idx = feature.get_plane().0 as usize;
        let world_features: Vec<SurfaceFeature> = cache
            .measuring
            .get_plane_features(plane_idx)
            .iter()
            .cloned()
            .map(|mut local| {
                local.translate_transform(feature_tran);
                local
            })
            .collect();
        feature.world_tran = feature_tran;
        feature.world_plane_features = Some(Arc::new(world_features));
        let to_world = |v: Vec3| {
            let p = feature_tran.transform_point(Point3d::new(v.0[0], v.0[1], v.0[2]));
            Vec3::new(p.x, p.y, p.z)
        };
        let outline = cache
            .measuring
            .plane_borders(plane_idx)
            .iter()
            .map(|border| border.iter().map(|&v| to_world(v)).collect())
            .collect();
        let vertices = cache.measuring.vertices();
        let triangles = cache
            .measuring
            .get_plane_triangle_indices(plane_idx)
            .iter()
            .map(|&tri_index| {
                cache.measuring.triangles()[tri_index as usize].map(|index| {
                    to_world(Vec3::new(
                        vertices[index as usize].x,
                        vertices[index as usize].y,
                        vertices[index as usize].z,
                    ))
                })
            })
            .collect();
        overlay = Some(PlaneOverlay { outline, triangles });
    }
    Ok((Some(feature), overlay))
}
