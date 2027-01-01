//! Dragging object-list rows (`GUI_ObjectList.cpp:1938-2180`): an object on its plate or a
//! visible part inside its object; hidden cut connectors keep their model indices.

use std::collections::BTreeSet;

use super::PlaterSession;
use crate::project::{PreciseSeamType, ProjectObject, ProjectVolumeType};
use crate::{ObjectInfoSelection, SliceError};

impl PlaterSession {
    fn plate_of_object(&self, object: usize) -> Option<usize> {
        self.plates
            .plates
            .iter()
            .position(|plate| plate.instances.contains(&(object, 0)))
    }

    /// `ObjectList::can_drop` for an object row (`GUI_ObjectList.cpp:2012-2038`): both objects
    /// exist and their first copies lie on the same plate.
    pub fn can_move_object(&self, from: usize, to: usize) -> bool {
        let count = self.project.objects().len();
        if from >= count || to >= count {
            return false;
        }
        let Some(from_plate) = self.plate_of_object(from) else {
            return false;
        };
        self.plate_of_object(to) == Some(from_plate)
    }

    /// `ObjectList::OnDrop` for an object (`GUI_ObjectList.cpp:2098-2124`): a chain of adjacent
    /// swaps from `from` to `to`, then the plate keys follow the new indices and the moved object
    /// is the selection. Returns `None` when the drop is refused.
    pub fn move_object(
        &mut self,
        from: usize,
        to: usize,
    ) -> Result<Option<ObjectInfoSelection>, SliceError> {
        if !self.can_move_object(from, to) {
            return Ok(None);
        }
        if from == to {
            return Ok(Some(ObjectInfoSelection {
                object: to,
                instance: None,
                volume: None,
            }));
        }
        let original_ids: Vec<u32> = self.project.objects().iter().map(|o| o.id()).collect();
        let mut ids = original_ids.clone();
        let delta: isize = if to < from { -1 } else { 1 };
        let mut id = from;
        while id != to {
            let next = (id as isize + delta) as usize;
            ids.swap(id, next);
            id = next;
        }
        self.project.order_objects(&ids);
        let mut remap = vec![0usize; original_ids.len()];
        for (old_index, object_id) in original_ids.iter().enumerate() {
            remap[old_index] = ids.iter().position(|id| id == object_id).unwrap();
        }
        for plate in self
            .plates
            .plates
            .iter_mut()
            .chain(std::iter::once(&mut self.plates.unprintable))
        {
            plate.instances = remap_keys(&plate.instances, &remap);
            plate.outside = remap_keys(&plate.outside, &remap);
        }
        Ok(Some(ObjectInfoSelection {
            object: to,
            instance: None,
            volume: None,
        }))
    }

    fn visible_volumes(item: &ProjectObject) -> Vec<usize> {
        item.volumes()
            .iter()
            .enumerate()
            .filter(|(_, volume)| !(item.is_cut() && volume.is_cut_connector()))
            .map(|(index, _)| index)
            .collect()
    }

    /// `ObjectList::can_drop` for a volume row (`GUI_ObjectList.cpp:2039-2078`), using visible
    /// row indices (`from`/`to`), with hidden cut connectors keeping their model indices.
    pub fn can_move_volume(&self, object: usize, from: usize, to: usize) -> bool {
        let Some(item) = self.project.objects().get(object) else {
            return false;
        };
        let visible = Self::visible_volumes(item);
        if from >= visible.len() || to >= visible.len() {
            return false;
        }
        if from == to {
            return true;
        }
        let dragged = &item.volumes()[visible[from]];
        let target = &item.volumes()[visible[to]];
        let kind = |volume: &crate::ProjectVolume| -> u8 {
            if volume.volume_type() == ProjectVolumeType::ParameterModifier
                && volume.precise_seam().is_some()
            {
                if matches!(
                    volume.precise_seam(),
                    Some(PreciseSeamType::Center | PreciseSeamType::Left | PreciseSeamType::Right)
                ) {
                    5
                } else {
                    6
                }
            } else {
                match volume.volume_type() {
                    ProjectVolumeType::ModelPart => 0,
                    ProjectVolumeType::NegativeVolume => 1,
                    ProjectVolumeType::ParameterModifier => 2,
                    ProjectVolumeType::SupportBlocker => 3,
                    ProjectVolumeType::SupportEnforcer => 4,
                }
            }
        };
        let (from_kind, to_kind) = (kind(dragged), kind(target));
        if from_kind == to_kind && from_kind != 0 {
            return true;
        }
        if (5..=6).contains(&from_kind) && (5..=6).contains(&to_kind) {
            return from_kind == to_kind;
        }
        if from_kind != to_kind {
            return false;
        }
        // Both are model parts.
        let solid = item
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .count();
        if solid < 2 {
            return false;
        }
        to == 0
            || (from == 0
                && item
                    .volumes()
                    .get(1)
                    .is_some_and(|v| v.volume_type() == ProjectVolumeType::ModelPart))
            || (from != 0
                && item
                    .volumes()
                    .first()
                    .is_some_and(|v| v.volume_type() == ProjectVolumeType::ModelPart))
    }

    /// `ObjectList::OnDrop` for a part (`GUI_ObjectList.cpp:2126-2180`): swap adjacent visible
    /// slots, keeping hidden cut connectors at their original indices; the moved part is selected.
    pub fn move_volume(
        &mut self,
        object: usize,
        from: usize,
        to: usize,
    ) -> Result<Option<ObjectInfoSelection>, SliceError> {
        if !self.can_move_volume(object, from, to) {
            return Ok(None);
        }
        if from == to {
            return Ok(Some(ObjectInfoSelection {
                object,
                instance: Some(0),
                volume: Some(to),
            }));
        }
        let visible = Self::visible_volumes(&self.project.objects()[object]);
        let delta: isize = if to < from { -1 } else { 1 };
        let mut id = from;
        let item = &mut self.project.objects[object];
        while id != to {
            let next = (id as isize + delta) as usize;
            let (current_idx, next_idx) = (visible[id], visible[next]);
            item.volumes.swap(current_idx, next_idx);
            id = next;
        }
        item.import_instances = item.instances.clone();
        for volume in &mut item.volumes {
            volume.reset_live_mesh_preparation();
        }
        Ok(Some(ObjectInfoSelection {
            object,
            instance: Some(0),
            volume: Some(visible[to]),
        }))
    }
}

fn remap_keys(keys: &BTreeSet<(usize, usize)>, remap: &[usize]) -> BTreeSet<(usize, usize)> {
    keys.iter()
        .filter_map(|&(object, instance)| remap.get(object).map(|&new| (new, instance)))
        .collect()
}
