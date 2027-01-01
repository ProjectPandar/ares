//! Plater menu model commands (`GUI_ObjectList.cpp:1200-1290, 3719-3748,
//! 7097-7160`; `Plater.cpp:24054-24073`): rename, order and cut invalidation.

use std::cmp::Ordering;
use std::collections::BTreeSet;

mod natural;

use super::PlaterSession;
use crate::SliceError;
use crate::plater::plate_list::InstanceKey;

/// `ObjectOrder` (`GUI_ObjectList.hpp:61`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObjectOrder {
    Name,
    Filament,
    Height,
    Size,
}

impl ObjectOrder {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "name" => Self::Name,
            "filament" => Self::Filament,
            "height" => Self::Height,
            "size" => Self::Size,
            _ => return None,
        })
    }
}

impl PlaterSession {
    /// `ObjectList::update_name_in_model` for an object (`GUI_ObjectList.cpp:1243-1271`):
    /// sets the object name and, for a single-volume object, its volume name too.
    pub fn rename_object(&mut self, object: usize, name: &str) -> Result<bool, SliceError> {
        let item = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        if item.name() == name {
            return Ok(false);
        }
        let single_volume = item.volumes().len() == 1;
        self.project.set_object_name(object, name.to_owned());
        if single_volume {
            self.project.set_volume_name(object, 0, name.to_owned())?;
        }
        Ok(true)
    }

    /// `ObjectList::update_name_in_model` for a volume (`GUI_ObjectList.cpp:1273-1290`).
    pub fn rename_part(
        &mut self,
        object: usize,
        volume: usize,
        name: &str,
    ) -> Result<bool, SliceError> {
        let item = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let part = item.volumes().get(volume).ok_or_else(|| {
            SliceError::InvalidInput(format!("there is no volume {volume} of object {object}"))
        })?;
        if part.name() == name {
            return Ok(false);
        }
        self.project
            .set_volume_name(object, volume, name.to_owned())?;
        Ok(true)
    }

    /// The `plater_name` of the plate at `index` (`PartPlate::get_plate_name`).
    pub fn plate_name(&self, index: usize) -> &str {
        self.plates
            .plates
            .get(index)
            .map_or("", |plate| plate.name.as_str())
    }

    /// `Plater::rename_plate` (`Plater.cpp:24054-24073`): no-op for a missing
    /// plate or the same name. The session's `Plate::name` is the source of
    /// truth; slicing and saving write it into the plate metadata.
    pub fn rename_plate(&mut self, index: usize, name: &str) -> bool {
        let Some(plate) = self.plates.plates.get_mut(index) else {
            return false;
        };
        if plate.name == name {
            return false;
        }
        plate.name = name.to_owned();
        true
    }

    /// Whether the active config has a string/strings template using
    /// `plate_name` (`PartPlate.cpp:4372-4382`): `filename_format` is skipped
    /// because the file name is rendered from the current plate name at export.
    pub fn uses_plate_name(&self) -> bool {
        crate::project::uses_plate_name(self.project.settings(), &self.global_process_overrides)
    }

    /// `ObjectList::invalidate_cut_info_for_object` (`GUI_ObjectList.cpp:3729-3748`):
    /// clears the cut identity and every connector of all objects sharing it.
    pub fn invalidate_cut(&mut self, object: usize) -> Result<bool, SliceError> {
        if object >= self.project.objects().len() {
            return Err(SliceError::InvalidInput(format!(
                "there is no object {object}"
            )));
        }
        Ok(self.project.invalidate_cut(object))
    }

    /// `ObjectList::delete_all_connectors_for_object` (`GUI_ObjectList.cpp:3759-3794`):
    /// removes connectors from every object sharing the cut id and deletes objects without solids.
    pub fn delete_all_connectors(&mut self, object: usize) -> Result<bool, SliceError> {
        if object >= self.project.objects().len() {
            return Err(SliceError::InvalidInput(format!(
                "there is no object {object}"
            )));
        }
        let Some(empty) = self.project.delete_all_connectors(object) else {
            return Ok(false);
        };
        for index in empty {
            self.delete_object(index)?;
        }
        for index in 0..self.project.objects().len() {
            self.finish_object_edit(index);
        }
        Ok(true)
    }

    /// `Plater::priv::can_set_instance_to_object` (`Plater.cpp:14898-14902`): the object
    /// exists and has more than one instance.
    pub fn can_set_instance_to_object(&self, object: usize) -> bool {
        self.project
            .objects()
            .get(object)
            .is_some_and(|item| item.instances().len() > 1)
    }

    fn split_instances_off(&mut self, object: usize, selected: &[usize]) {
        let identify = self.next_identify_id();
        let new_object = self.project.append_clone_object(object, identify);
        let count = self.project.objects()[new_object].instances().len();
        for instance in (0..count).rev() {
            if !selected.contains(&instance) {
                self.project.delete_instance(new_object, instance);
            }
        }
        let new_instances = self.project.objects()[new_object].instances().len();
        for instance in 0..new_instances {
            self.notify_instance_update((new_object, instance), true);
        }
        for &instance in selected.iter().rev() {
            self.project.delete_instance(object, instance);
        }
    }

