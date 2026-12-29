//! Selection-scoped `ObjectList::fix_through_cgal` (`GUI_ObjectList.cpp:6439-6589`)
//! model behavior: volume/object targets, modified-only bed settle, painting count.

use super::{
    Project, ProjectObject,
    repair::{RepairCache, VolumeRepair},
};
use crate::SliceError;

pub(crate) enum FixSelection<'a> {
    Objects(&'a [usize]),
    Volumes { object: usize, volumes: &'a [usize] },
}

pub(crate) struct FixTarget {
    pub(crate) name: String,
    pub(crate) modified: bool,
    pub(crate) error: Option<String>,
}

#[derive(Default)]
pub(crate) struct ProjectFix {
    pub(crate) targets: Vec<FixTarget>,
    pub(crate) modified_objects: Vec<usize>,
    pub(crate) painting_removed: bool,
}

impl Project {
    /// Runs `fix_model_with_cgal_gui`/`ObjectList::fix_through_cgal` repairs for one
    /// plater selection, including the per-modified-target `ensure_on_bed`.
    pub(crate) fn fix_model_selection(
        &mut self,
        selection: FixSelection<'_>,
        keep_painting: bool,
    ) -> Result<ProjectFix, SliceError> {
        let mut cache = RepairCache::default();
        let mut result = ProjectFix::default();
        match selection {
            FixSelection::Objects(objects) => {
                for &object_index in objects {
                    let target = self.fix_object_target(
                        object_index,
                        None,
                        keep_painting,
                        &mut cache,
                        &mut result,
                    )?;
                    result.targets.push(target);
                }
            }
            FixSelection::Volumes { object, volumes } => {
                for &volume in volumes {
                    let target = self.fix_object_target(
                        object,
                        Some(volume),
                        keep_painting,
                        &mut cache,
                        &mut result,
                    )?;
                    result.targets.push(target);
                }
            }
        }
        Ok(result)
    }

    fn fix_object_target(
        &mut self,
        object_index: usize,
        volume_only: Option<usize>,
        keep_painting: bool,
        cache: &mut RepairCache,
        result: &mut ProjectFix,
    ) -> Result<FixTarget, SliceError> {
        let object = &mut self.objects[object_index];
        let painted_before = painted_volumes(object);
        let (name, volume_indices): (String, Vec<usize>) = match volume_only {
            Some(volume) => (object.volumes()[volume].name().to_owned(), vec![volume]),
            None => (
                object.name().to_owned(),
                (0..object.volumes().len()).collect(),
            ),
        };
        let multiple = volume_only.is_none() && volume_indices.len() > 1;
        let mut errors = Vec::new();
        let mut modified = false;
        for &volume_index in &volume_indices {
            let volume = &mut object.volumes[volume_index];
            let outcome = match volume.repair_mesh_detailed(cache, keep_painting) {
                Ok(outcome) => outcome,
                Err(error) => VolumeRepair::Failed(error.to_string()),
            };
            match outcome {
                VolumeRepair::Unchanged => {}
                VolumeRepair::Repaired => modified = true,
                VolumeRepair::Failed(reason) => errors.push(if multiple {
                    format!("{}: {reason}", volume.name())
                } else {
                    reason
                }),
            }
        }
        if modified {
            self.ensure_object_on_bed(object_index);
            result.modified_objects.push(object_index);
            if painted_volumes(&self.objects[object_index]) < painted_before {
                result.painting_removed = true;
            }
        }
        Ok(FixTarget {
            name,
            modified,
            error: (!errors.is_empty()).then(|| errors.join("\n")),
        })
    }
}

fn painted_volumes(object: &ProjectObject) -> usize {
    object
        .volumes()
        .iter()
        .filter(|volume| volume.mesh().has_painted_facets())
        .count()
}
