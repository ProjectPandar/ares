//! Plater menu model commands (`GUI_ObjectList.cpp:1200-1290, 3719-3748,
//! 7097-7160`; `Plater.cpp:24054-24073`): rename, order and cut invalidation.

use std::cmp::Ordering;
use std::collections::BTreeSet;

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
            self.project.set_volume_name(object, 0, name.to_owned());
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
            .set_volume_name(object, volume, name.to_owned());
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
    /// plate or the same name.
    pub fn rename_plate(&mut self, index: usize, name: &str) -> bool {
        let Some(plate) = self.plates.plates.get_mut(index) else {
            return false;
        };
        if plate.name == name {
            return false;
        }
        plate.name = name.to_owned();
        if index < self.project.plates().len() {
            self.project.set_plate_name(index, name);
        }
        true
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
            let mut slots = Vec::new();
            let mut objects = Vec::new();
            for (position, &object_index) in result.iter().enumerate() {
                if plate.instances.contains(&(object_index, 0)) {
                    slots.push(position);
                    objects.push(object_index);
                }
            }
            let mut entries: Vec<(String, f64, usize)> = objects
                .iter()
                .map(|&object_index| {
                    let object = &self.project.objects()[object_index];
                    let value = match order {
                        ObjectOrder::Filament => object.filament().unwrap_or(1) as f64,
                        ObjectOrder::Height | ObjectOrder::Size => {
                            let (min, max) = if object.instances().is_empty() {
                                ([0.0; 3], [0.0; 3])
                            } else {
                                self.project.instance_bounding_box(object_index, 0)
                            };
                            if order == ObjectOrder::Height {
                                max[2]
                            } else {
                                (max[0] - min[0]) * (max[1] - min[1]) * (max[2] - min[2])
                            }
                        }
                        ObjectOrder::Name => 0.0,
                    };
                    let name = if order == ObjectOrder::Name {
                        object.name().to_owned()
                    } else {
                        String::new()
                    };
                    (name, value, object_index)
                })
                .collect();
            entries.sort_by(|left, right| {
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
            });
            for (slot, entry) in slots.into_iter().zip(entries) {
                result[slot] = entry.2;
            }
        }
        Ok(result)
    }
}

fn remap_keys(keys: &BTreeSet<InstanceKey>, remap: &[usize]) -> BTreeSet<InstanceKey> {
    keys.iter()
        .filter_map(|&(object, instance)| remap.get(object).map(|&new| (new, instance)))
        .collect()
}

/// `wxCmpNatural` for object names: numeric runs compare by value, the rest by
/// character order.
fn natural_cmp(left: &str, right: &str) -> Ordering {
    let left = left.as_bytes();
    let right = right.as_bytes();
    let (mut i, mut j) = (0, 0);
    while i < left.len() && j < right.len() {
        if left[i].is_ascii_digit() && right[j].is_ascii_digit() {
            let start_i = i;
            let start_j = j;
            while i < left.len() && left[i].is_ascii_digit() {
                i += 1;
            }
            while j < right.len() && right[j].is_ascii_digit() {
                j += 1;
            }
            let a = trim_zeros(&left[start_i..i]);
            let b = trim_zeros(&right[start_j..j]);
            let order = a.len().cmp(&b.len()).then_with(|| a.cmp(b));
            if order != Ordering::Equal {
                return order;
            }
        } else {
            let order = left[i].cmp(&right[j]);
            if order != Ordering::Equal {
                return order;
            }
            i += 1;
            j += 1;
        }
    }
    left.len().cmp(&right.len())
}

fn trim_zeros(bytes: &[u8]) -> &[u8] {
    let first = bytes
        .iter()
        .position(|&byte| byte != b'0')
        .unwrap_or(bytes.len());
    &bytes[first..]
}
