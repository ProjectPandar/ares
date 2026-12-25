//! Part snapshots, and the volumes a paste adds to and a deletion takes from an object
//! (`Selection.cpp:2113-2162`, `:3224-3291`; `ModelObject::delete_volume`, `sort_volumes`,
//! `Model.cpp:1457-1552`).

use super::clipboard_object::with_offset;
use super::{Point3d, Project, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d};
use crate::{SliceError, project::PreciseSeamType};

/// Where parts from another file or instance matrix go: the offset becomes
/// `(offset - center) + target` (`Selection.cpp:3275`).
pub(crate) struct PartPlacement {
    pub(crate) center: [f64; 3],
    pub(crate) target: [f64; 3],
}

/// `ModelVolumeType` with the strong precise seams before the weak ones.
fn volume_sort_key(volume: &ProjectVolume) -> u8 {
    if let Some(seam) = volume.precise_seam {
        return match seam {
            PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right => 6,
            PreciseSeamType::Enforced | PreciseSeamType::Blocked | PreciseSeamType::Neutral => 9,
        };
    }
    match volume.volume_type {
        ProjectVolumeType::ModelPart => 0,
        ProjectVolumeType::NegativeVolume => 1,
        ProjectVolumeType::ParameterModifier => 2,
        ProjectVolumeType::SupportBlocker => 3,
        ProjectVolumeType::SupportEnforcer => 4,
    }
}

impl Project {
    /// `Selection::copy_to_clipboard` of parts: the source object with its selected instances and
    /// only `volumes`.
    pub(crate) fn clipboard_volumes(
        &self,
        source: usize,
        instances: &[usize],
        volumes: impl IntoIterator<Item = usize>,
    ) -> ProjectObject {
        let mut copied = self.clipboard_object(source, instances);
        copied.volumes = volumes
            .into_iter()
            .map(|index| self.objects[source].volumes[index].clone())
            .collect();
        copied
    }

    /// `ModelObject::add_volume` of every copied volume, then `sort_volumes(true)`.
    pub(crate) fn paste_volumes(
        &mut self,
        object: usize,
        volumes: &[ProjectVolume],
        placement: Option<PartPlacement>,
    ) {
        let first_id = self.allocate_volume_ids(volumes.len());
        let object = &mut self.objects[object];
        for (id, source) in (first_id..).zip(volumes) {
            let mut volume = source.clone();
            volume.id = id;
            if let Some(PartPlacement { center, target }) = &placement {
                let offset = volume.transform.as_matrix().map(|row| row[3]);
                let moved =
                    std::array::from_fn(|axis| (offset[axis] - center[axis]) + target[axis]);
                volume.transform = with_offset(volume.transform, moved);
            }
            object.volumes.push(volume);
        }
        object.volumes.sort_by_key(volume_sort_key);
        object.adopt_live_frame();
    }

    /// `ModelObject::delete_volume`, then the step of `del_subobject_from_object` that gives the
    /// last volume's settings to the object (`GUI_ObjectList.cpp:3033-3053`).
    pub(crate) fn delete_part(&mut self, object: usize, volume: usize) -> Result<(), SliceError> {
        self.delete_volume(object, volume);
        let object = &mut self.objects[object];
        if let [last] = object.volumes.as_mut_slice() {
            let overrides = std::mem::take(&mut last.region_overrides);
            super::split::apply_split_metadata(object, &[], &overrides)?;
        }
        Ok(())
    }

    /// `ModelObject::delete_connectors` (`Model.cpp:2109-2115`).
    pub(crate) fn delete_connectors(&mut self, object: usize) {
        for volume in (0..self.objects[object].volumes.len()).rev() {
            if self.objects[object].volumes[volume].is_cut_connector() {
                self.delete_volume(object, volume);
            }
        }
    }

    fn delete_volume(&mut self, object: usize, volume: usize) {
        self.objects[object].volumes.remove(volume);
        if self.objects[object].volumes.len() == 1 {
            let id = self.allocate_volume_ids(1);
            let object = &mut self.objects[object];
            let last = &mut object.volumes[0];
            last.id = id;
            let matrix = std::mem::replace(&mut last.transform, Transform3d::IDENTITY);
            for instance in &mut object.instances {
                instance.transform = instance.transform.then(matrix);
            }
        }
        self.objects[object].adopt_live_frame();
    }
}

impl ProjectObject {
    /// The import copies follow the live volumes and instances, as after a split to parts.
    fn adopt_live_frame(&mut self) {
        for volume in &mut self.volumes {
            volume.set_mesh_preparation(
                Point3d::new(0.0, 0.0, 0.0),
                volume.transform,
                volume.id as i32,
            );
        }
        self.import_instances.clone_from(&self.instances);
    }
}
