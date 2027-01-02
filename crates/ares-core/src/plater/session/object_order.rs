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

    /// The rows that accept a dragged row (`ObjectList::can_drop`): object indices, or with `volume`
    /// (the visible source index) the visible part rows of `object`.
    pub fn list_drop_targets(&self, object: usize, volume: Option<usize>) -> Vec<u32> {
        match volume {
            None => (0..self.project.objects().len())
                .filter(|&to| self.can_move_object(object, to))
                .map(|to| to as u32)
                .collect(),
            Some(from) => {
                let Some(item) = self.project.objects().get(object) else {
                    return Vec::new();
                };
                let count = Self::visible_volumes(item).len();
                (0..count)
                    .filter(|&to| self.can_move_volume(object, from, to))
                    .map(|to| to as u32)
                    .collect()
            }
        }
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
            return Ok(None);
        }
        self.project.number_object_backups();
        let original_ids: Vec<u32> = self.project.objects().iter().map(|o| o.id()).collect();
        let mut ids = original_ids.clone();
        if to > from {
            ids[from..=to].rotate_left(1);
        } else {
            ids[to..=from].rotate_right(1);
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
        let kind = |volume: &crate::ProjectVolume| {
            (
                volume.volume_type(),
                volume.precise_seam().map(PreciseSeamType::is_strong),
            )
        };
        let (from_kind, to_kind) = (kind(dragged), kind(target));
        if from_kind != to_kind {
            return false;
        }
        if from_kind.0 != ProjectVolumeType::ModelPart {
            return true;
        }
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
            return Ok(None);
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
