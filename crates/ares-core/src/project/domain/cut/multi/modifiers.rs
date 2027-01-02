use super::super::{
    CutPartSelection, ProjectInstance, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
};
use super::modifier_volume;
use crate::CutPlacementChoice;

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
        intersects(object_bounds, bounds)
    });
}

fn model_parts_bounds(matrix: Transform3d, volumes: &[ProjectVolume]) -> Option<Bounds> {
    let mut bounds: Option<Bounds> = None;
    for volume in volumes
        .iter()
        .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
    {
        let next = volume_bounds(matrix.then(volume.transform), volume);
        bounds = Some(match bounds {
            Some(previous) => (
                std::array::from_fn(|axis| previous.0[axis].min(next.0[axis])),
                std::array::from_fn(|axis| previous.1[axis].max(next.1[axis])),
            ),
            None => next,
        });
    }
    bounds.filter(|bounds| bounds.0[0].is_finite())
}

pub(in crate::project::domain::cut) type Bounds = ([f64; 3], [f64; 3]);

pub(in crate::project::domain::cut) fn volume_bounds(
    matrix: Transform3d,
    volume: &ProjectVolume,
) -> Bounds {
    let mut bounds = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for vertex in volume.mesh.vertices() {
        let point = matrix.transform_point(*vertex);
        bounds.0[0] = bounds.0[0].min(point.x);
        bounds.0[1] = bounds.0[1].min(point.y);
        bounds.0[2] = bounds.0[2].min(point.z);
        bounds.1[0] = bounds.1[0].max(point.x);
        bounds.1[1] = bounds.1[1].max(point.y);
        bounds.1[2] = bounds.1[2].max(point.z);
    }
    bounds
}

pub(in crate::project::domain::cut) fn intersects(a: Bounds, b: Bounds) -> bool {
    (0..3).all(|axis| a.0[axis] < b.1[axis] && a.1[axis] > b.0[axis])
}

pub(super) fn merged_bounds(bounds: Option<Bounds>, next: Bounds) -> Bounds {
    let Some(previous) = bounds else {
        return next;
    };
    (
        std::array::from_fn(|axis| previous.0[axis].min(next.0[axis])),
        std::array::from_fn(|axis| previous.1[axis].max(next.1[axis])),
    )
}

pub(super) fn volumes_bounds(volumes: &[ProjectVolume], matrix: Transform3d) -> Option<Bounds> {
    let bounds = volumes.iter().fold(None, |bounds, volume| {
        Some(merged_bounds(
            bounds,
            volume_bounds(matrix.then(volume.transform), volume),
        ))
    })?;
    bounds.0[0].is_finite().then_some(bounds)
}

/// `distribute_modifiers_from_object` (`CutUtils.cpp:394-420`) for `perform_by_contour`.
pub(in crate::project::domain::cut) fn distribute_modifiers(
    volumes: &[ProjectVolume],
    parts: &[CutPartSelection],
    instance_matrix: Transform3d,
    upper: &mut Vec<ProjectVolume>,
    lower: &mut Vec<ProjectVolume>,
) {
    let upper_bounds = volumes_bounds(upper, instance_matrix);
    let lower_bounds = volumes_bounds(lower, instance_matrix);
    for (volume, part) in volumes.iter().zip(parts) {
        if !part.is_modifier {
            continue;
        }
        let bounds = volume_bounds(instance_matrix.then(volume.transform), volume);
        if upper_bounds.is_some_and(|upper| intersects(upper, bounds)) {
            upper.push(volume.clone());
        }
        if lower_bounds.is_some_and(|lower| intersects(lower, bounds)) {
            lower.push(volume.clone());
        }
    }
}

pub(in crate::project::domain::cut) fn modifier_sides(
    placements: Option<[Option<CutPlacementChoice>; 2]>,
    (min_z, max_z): (f64, f64),
) -> (bool, bool) {
    let Some(placements) = placements else {
        return (true, false);
    };
    let crossed = min_z <= 0.0 && max_z >= 0.0;
    (
        placements[0].is_some() && (min_z >= 0.0 || crossed),
        placements[1].is_some() && (max_z <= 0.0 || crossed),
    )
}

pub(in crate::project::domain::cut) fn attach_modifiers(
    object: &ProjectObject,
    (source_matrix, upper_bounds, lower_bounds): (Transform3d, Bounds, Bounds),
    (mut upper, mut lower): (Vec<ProjectVolume>, Vec<ProjectVolume>),
    mut next_id: u32,
) -> (Vec<ProjectVolume>, Vec<ProjectVolume>) {
    for volume in &object.volumes {
        if volume.volume_type == ProjectVolumeType::ModelPart {
            continue;
        }
        let bounds = volume_bounds(source_matrix.then(volume.transform), volume);
        if intersects(upper_bounds, bounds) {
            upper.push(modifier_volume(volume, next_id, volume.transform));
            next_id += 1;
        }
        if intersects(lower_bounds, bounds) {
            lower.push(modifier_volume(volume, next_id, volume.transform));
            next_id += 1;
        }
    }
    (upper, lower)
}
