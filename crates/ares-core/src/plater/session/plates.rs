use super::{DynamicPrintConfig, Model, PlaterPlate, PlaterSession, SliceError};

/// One `GLCanvas3D.cpp:3647-3661` prime-tower relocation notice, queued for the web layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TowerMoveNotice {
    /// 1-based plate number (`plate_id + 1`).
    pub plate: u32,
    pub overlaps_objects: bool,
}

impl PlaterSession {
    /// Marks this session's plate list as the CLI `PartPlateList` (`m_plater == nullptr`).
    pub(in crate::plater) fn mark_command_line(&mut self) {
        self.plates.mark_command_line();
    }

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
            })
            .collect()
    }
}
