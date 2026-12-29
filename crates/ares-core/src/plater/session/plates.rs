use super::{DynamicPrintConfig, Model, PlaterPlate, PlaterSession, SliceError};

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
                instances: plate.instances.iter().copied().collect(),
                source: plate.source,
                grouping: plate.grouping.clone(),
                sequences: plate.sequences.clone(),
                spiral_mode: plate.spiral_mode,
                locked: plate.locked,
            })
            .collect()
    }
}
