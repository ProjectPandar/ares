//! What follows a `Selection` edit on the plater: an object's other instances and the bed limit.
//! See `docs/architecture/2026-12-23-plater-instance-sync.md`.

use std::collections::BTreeSet;

use super::{
    SINKING_Z_THRESHOLD, auto_drop, instance_bounding_box, instance_transform, model_parts,
};
use crate::plater::plate_list::InstanceKey;
use crate::plater::session::keys;
use crate::plater::transformation::{get_offset, synchronized, with_offset};
use crate::{Project, Transform3d};

/// `SINKING_MIN_Z_THRESHOLD` (`Model.hpp:1968`).
const SINKING_MIN_Z_THRESHOLD: f64 = 0.05;

/// `Selection::SyncRotationType` without `RESET`.
#[derive(Clone, Copy)]
pub(in crate::plater) enum SyncRotationType {
    /// Only the height.
    None,
    /// The height and the change of the linear part.
    General,
}

/// `Selection::synchronize_unselected_instances` (`Selection.cpp:3045-3099`):
/// the unselected instances of each selected object follow its first selected
/// instance. `selected` holds each selected instance's transform before the edit.
pub(in crate::plater) fn synchronize_unselected_instances(
    project: &mut Project,
    selected: &[(InstanceKey, Transform3d)],
    sync: SyncRotationType,
) {
    let mut done: BTreeSet<InstanceKey> = selected.iter().map(|&(key, _)| key).collect();
    for &(key, old) in selected {
        let current = instance_transform(project, key);
        for sibling in 0..project.objects()[key.0].instances().len() {
            if !done.insert((key.0, sibling)) {
                continue;
            }
            let old_sibling = instance_transform(project, (key.0, sibling));
            let transform = match sync {
                SyncRotationType::None => {
                    let [x, y, _] = get_offset(old_sibling);
                    with_offset(old_sibling, [x, y, get_offset(current)[2]])
                }
                SyncRotationType::General => synchronized(old_sibling, old, current),
            };
            project.set_instance_transform(key.0, sibling, transform);
        }
    }
}

/// `Selection::ensure_not_below_bed` (`Selection.cpp:3159-3193`) without
/// selected parts: an instance whose model parts all end below the threshold
/// is raised to it.
pub(in crate::plater) fn ensure_not_below_bed(project: &mut Project) {
    for key in keys(project) {
        if model_parts(project, key.0).next().is_none() {
            continue;
        }
        let max_z = instance_bounding_box(project, key).1[2];
        if max_z < SINKING_MIN_Z_THRESHOLD {
            let transform = instance_transform(project, key);
            let [x, y, z] = get_offset(transform);
            let raised = with_offset(transform, [x, y, z + SINKING_MIN_Z_THRESHOLD - max_z]);
            project.set_instance_transform(key.0, key.1, raised);
        }
    }
}

/// `ModelObject::ensure_on_bed(true)` (`Model.cpp:1896-1921`): the height of the first instance
/// moves every instance. One model part goes to the bed unless it sinks into it; several only
/// come up from below it.
pub(in crate::plater) fn ensure_on_bed(project: &mut Project, object: usize) {
    if !auto_drop(project, (object, 0)) {
        return;
    }
    let (min, max) = instance_bounding_box(project, (object, 0));
    let shift = if model_parts(project, object).count() == 1 {
        if min[2] < SINKING_Z_THRESHOLD && max[2] >= 0.0 {
            return;
        }
        -min[2]
    } else {
        if max[2] >= SINKING_MIN_Z_THRESHOLD {
            return;
        }
        SINKING_MIN_Z_THRESHOLD - max[2]
    };
    for instance in 0..project.objects()[object].instances().len() {
        let transform = instance_transform(project, (object, instance));
        let [x, y, z] = get_offset(transform);
        project.set_instance_transform(object, instance, with_offset(transform, [x, y, z + shift]));
    }
}
