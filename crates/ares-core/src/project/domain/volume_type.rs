//! `ObjectList::set_volume_type` (`GUI_ObjectList.cpp:5977-6193`).

use super::{Project, ProjectVolume, ProjectVolumeType};

impl super::ProjectVolume {
    pub fn is_text(&self) -> bool {
        self.text_configuration.is_some()
    }

    pub fn is_svg(&self) -> bool {
        self.emboss_shape.is_some() && !self.is_text()
    }
}

impl Project {
    /// Preflight for `ObjectList::set_volume_type` (`GUI_ObjectList.cpp:6006-6150`):
    /// reports a refusal or whether any selected volume changes, without
    /// taking a snapshot or mutating the model.
    pub(crate) fn check_volume_type(
        &self,
        selection: &[(usize, usize)],
        new_type: ProjectVolumeType,
        precise_seam: Option<crate::project::PreciseSeamType>,
        preserve_ps_subtype: bool,
    ) -> Result<bool, crate::SliceError> {
        let selected = selected_volumes(self, selection);
        if selected.is_empty() {
            return Ok(false);
        }
        let blocked = precise_seam.is_some()
            || new_type == ProjectVolumeType::SupportBlocker
            || new_type == ProjectVolumeType::SupportEnforcer;
        if blocked
            && selected.iter().any(|&(object, id)| {
                self.objects[object]
                    .volumes
                    .iter()
                    .find(|volume| volume.id == id)
                    .is_some_and(|volume| volume.is_text() || volume.is_svg())
            })
        {
            return Ok(false);
        }
        let (any_diff, _) =
            selected_targets(self, &selected, new_type, precise_seam, preserve_ps_subtype);
        if !any_diff {
            return Ok(false);
        }
        if new_type != ProjectVolumeType::ModelPart {
            let mut counts = std::collections::BTreeMap::<usize, (usize, usize)>::new();
            for &(object, _) in &selected {
                let volumes = &self.objects[object].volumes;
                let total = volumes
                    .iter()
                    .filter(|volume| volume.volume_type == ProjectVolumeType::ModelPart)
                    .count();
                let chosen = selected_model_parts(volumes, &selected, object);
                counts.insert(object, (total, chosen));
            }
            if counts
                .values()
                .any(|&(total, chosen)| total > 0 && total == chosen)
            {
                return Err(crate::SliceError::InvalidInput(
                    "The type of the last solid object part cannot be changed.".to_owned(),
                ));
            }
        }
        Ok(true)
    }

    /// `ObjectList::set_volume_type` (`GUI_ObjectList.cpp:6006-6193`).
    pub(crate) fn set_volume_type(
        &mut self,
        selection: &[(usize, usize)],
        new_type: ProjectVolumeType,
        precise_seam: Option<crate::project::PreciseSeamType>,
        preserve_ps_subtype: bool,
    ) -> Result<bool, crate::SliceError> {
        if !self.check_volume_type(selection, new_type, precise_seam, preserve_ps_subtype)? {
            return Ok(false);
        }
        let selected = selected_volumes(self, selection);
        let (_, effective) =
            selected_targets(self, &selected, new_type, precise_seam, preserve_ps_subtype);
        let mut touched = std::collections::BTreeSet::new();
        for ((object, id), target) in selected.iter().zip(effective) {
            let Some(index) = self.objects[*object]
                .volumes
                .iter()
                .position(|v| v.id == *id)
            else {
                continue;
            };
            touched.insert(*object);
            let old = self.objects[*object].volumes[index].volume_type;
            let old_seam = self.objects[*object].volumes[index].precise_seam();
            if old == target.0 && old_seam == target.1 {
                continue;
            }
            self.objects[*object].volumes[index].volume_type = target.0;
            self.objects[*object].volumes[index].set_precise_seam(target.1);
            if precise_seam_group_changed(old, old_seam, target.0, target.1) {
                let moved = self.objects[*object].volumes.remove(index);
                self.objects[*object].volumes.push(moved);
            }
        }
        for object in touched {
            if self.objects[object].volumes.len() > 1 {
                self.objects[object]
                    .volumes
                    .sort_by_key(super::assemble::merge::volume_sort_key);
                self.objects[object].ensure_on_bed_allow_negative_z();
            }
            self.objects[object].import_instances = self.objects[object].instances.clone();
            for volume in &mut self.objects[object].volumes {
                volume.reset_live_mesh_preparation();
            }
        }
        Ok(true)
    }
}

fn selected_volumes(project: &Project, selection: &[(usize, usize)]) -> Vec<(usize, u32)> {
    let mut selected: Vec<(usize, u32)> = Vec::new();
    for &(object, volume) in selection {
        let Some(item) = project.objects.get(object) else {
            continue;
        };
        let Some(found) = item.volumes.get(volume) else {
            continue;
        };
        if !selected
            .iter()
            .any(|&(o, id)| o == object && id == found.id)
        {
            selected.push((object, found.id));
        }
    }
    selected
}

fn selected_model_parts(
    volumes: &[ProjectVolume],
    selected: &[(usize, u32)],
    object: usize,
) -> usize {
    selected
        .iter()
        .filter(|&&(o, id)| {
            o == object
                && volumes
                    .iter()
                    .any(|v| v.id == id && v.volume_type == ProjectVolumeType::ModelPart)
        })
        .count()
}

fn selected_targets(
    project: &Project,
    selected: &[(usize, u32)],
    new_type: ProjectVolumeType,
    precise_seam: Option<crate::project::PreciseSeamType>,
    preserve_ps_subtype: bool,
) -> (
    bool,
    Vec<(ProjectVolumeType, Option<crate::project::PreciseSeamType>)>,
) {
    let mut any_diff = false;
    let mut targets = Vec::with_capacity(selected.len());
    for &(object, id) in selected {
        let volume = project.objects[object]
            .volumes
            .iter()
            .find(|volume| volume.id == id)
            .expect("the selected volume exists");
        let target_seam =
            if new_type == ProjectVolumeType::ParameterModifier && precise_seam.is_some() {
                if preserve_ps_subtype {
                    volume.precise_seam().or(precise_seam)
                } else {
                    precise_seam
                }
            } else {
                None
            };
        let target = (new_type, target_seam);
        any_diff |= volume.volume_type != target.0 || volume.precise_seam() != target.1;
        targets.push(target);
    }
    (any_diff, targets)
}

fn precise_seam_group_changed(
    old_type: ProjectVolumeType,
    old_seam: Option<crate::project::PreciseSeamType>,
    new_type: ProjectVolumeType,
    new_seam: Option<crate::project::PreciseSeamType>,
) -> bool {
    let old_ps = old_type == ProjectVolumeType::ParameterModifier && old_seam.is_some();
    let new_ps = new_type == ProjectVolumeType::ParameterModifier && new_seam.is_some();
    if old_ps != new_ps {
        return true;
    }
    if !old_ps {
        return false;
    }
    let strong = |seam: Option<crate::project::PreciseSeamType>| {
        matches!(
            seam,
            Some(
                crate::project::PreciseSeamType::Center
                    | crate::project::PreciseSeamType::Left
                    | crate::project::PreciseSeamType::Right
            )
        )
    };
    strong(old_seam) != strong(new_seam)
}