    /// `ObjectList::split_instances` (`GUI_ObjectList.cpp:6395-6416`) and
    /// `instances_to_separated_object(s)` (`:6328-6393`): selected instances move to
    /// clones appended at the end; all instances split highest index first, keeping
    /// instance 0 on the original. One snapshot restores everything.
    pub fn split_instances(
        &mut self,
        object: usize,
        instances: &[usize],
    ) -> Result<bool, SliceError> {
        let count = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
            .instances()
            .len();
        if count <= 1 {
            return Ok(false);
        }
        let mut selected = instances.to_vec();
        selected.sort_unstable();
        selected.dedup();
        if selected.is_empty() || selected.iter().any(|&instance| instance >= count) {
            return Err(SliceError::InvalidInput(
                "the selected instance does not exist".to_owned(),
            ));
        }
        if selected.len() == count {
            for instance in (1..count).rev() {
                self.split_instances_off(object, &[instance]);
            }
        } else {
            self.split_instances_off(object, &selected);
        }
        Ok(true)
    }

    /// `ObjectList::order_objects` (`GUI_ObjectList.cpp:7121-7160`): stable sort
    /// of the objects on the current plate (or every plate) by `order`; when the
    /// ascending order already holds, sorts descending. Returns whether the
    /// object order changed.
    pub fn order_objects(
        &mut self,
        order: ObjectOrder,
        all_plates: bool,
    ) -> Result<bool, SliceError> {
        let old_ids: Vec<u32> = self
            .project
            .objects()
            .iter()
            .map(|object| object.id())
            .collect();
        let current: Vec<usize> = (0..old_ids.len()).collect();
        let ascending = self.sorted_order(order, all_plates, false, &current)?;
        let result = if ascending == current {
            self.sorted_order(order, all_plates, true, &current)?
        } else {
            ascending
        };
        if result == current {
            return Ok(false);
        }
        let new_ids: Vec<u32> = result.iter().map(|&index| old_ids[index]).collect();
        self.project.order_objects(&new_ids);
        let mut remap = vec![0usize; old_ids.len()];
        for (new_index, &old_index) in result.iter().enumerate() {
            remap[old_index] = new_index;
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
        Ok(true)
    }

    fn sorted_order(
        &self,
        order: ObjectOrder,
        all_plates: bool,
        descending: bool,
        current: &[usize],
    ) -> Result<Vec<usize>, SliceError> {
        let plates: Vec<usize> = if all_plates {
            (0..self.plates.plates.len()).collect()
        } else {
            vec![self.current_plate]
        };
        let mut result = current.to_vec();
        for plate_index in plates {
            let Some(plate) = self.plates.plates.get(plate_index) else {
                continue;
            };
            let (slots, objects): (Vec<usize>, Vec<usize>) = result
                .iter()
                .enumerate()
                .filter_map(|(position, &object)| {
                    plate
                        .instances
                        .contains(&(object, 0))
                        .then_some((position, object))
                })
                .unzip();
            let mut entries: Vec<(String, f64, usize)> = objects
                .iter()
                .map(|&object_index| self.order_entry(object_index, order))
                .collect();
            entries.sort_by(|left, right| compare_entries(order, descending, left, right));
            for (slot, entry) in slots.into_iter().zip(entries) {
                result[slot] = entry.2;
            }
        }
        Ok(result)
    }

    fn order_entry(&self, object_index: usize, order: ObjectOrder) -> (String, f64, usize) {
        let object = &self.project.objects()[object_index];
        let value = match order {
            ObjectOrder::Name => 0.0,
            ObjectOrder::Filament => object.filament().unwrap_or(1) as f64,
            ObjectOrder::Height => self.order_bounds(object_index).1[2],
            ObjectOrder::Size => {
                let (min, max) = self.order_bounds(object_index);
                (max[0] - min[0]) * (max[1] - min[1]) * (max[2] - min[2])
            }
        };
        let name = (order == ObjectOrder::Name).then(|| object.name().to_owned());
        (name.unwrap_or_default(), value, object_index)
    }

    fn order_bounds(&self, object_index: usize) -> ([f64; 3], [f64; 3]) {
        if self.project.objects()[object_index].instances().is_empty() {
            ([0.0; 3], [0.0; 3])
        } else {
            self.project.instance_bounding_box(object_index, 0)
        }
    }
}

fn compare_entries(
    order: ObjectOrder,
    descending: bool,
    left: &(String, f64, usize),
    right: &(String, f64, usize),
) -> Ordering {
    let (a, b) = if descending {
        (right, left)
    } else {
        (left, right)
    };
    if order == ObjectOrder::Name {
        natural_cmp(&a.0, &b.0)
    } else {
        a.1.partial_cmp(&b.1).unwrap_or(Ordering::Equal)
    }
}

fn remap_keys(keys: &BTreeSet<InstanceKey>, remap: &[usize]) -> BTreeSet<InstanceKey> {
    keys.iter()
        .filter_map(|&(object, instance)| remap.get(object).map(|&new| (new, instance)))
        .collect()
}

/// `wxCmpNatural` for object names (`wxCmpNaturalGeneric` on non-Windows/macOS).
fn natural_cmp(left: &str, right: &str) -> Ordering {
    natural::cmp(left, right)
}
