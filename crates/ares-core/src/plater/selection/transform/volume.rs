//! Volume-mode helpers for `Selection` transforms: selection box and sphere over selected
//! volumes, `Selection::transform_volume_relative` (`Selection.cpp:3389-3418`) and the
//! volume branch of `Selection::ensure_not_below_bed` (`:3159-3193`).

use std::collections::BTreeMap;

use super::{SelectionFrame, SelectionKey};
use crate::plater::eigen::translation_transform;
use crate::plater::plate_list::{BoundingBox, InstanceKey};
use crate::plater::transformation::get_offset;
use crate::plater::{SINKING_MIN_Z_THRESHOLD, selection};
use crate::{Point3d, Project, ProjectVolumeType, SliceError, Transform3d};

pub(super) fn instance_frame(
    project: &Project,
    key: SelectionKey,
    frame: SelectionFrame,
) -> Transform3d {
    match frame {
        SelectionFrame::Prepare => {
            project.objects()[key.object].instances()[key.instance].transform()
        }
        SelectionFrame::Assemble => project.assemble_transform(key.object, key.instance),
    }
}

fn merge(bbox: &mut BoundingBox, point: Point3d) {
    for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
        bbox.0[axis] = bbox.0[axis].min(value);
        bbox.1[axis] = bbox.1[axis].max(value);
    }
}

/// `Selection::get_bounding_box()` (`Selection.cpp:998-1010`) over the selected volumes:
/// every volume's vertices through its world matrix.
pub(super) fn selection_box(
    project: &Project,
    keys: &[SelectionKey],
    frame: SelectionFrame,
) -> BoundingBox {
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for &key in keys {
        let Some(object) = project.objects().get(key.object) else {
            continue;
        };
        let (Some(instance), Some(volume)) = (
            object.instances().get(key.instance),
            object.volumes().get(key.volume),
        ) else {
            continue;
        };
        let world = instance_frame(project, key, frame).then(volume.transform());
        for vertex in volume.mesh().vertices() {
            merge(&mut bbox, world.transform_point(*vertex));
        }
    }
    bbox
}

/// `Selection::get_bounding_box().center()` (`Selection.cpp:2530`, `m_cache.dragging_center`).
pub(super) fn selection_box_center(
    project: &Project,
    keys: &[SelectionKey],
    frame: SelectionFrame,
) -> [f64; 3] {
    let bbox = selection_box(project, keys, frame);
    std::array::from_fn(|axis| 0.5 * (bbox.0[axis] + bbox.1[axis]))
}

/// `Selection::get_bounding_sphere()` (`Selection.cpp:1207-1236`, `m_cache.rotation_pivot`).
pub(super) fn selection_sphere(
    project: &Project,
    keys: &[SelectionKey],
    frame: SelectionFrame,
) -> ([f64; 3], f64) {
    let mut points = Vec::new();
    for &key in keys {
        let Some(object) = project.objects().get(key.object) else {
            continue;
        };
        let (Some(instance), Some(volume)) = (
            object.instances().get(key.instance),
            object.volumes().get(key.volume),
        ) else {
            continue;
        };
        let world = instance_frame(project, key, frame).then(volume.transform());
        points.extend(volume.mesh().vertices().iter().map(|vertex| {
            let p = world.transform_point(*vertex);
            [p.x as f32, p.y as f32, p.z as f32]
        }));
    }
    crate::plater::min_sphere::bounding_sphere(&points)
}

/// `Selection::transform_volume_relative` (`Selection.cpp:3389-3418`) for a world transform.
pub(super) fn world_volume_transform(
    old_instance: Transform3d,
    old_volume: Transform3d,
    transform: Transform3d,
    world_pivot: [f64; 3],
    independent: bool,
) -> Result<Transform3d, SliceError> {
    let inst_pivot = if independent {
        get_offset(old_volume)
    } else {
        let inverse = old_instance
            .try_inverse_affine()
            .ok_or_else(|| SliceError::InvalidInput("singular instance transform".into()))?;
        let point =
            inverse.transform_point(Point3d::new(world_pivot[0], world_pivot[1], world_pivot[2]));
        [point.x, point.y, point.z]
    };
    let no_offset = old_instance.without_translation();
    let inverse = no_offset
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("singular instance transform".into()))?;
    let trafo = translation_transform(inst_pivot)
        .then(inverse)
        .then(transform)
        .then(no_offset)
        .then(translation_transform(inst_pivot.map(|value| -value)));
    Ok(trafo.then(old_volume))
}

