//! Modifier pruning for separate planar cut results (`CutUtils.cpp:386-402`).

use super::super::{ProjectInstance, ProjectVolume, ProjectVolumeType, Transform3d};

type Bounds = ([f64; 3], [f64; 3]);

pub(super) fn prune_extra_modifiers(instance: &ProjectInstance, volumes: &mut Vec<ProjectVolume>) {
    let instance_matrix = instance.transform();
    let Some(object_bounds) = model_parts_bounds(instance_matrix, volumes) else {
        return;
    };
    volumes.retain(|volume| {
        if volume.volume_type == ProjectVolumeType::ModelPart || volume.cut_connector.is_some() {
            return true;
        }
        let bounds = volume_bounds(instance_matrix.then(volume.transform), volume);
        bounds_intersect(object_bounds, bounds)
    });
}

fn model_parts_bounds(matrix: Transform3d, volumes: &[ProjectVolume]) -> Option<Bounds> {
    let mut bounds = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    let mut any = false;
    for volume in volumes
        .iter()
        .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
    {
        any |= merge_volume_bounds(&mut bounds, matrix.then(volume.transform), volume);
    }
    any.then_some(bounds)
}

fn volume_bounds(matrix: Transform3d, volume: &ProjectVolume) -> Bounds {
    let mut bounds = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    merge_volume_bounds(&mut bounds, matrix, volume);
    bounds
}

fn merge_volume_bounds(bounds: &mut Bounds, matrix: Transform3d, volume: &ProjectVolume) -> bool {
    let mut any = false;
    for &vertex in volume.mesh.vertices() {
        let point = matrix.transform_point(vertex);
        bounds.0[0] = bounds.0[0].min(point.x);
        bounds.0[1] = bounds.0[1].min(point.y);
        bounds.0[2] = bounds.0[2].min(point.z);
        bounds.1[0] = bounds.1[0].max(point.x);
        bounds.1[1] = bounds.1[1].max(point.y);
        bounds.1[2] = bounds.1[2].max(point.z);
        any = true;
    }
    any
}

fn bounds_intersect(a: Bounds, b: Bounds) -> bool {
    (0..3).all(|axis| a.0[axis] < b.1[axis] && a.1[axis] > b.0[axis])
}
