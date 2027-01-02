//! The object menu's "Drop" (`Plater::drop_selection`,
//! `Plater.cpp:10936-10939` → `Selection::drop`, `Selection.cpp:575-595`) in
//! instance and volume mode, followed by `GLCanvas3D::do_move`'s Auto-Drop
//! grounding (`GLCanvas3D.cpp:5674-5777`).

use std::collections::{BTreeMap, BTreeSet};

use super::plate_list::InstanceKey;
use super::selection;
use super::{CoordinateType, PlaterSession};
use crate::SliceError;

impl PlaterSession {
    /// Drops the selected `(object, instance)` keys in instance mode
    /// (`Selection::drop`, `Selection.cpp:553-595`): `min_z` is the lowest
    /// `instance_min_z` over the selected instances only; one shared
    /// `(0, 0, -min_z)` translates them through `translate_instances_in`
    /// (`Selection::translate` + `synchronize_unselected_instances(NONE)`),
    /// and `do_move` grounds every Auto-Drop instance in the scene.
    pub fn drop_instances(&mut self, instances: &[(usize, usize)]) -> Result<(), SliceError> {
        if instances.is_empty() {
            return Err(SliceError::InvalidInput("no objects selected".to_string()));
        }
        let selected = self.selected(instances)?;
        let min_z = drop_min_z_instances(&self.project, &selected);
        if min_z.abs() < -selection::SINKING_Z_THRESHOLD {
            return Ok(());
        }
        self.translate_instances_in(instances, [0.0, 0.0, -min_z], CoordinateType::World)
    }

    /// `Selection::can_drop` (`Selection.cpp:570-573`) for instance-mode keys.
    pub fn can_drop_instances(&self, instances: &[(usize, usize)]) -> Result<bool, SliceError> {
        if instances.is_empty() {
            return Ok(false);
        }
        let selected = self.selected(instances)?;
        let min_z = drop_min_z_instances(&self.project, &selected);
        Ok(min_z.abs() > -selection::SINKING_Z_THRESHOLD)
    }

    /// Drops selected volumes (`Selection::drop` volume mode, `Selection.cpp:556-557, 575-595`):
    /// `min_z` is the selection bounding-box minimum Z; every selected volume shifts by
    /// `(0, 0, -min_z)` through the parts-align volume translation, then `do_move`'s
    /// scene-wide Auto-Drop loop grounds every instance whose object has Auto-Drop on.
    pub fn drop_parts(&mut self, parts: &[(usize, usize, usize)]) -> Result<(), SliceError> {
        if parts.is_empty() {
            return Err(SliceError::InvalidInput("no volumes selected".to_string()));
        }
        let selected = self.selected_parts(parts)?;
        let min_z = drop_min_z_parts(&self.project, &selected);
        if min_z.abs() < -selection::SINKING_Z_THRESHOLD {
            return Ok(());
        }
        let mut by_key: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for &(object, instance, volume) in &selected {
            by_key.entry((object, instance)).or_default().push(volume);
        }
        let mut objects = BTreeSet::new();
        for ((object, instance), volumes) in &by_key {
            self.translate_volumes((*object, *instance), volumes, [0.0, 0.0, -min_z])?;
            objects.insert(*object);
        }
        for object in objects {
            self.finish_parts_edit(object)?;
        }
        self.drop_after_alignment()?;
        Ok(())
    }

    /// `Selection::can_drop` (`Selection.cpp:570-573`) for volume-mode triples.
    pub fn can_drop_parts(&self, parts: &[(usize, usize, usize)]) -> Result<bool, SliceError> {
        if parts.is_empty() {
            return Ok(false);
        }
        let selected = self.selected_parts(parts)?;
        let min_z = drop_min_z_parts(&self.project, &selected);
        Ok(min_z.abs() > -selection::SINKING_Z_THRESHOLD)
    }

    fn selected_parts(
        &self,
        parts: &[(usize, usize, usize)],
    ) -> Result<Vec<(usize, usize, usize)>, SliceError> {
        let mut selected = Vec::new();
        for &(object, instance, volume) in parts {
            self.check(object, instance)?;
            if self.project.objects()[object]
                .volumes()
                .get(volume)
                .is_none()
            {
                return Err(SliceError::InvalidInput(format!(
                    "there is no volume {volume} of object {object}"
                )));
            }
            if !selected.contains(&(object, instance, volume)) {
                selected.push((object, instance, volume));
            }
        }
        Ok(selected)
    }
}

/// `Selection::get_drop_min_z` (`Selection.cpp:553-568`) in instance mode.
fn drop_min_z_instances(project: &crate::Project, selected: &BTreeSet<InstanceKey>) -> f64 {
    selected
        .iter()
        .map(|&key| selection::instance_min_z(project, key))
        .fold(f64::MAX, f64::min)
}

/// `Selection::get_drop_min_z` (`Selection.cpp:553-568`) in volume mode.
fn drop_min_z_parts(project: &crate::Project, selected: &[(usize, usize, usize)]) -> f64 {
    selected
        .iter()
        .map(|&(object, instance, volume)| volume_min_z(project, (object, instance), volume))
        .fold(f64::MAX, f64::min)
}

fn volume_min_z(project: &crate::Project, key: (usize, usize), volume: usize) -> f64 {
    let item = &project.objects()[key.0];
    let matrix =
        selection::instance_transform(project, key).then(item.volumes()[volume].transform());
    item.volumes()[volume]
        .mesh()
        .vertices()
        .iter()
        .map(|vertex| matrix.transform_point(*vertex).z)
        .fold(f64::INFINITY, f64::min)
}