/// The per-key world transform of a volume-mode operation from the pre-edit instance and volume
/// matrices: `T(pivot) · I⁻¹ · transform · I · T(-pivot) · old`.
pub(super) fn volume_transforms(
    project: &Project,
    keys: &[SelectionKey],
    transform: Transform3d,
    world_pivot: [f64; 3],
    independent: impl Fn(usize) -> bool,
    frame: SelectionFrame,
) -> Result<Vec<(SelectionKey, Transform3d)>, SliceError> {
    let mut updates = Vec::with_capacity(keys.len());
    for (index, &key) in keys.iter().enumerate() {
        let object = &project.objects()[key.object];
        let old_instance = instance_frame(project, key, frame);
        let old_volume = object.volumes()[key.volume].transform();
        let updated = world_volume_transform(
            old_instance,
            old_volume,
            transform,
            world_pivot,
            independent(index),
        )?;
        updates.push((key, updated));
    }
    Ok(updates)
}

pub(super) fn apply_volume_transforms(
    project: &mut Project,
    updates: Vec<(SelectionKey, Transform3d)>,
) {
    for (key, transform) in updates {
        project.set_volume_transform(key.object, key.volume, transform);
    }
}

/// The volume branch of `Selection::ensure_not_below_bed` (`Selection.cpp:3159-3193`): every
/// model part's hull maximum Z per instance over the scene; each selected volume of an instance
/// whose top is below `SINKING_MIN_Z_THRESHOLD` shifts its volume offset Z by the difference.
pub(super) fn ensure_not_below_bed_volumes(project: &mut Project, keys: &[SelectionKey]) {
    let mut max_z_by_instance: BTreeMap<InstanceKey, f64> = BTreeMap::new();
    for (object_idx, object) in project.objects().iter().enumerate() {
        if !object
            .volumes()
            .iter()
            .any(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        {
            continue;
        }
        for instance in 0..object.instances().len() {
            let (_, max) = project.instance_bounding_box(object_idx, instance);
            if max[2].is_finite() {
                max_z_by_instance.insert((object_idx, instance), max[2]);
            }
        }
    }
    for &key in keys {
        let Some(&max_z) = max_z_by_instance.get(&(key.object, key.instance)) else {
            continue;
        };
        let shift = SINKING_MIN_Z_THRESHOLD - max_z;
        if shift > 0.0 {
            let old = project.objects()[key.object].volumes()[key.volume].transform();
            let mut rows = *old.as_matrix();
            rows[2][3] += shift;
            project.set_volume_transform(key.object, key.volume, Transform3d::from_rows(rows));
        }
    }
}

/// `Selection::ensure_not_below_bed` (`Selection.cpp:3159-3193`): the volume path for
/// `is_any_volume()`, otherwise the existing instance path.
pub(super) fn ensure_not_below_bed(project: &mut Project, keys: &[SelectionKey], any_volume: bool) {
    if any_volume {
        ensure_not_below_bed_volumes(project, keys);
    } else {
        selection::ensure_not_below_bed(project);
    }
}

/// Translation in the object (model) frame (`transformation_type.instance()`): the displacement
/// adds directly to each selected volume transform's offset.
pub(super) fn translate_volume_object(
    project: &Project,
    keys: &[SelectionKey],
    displacement: [f64; 3],
) -> Vec<(SelectionKey, Transform3d)> {
    keys.iter()
        .map(|&key| {
            let old = project.objects()[key.object].volumes()[key.volume].transform();
            (key, translation_transform(displacement).then(old))
        })
        .collect()
}

/// `Selection::get_bounding_box_in_reference_system` (`Selection.cpp:1130-1206`): every
/// selected volume's transformed convex hull vertex projected onto `axes`, min/max per axis.
pub(super) fn selection_box_along(
    project: &Project,
    keys: &[SelectionKey],
    axes: &[[f64; 3]; 3],
) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::MAX; 3];
    let mut max = [f64::MIN; 3];
    for key in keys {
        let object = &project.objects()[key.object];
        let volume = &object.volumes()[key.volume];
        let world = object.instances()[key.instance]
            .transform()
            .then(volume.transform());
        let mesh = volume.mesh();
        let mut add = |vertex: [f64; 3]| {
            let p = world.transform_point(Point3d::new(vertex[0], vertex[1], vertex[2]));
            for axis in 0..3 {
                let value = axes[axis][0] * p.x + axes[axis][1] * p.y + axes[axis][2] * p.z;
                min[axis] = min[axis].min(value);
                max[axis] = max[axis].max(value);
            }
        };
        if let Some(hull) = mesh.convex_hull_3d() {
            for vertex in &hull.vertices {
                add([
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                ]);
            }
        } else {
            for vertex in mesh.vertices() {
                add([
                    vertex.x as f32 as f64,
                    vertex.y as f32 as f64,
                    vertex.z as f32 as f64,
                ]);
            }
        }
    }
    (min, max)
}
