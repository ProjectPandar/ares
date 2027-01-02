use std::collections::BTreeMap;

use super::{DynamicPrintConfig, Model, PlaterPlate, PlaterSession, SliceError};

/// One `GLCanvas3D.cpp:3647-3661` prime-tower relocation notice, queued for the web layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TowerMoveNotice {
    /// 1-based plate number (`plate_id + 1`).
    pub plate: u32,
    pub overlaps_objects: bool,
}

fn moved_plate_index(index: usize, old_index: usize, new_index: usize) -> usize {
    if index == old_index {
        return new_index;
    }
    if old_index < new_index && index > old_index && index <= new_index {
        return index - 1;
    }
    if old_index > new_index && index >= new_index && index < old_index {
        return index + 1;
    }
    index
}

impl PlaterSession {
    /// "Add plate" (`PartPlateList::create_plate`). In GUI mode the new plate takes its default
    /// tower position (`set_default_wipe_tower_pos_for_plate(new_index, true)`,
    /// `PartPlate.cpp:6644-6646`).
    pub fn add_plate(&mut self) -> Result<(), SliceError> {
        let mut positions = self.tower_positions();
        super::arrange_job::check_positions_for_new_plate(&positions)?;
        let new_index = self.plates.plates.len();
        self.plates.create_plate(&mut Model(&mut self.project));
        let full = DynamicPrintConfig::new(self.project.settings())?;
        self.place_new_towers(&full, &mut positions, new_index)?;
        self.wipe_tower = Some(positions);
        Ok(())
    }

    /// "Duplicate Current Plate" (`Plater::duplicate_plate` -> `PartPlateList::duplicate_plate`,
    /// `Plater.cpp:23698-23709`, `PartPlate.cpp:6712-6737`): a new plate copies every object with
    /// an instance on the source plate, arms all of its instances on the new plate and translates
    /// them by the plate-to-plate offset. Returns the new plate index.
    pub fn duplicate_plate(&mut self) -> Result<usize, SliceError> {
        let source = self.current_plate;
        let mut positions = self.tower_positions();
        super::arrange_job::check_positions_for_new_plate(&positions)?;
        let new_index = self.plates.plates.len();
        self.plates.create_plate(&mut Model(&mut self.project));
        let old_origin = self.plates.plate_origin(source);
        let new_origin = self.plates.plate_origin(new_index);
        let offset = [new_origin[0] - old_origin[0], new_origin[1] - old_origin[1]];
        let pairs: Vec<(usize, usize)> = self.plates.plates[source]
            .instances
            .iter()
            .copied()
            .collect();
        let mut next_label = self.next_identify_id();
        for (object, _) in pairs {
            let source_instances = self.project.objects()[object].instances().len();
            let new_object = self.project.append_fill_object(object, next_label);
            next_label = next_label.saturating_add(source_instances as u32);
            for instance in 0..source_instances {
                self.plates.plates[new_index]
                    .instances
                    .insert((new_object, instance));
                let mut rows = *self.project.objects()[new_object].instances()[instance]
                    .transform()
                    .as_matrix();
                rows[0][3] += offset[0];
                rows[1][3] += offset[1];
                self.project.set_instance_transform(
                    new_object,
                    instance,
                    crate::Transform3d::from_rows(rows),
                );
            }
        }
        let full = DynamicPrintConfig::new(self.project.settings())?;
        self.place_new_towers(&full, &mut positions, new_index)?;
        self.wipe_tower = Some(positions);
        Ok(new_index)
    }

    /// "Delete plate" (`PartPlateList::delete_plate`); a sole plate stays. In GUI mode the plate's
    /// tower position is erased where the vectors reach it (`PartPlate.cpp:6766-6781`).
    pub fn delete_plate(&mut self, index: usize) -> bool {
        let old_len = self.plates.plates.len();
        if !self
            .plates
            .delete_plate(index, &mut Model(&mut self.project))
        {
            return false;
        }
        self.project.remove_plate_custom_gcodes(index, old_len);
        let mut positions = self.tower_positions();
        for values in [&mut positions.0, &mut positions.1] {
            if index < values.len() {
                values.remove(index);
            }
        }
        self.wipe_tower = Some(positions);
        // `PartPlate.cpp:6809-6815`: the current plate moves back past a deleted one at or
        // before it.
        if !(self.current_plate == index && index == 0) && self.current_plate >= index {
            self.current_plate -= 1;
        }
        true
    }

