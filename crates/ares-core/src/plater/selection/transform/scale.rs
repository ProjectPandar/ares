//! `Selection::scale_and_translate` (`Selection.cpp:1635-1706`) through
//! `transform_instance_relative` (`:3372-3387`) and `transform_volume_relative` (`:3389-3418`).

use super::volume::{instance_frame, selection_box_center, volume_transforms};
use super::{SelectionFrame, SelectionKey, SelectionMode, SelectionRequest};
use crate::geometry::compute_rotation_scaling;
use crate::plater::CoordinateType;
use crate::plater::coordinates;
use crate::plater::eigen::{scale_transform, translation_transform};
use crate::plater::plate_list::InstanceKey;
use crate::plater::selection::{self, SyncRotationType};
use crate::plater::transformation::{affine, get_offset, linear};
use crate::{Point3d, Project, SliceError};

fn unique_instances(keys: &[SelectionKey]) -> Vec<InstanceKey> {
    let mut instances = Vec::new();
    for key in keys {
        let instance = (key.object, key.instance);
        if !instances.contains(&instance) {
            instances.push(instance);
        }
    }
    instances
}

/// The relative factor after the native absolute scale conversion for a single full instance
/// (`Selection.cpp:1640-1654`): the original unscaled box times the requested scale divided by
/// the current box. Other selections pass the factor as relative.
pub(super) fn relative_factor(
    project: &Project,
    request: &SelectionRequest<'_>,
    factor: [f64; 3],
    coordinates_type: CoordinateType,
    absolute: bool,
) -> [f64; 3] {
    if !absolute || request.mode != SelectionMode::Instance || !request.info.single_full_instance {
        return factor;
    }
    let key = (request.keys[0].object, request.keys[0].instance);
    let (current, original) = match coordinates_type {
        CoordinateType::World => (
            selection::world_box_size(project, key),
            selection::unscaled_instance_box_size(project, key, false),
        ),
        CoordinateType::Object => (
            coordinates::object_box_size(project, key),
            coordinates::local_box_size(project, key),
        ),
    };
    std::array::from_fn(|axis| {
        if current[axis] > 0.0 {
            original[axis] * factor[axis] / current[axis]
        } else {
            1.0
        }
    })
}

/// `Selection::scale_and_translate` world-relative and world-absolute joint scale over the
/// selected volumes (`Selection.cpp:1635-1706`): Instance mode scales each selected instance
/// around the selection box centre and follows with `synchronize_unselected_instances(GENERAL)`;
/// Volume mode scales each selected volume around the box centre, or around its own offset when
/// it is the single selected volume/modifier.
pub(in crate::plater) fn scale_relative(
    project: &mut Project,
    mode: SelectionMode,
    keys: &[SelectionKey],
    relative: [f64; 3],
    frame: SelectionFrame,
) -> Result<(), SliceError> {
    if keys.is_empty() {
        return Ok(());
    }
    match mode {
        SelectionMode::Instance => {
            let pivot = selection_box_center(project, keys, frame);
            let trafo = translation_transform(pivot)
                .then(scale_transform(relative))
                .then(translation_transform(pivot.map(|value| -value)));
            let mut old_transforms = Vec::new();
            for (object, instance) in unique_instances(keys) {
                let old = project.objects()[object].instances()[instance].transform();
                let new_transform = trafo.then(old);
                project.set_instance_transform(object, instance, new_transform);
                project.update_instance_assemble_scaling(object, instance, new_transform);
                old_transforms.push(((object, instance), old));
            }
            selection::synchronize_unselected_instances(
                project,
                &old_transforms,
                SyncRotationType::General,
            );
        }
        SelectionMode::Volume => {
            let single = keys.len() == 1;
            let pivot = if single {
                [0.0; 3]
            } else {
                selection_box_center(project, keys, frame)
            };
            let updates = volume_transforms(
                project,
                keys,
                scale_transform(relative),
                pivot,
                |_| single,
                frame,
            )?;
            super::volume::apply_volume_transforms(project, updates);
        }
    }
    Ok(())
}

/// `Selection::scale_and_translate` in the Instance coordinate system
/// (`Selection.cpp:1663-1678`): each selected instance scales in its own rotation frame about
/// the common dragging centre.
pub(super) fn scale_object(
    project: &mut Project,
    keys: &[SelectionKey],
    relative: [f64; 3],
    frame: SelectionFrame,
) -> Result<(), SliceError> {
    let center = selection_box_center(project, keys, frame);
    let mut old_transforms = Vec::new();
    for (object, instance) in unique_instances(keys) {
        let key = (object, instance);
        let old = project.objects()[object].instances()[instance].transform();
        let offset = get_offset(old);
        let world_pivot = std::array::from_fn(|axis| center[axis] - offset[axis]);
        let Some(inverse) = old.without_translation().try_inverse_affine() else {
            return Err(SliceError::InvalidInput(
                "singular instance transform".into(),
            ));
        };
        let point =
            inverse.transform_point(Point3d::new(world_pivot[0], world_pivot[1], world_pivot[2]));
        let local_pivot = [point.x, point.y, point.z];
        let (rotation, inst_scale) = compute_rotation_scaling(linear(old));
        let scale_trafo = affine(inst_scale, [0.0; 3]).then(scale_transform(relative));
        let edited = translation_transform(world_pivot)
            .then(translation_transform(offset))
            .then(affine(rotation, [0.0; 3]))
            .then(scale_trafo)
            .then(translation_transform(local_pivot.map(|value| -value)));
        project.set_instance_transform(object, instance, edited);
        project.update_instance_assemble_scaling(object, instance, edited);
        old_transforms.push((key, old));
    }
    selection::synchronize_unselected_instances(
        project,
        &old_transforms,
        SyncRotationType::General,
    );
    Ok(())
}

/// `Selection::scale_and_translate` in the Instance coordinate system for Volume mode
/// (`Selection.cpp:1681-1700`): a single volume/modifier scales about its own offset
/// (`set_independent`); several volumes scale around the dragging centre mapped through the
/// instance matrix, both in the model frame.
pub(super) fn scale_volume_object(
    project: &mut Project,
    keys: &[SelectionKey],
    relative: [f64; 3],
    frame: SelectionFrame,
) -> Result<(), SliceError> {
    let single = keys.len() == 1;
    let center = (keys.len() > 1).then(|| selection_box_center(project, keys, frame));
    let transform = scale_transform(relative);
    let mut updates = Vec::with_capacity(keys.len());
    for &key in keys {
        let object = &project.objects()[key.object];
        let old_instance = instance_frame(project, key, frame);
        let old_volume = object.volumes()[key.volume].transform();
        let pivot = if single {
            get_offset(old_volume)
        } else {
            let center = center.expect("several volumes");
            let Some(inverse) = old_instance.try_inverse_affine() else {
                return Err(SliceError::InvalidInput(
                    "singular instance transform".into(),
                ));
            };
            let point = inverse.transform_point(Point3d::new(center[0], center[1], center[2]));
            [point.x, point.y, point.z]
        };
        let trafo = translation_transform(pivot)
            .then(transform)
            .then(translation_transform(pivot.map(|value| -value)));
        updates.push((key, trafo.then(old_volume)));
    }
    super::volume::apply_volume_transforms(project, updates);
    Ok(())
}
