use std::collections::BTreeSet;

use crate::plater::eigen::{scale_transform, translation_transform};
use crate::plater::plate_list::{BoundingBox, InstanceKey};
use crate::plater::selection::{
    SyncRotationType, TransformationType, selection_bounding_box_center,
    synchronize_unselected_instances, unscaled_instance_box_size, world_box_size,
};
use crate::{Point3d, Project, SliceError, Transform3d};

/// `Selection::EMode` for a scaling selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionScaleMode {
    #[default]
    Instance,
    Volume,
}

type VolumeKey = (usize, usize, usize);

/// `Selection::get_bounding_box()` over selected volume meshes (world vertices).
fn volume_selection_box(project: &Project, keys: &BTreeSet<VolumeKey>) -> BoundingBox {
    let mut bbox = ([f64::MAX; 3], [f64::MIN; 3]);
    for &(object, instance, volume) in keys {
        let Some(instance) = project
            .objects()
            .get(object)
            .and_then(|o| o.instances().get(instance))
        else {
            continue;
        };
        let Some(volume) = project
            .objects()
            .get(object)
            .and_then(|o| o.volumes().get(volume))
        else {
            continue;
        };
        let world = instance.transform().then(volume.transform());
        for vertex in volume.mesh().vertices() {
            let p = world.transform_point(*vertex);
            for (axis, value) in [p.x, p.y, p.z].into_iter().enumerate() {
                bbox.0[axis] = bbox.0[axis].min(value);
                bbox.1[axis] = bbox.1[axis].max(value);
            }
        }
    }
    bbox
}

/// `Selection::scale` / `Selection::scale_and_translate` world-relative joint scale
/// (`Selection.cpp:1627-1706`, `transform_instance_relative` :3372, `transform_volume_relative` :3389).
/// Instance mode scales each selected instance around the joint selection box centre and
/// synchronizes the object's other instances; Volume mode scales only the selected volumes.
fn inverse(transform: Transform3d) -> Result<Transform3d, SliceError> {
    transform
        .try_inverse_affine()
        .ok_or_else(|| SliceError::InvalidInput("singular instance transform".into()))
}

pub(crate) fn scale_selection(
    project: &mut Project,
    mode: SelectionScaleMode,
    keys: &BTreeSet<VolumeKey>,
    relative: [f64; 3],
) -> Result<(), SliceError> {
    if keys.is_empty() {
        return Ok(());
    }
    match mode {
        SelectionScaleMode::Instance => {
            let instances: BTreeSet<InstanceKey> = keys.iter().map(|&(o, i, _)| (o, i)).collect();
            let pivot = selection_bounding_box_center(project, &instances);
            let trafo = translation_transform(pivot)
                .then(scale_transform(relative))
                .then(translation_transform(pivot.map(|value| -value)));
            let mut old_transforms = Vec::new();
            for &(object, instance) in &instances {
                let old = project
                    .objects()
                    .get(object)
                    .and_then(|o| o.instances().get(instance))
                    .ok_or_else(|| SliceError::InvalidInput("missing scale instance".into()))?
                    .transform();
                let new_transform = trafo.then(old);
                project.set_instance_transform(object, instance, new_transform);
                let scaling = crate::plater::transformation::scaling_factor(new_transform);
                let placed = &mut project.objects[object].instances[instance];
                let (assemble, offset) = placed
                    .assemble()
                    .unwrap_or((Transform3d::IDENTITY, [0.0; 3]));
                placed.set_assemble((
                    crate::plater::transformation::with_scaling_factor(assemble, scaling),
                    offset,
                ));
                old_transforms.push(((object, instance), old));
            }
            synchronize_unselected_instances(project, &old_transforms, SyncRotationType::General);
        }
        SelectionScaleMode::Volume => {
            let pivot = if keys.len() == 1 {
                None
            } else {
                let box_ = volume_selection_box(project, keys);
                Some(std::array::from_fn::<f64, 3, _>(|axis| {
                    0.5 * (box_.0[axis] + box_.1[axis])
                }))
            };
            let scale = scale_transform(relative);
            for &(object, instance, volume) in keys {
                let inst = project
                    .objects()
                    .get(object)
                    .and_then(|o| o.instances().get(instance))
                    .ok_or_else(|| SliceError::InvalidInput("missing scale instance".into()))?
                    .transform();
                let vol = project
                    .objects()
                    .get(object)
                    .and_then(|o| o.volumes().get(volume))
                    .ok_or_else(|| SliceError::InvalidInput("missing scale volume".into()))?
                    .transform();
                let inst_pivot = match pivot {
                    Some(pivot) => {
                        let inv = inverse(inst)?;
                        let p = inv.transform_point(Point3d::new(pivot[0], pivot[1], pivot[2]));
                        [p.x, p.y, p.z]
                    }
                    None => crate::plater::transformation::get_offset(vol),
                };
                let no_offset = inst.without_translation();
                let inverse = inverse(no_offset)?;
                let trafo = translation_transform(inst_pivot)
                    .then(inverse)
                    .then(scale)
                    .then(no_offset)
                    .then(translation_transform(inst_pivot.map(|value| -value)));
                project.set_volume_transform(object, volume, trafo.then(vol));
            }
        }
    }
    Ok(())
}

/// `Selection::scale_and_translate` for a full instance in world coordinates without a translation
/// (`Selection.cpp:1627-1650`; `scale` `:1475-1478`, `mirror` `:1708-1712`): an absolute factor is
/// made relative through the full unscaled instance box, then applied about the dragging centre
/// (`transform_instance_relative`, `:3364-3372`, `setup_cache`'s centre `:2547`), and the object's
/// other instances are synchronized (`synchronize_unselected_instances(GENERAL)`, `:1693-1697,
/// 3045-3095`; a mirror's flipped handedness takes the same linear sync).
pub(crate) fn scale(
    project: &mut Project,
    key: InstanceKey,
    (scale, transformation_type): ([f64; 3], TransformationType),
) -> Result<(), crate::SliceError> {
    let relative: [f64; 3] = match transformation_type {
        TransformationType::Absolute => {
            let current_size = world_box_size(project, key);
            let original_size = unscaled_instance_box_size(project, key, false);
            std::array::from_fn(|axis| {
                if current_size[axis] > 0.0 {
                    original_size[axis] * scale[axis] / current_size[axis]
                } else {
                    1.0
                }
            })
        }
        TransformationType::Relative => scale,
    };
    let volumes = project.objects()[key.0].volumes().len();
    let keys: BTreeSet<VolumeKey> = (0..volumes).map(|v| (key.0, key.1, v)).collect();
    scale_selection(project, SelectionScaleMode::Instance, &keys, relative)
}