    pub fn plates(&self) -> Vec<PlaterPlate> {
        self.plates
            .plates
            .iter()
            .enumerate()
            .map(|(index, plate)| PlaterPlate {
                origin: self.plates.plate_origin(index),
                name: plate.name.clone(),
                instances: plate.instances.iter().copied().collect(),
                source: plate.source,
                bed_type: self
                    .project
                    .plate_bed_type(plate.source.unwrap_or(index))
                    .map(str::to_owned),
                grouping: plate.grouping.clone(),
                sequences: plate.sequences.clone(),
                spiral_mode: plate.spiral_mode,
                locked: plate.locked,
                size: (
                    self.plates.size_width(),
                    self.plates.size_depth(),
                    self.plates.size_height(),
                ),
                shape: self.plates.shape_bounds(),
                outside: plate.outside.iter().copied().collect(),
                has_plate_settings: self.plate_has_settings(index),
                imex_mode: self
                    .plate_imex_mode(index)
                    .unwrap_or_else(|_| "primary".to_owned()),
                imex_head_filament_map: plate.imex_head_filament_map.clone().unwrap_or_default(),
            })
            .collect()
    }

    /// `PartPlate::has_plate_settings` (`PartPlate.cpp:2734`): the plate's bed type, print
    /// sequence, first/other-layers sequences or spiral mode is set.
    pub fn plate_has_settings(&self, index: usize) -> bool {
        let Some(plate) = self.plates.plates.get(index) else {
            return false;
        };
        super::super::plate_sequences::has_plate_settings(
            self.project.plate_bed_type(plate.source.unwrap_or(index)),
            plate
                .source
                .and_then(|source| self.project.saved_plate_sequence(source)),
            &self.plate_filament_sequences(index).unwrap_or_default(),
            plate.spiral_mode,
        )
    }

    /// "Move plate to the front" (`PartPlateList::move_plate_to_index(old_index, 0)`,
    /// `PartPlate.cpp:7153-7216`): the plate and its objects, names, locks, settings, custom
    /// G-codes, tower positions and slice snapshots move; plate 0 becomes current.
    pub fn move_plate_to_index(
        &mut self,
        old_index: usize,
        new_index: usize,
    ) -> Result<bool, SliceError> {
        let len = self.plates.plates.len();
        if old_index >= len || new_index >= len {
            return Err(SliceError::InvalidInput(format!(
                "there is no plate {old_index} or {new_index}"
            )));
        }
        if old_index == new_index {
            return Ok(false);
        }
        let mut model = super::Model(&mut self.project);
        if !self.plates.move_plate(old_index, new_index, &mut model) {
            return Ok(false);
        }
        let mut old_to_new = vec![0; len];
        for (old, new) in old_to_new.iter_mut().enumerate() {
            *new = moved_plate_index(old, old_index, new_index);
        }
        self.project.remap_plate_custom_gcodes(&old_to_new);
        let mut positions = self.tower_positions();
        for values in [&mut positions.0, &mut positions.1] {
            if values.is_empty() {
                continue;
            }
            // `if (opt->size() < m_plate_list.size()) opt->resize(...)` fills a short list
            // with its first value (`PartPlate.cpp:7186-7188`); a longer list is left alone.
            if values.len() < len {
                values.resize(len, values[0]);
            }
            let moved = values.remove(old_index);
            values.insert(new_index, moved);
        }
        self.wipe_tower = Some(positions);
        let mut slices = BTreeMap::new();
        for (key, snapshot) in std::mem::take(&mut self.window_slices) {
            let mapped = usize::try_from(key)
                .ok()
                .filter(|&key| key >= 1 && key <= len)
                .map_or(key, |key| (old_to_new[key - 1] + 1) as u32);
            slices.insert(mapped, snapshot);
        }
        self.window_slices = slices;
        self.current_plate = new_index;
        Ok(true)
    }
}
