//! The prime tower's place before anyone drags it: every caller of
//! `PartPlateList::set_default_wipe_tower_pos_for_plate` (2.5.5).

use super::PlaterSession;
use super::arrange_job::{TowerPositions, set_at};
use super::plate_list::Towers;
use crate::SliceError;
use crate::project_slice::gcode_emit::wipe_tower_estimate::Footprint;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

impl PlaterSession {
    /// New Project (`PartPlateList::reinit`, `PartPlate.cpp:6572`).
    pub(super) fn with_new_project_tower(mut self) -> Result<Self, SliceError> {
        let config = DynamicPrintConfig::new(self.project.settings())?;
        let mut positions = self.tower_positions();
        self.place_new_towers(&config, &mut positions, 0)?;
        self.wipe_tower = Some(positions);
        Ok(self)
    }

    /// `create_plate` (`PartPlate.cpp:6682`) for each plate from `first` on: the tower of two
    /// filaments on a plate that is still empty.
    pub(super) fn place_new_towers(
        &self,
        config: &DynamicPrintConfig,
        positions: &mut TowerPositions,
        first: usize,
    ) -> Result<(), SliceError> {
        self.place_towers(config, positions, first, |towers, _| {
            towers.empty_plate_footprint()
        })
    }

    /// A printer choice (`Plater.cpp:14576-14590`) or a new plate size (`PartPlate.cpp:7144`): the
    /// towers of all plates, dragged ones too, for the filaments each plate prints, or two where
    /// it prints fewer.
    pub(super) fn reset_towers(&mut self, config: &DynamicPrintConfig) -> Result<(), SliceError> {
        let mut positions = self.tower_positions();
        for values in [&mut positions.0, &mut positions.1] {
            if values.is_empty() {
                values.push(0.0);
            }
        }
        self.place_towers(config, &mut positions, 0, |towers, plate| {
            let printed = towers.footprint(plate, 0, false)?;
            if printed.width == 0.0 || printed.depth == 0.0 {
                towers.footprint(plate, 2, false)
            } else {
                Ok(printed)
            }
        })?;
        self.wipe_tower = Some(positions);
        Ok(())
    }

    fn place_towers(
        &self,
        config: &DynamicPrintConfig,
        positions: &mut TowerPositions,
        first: usize,
        footprint: impl Fn(&Towers<'_>, usize) -> Result<Footprint, SliceError>,
    ) -> Result<(), SliceError> {
        let zones = self.plates.imex_zones(&self.project, config);
        for plate in first..self.plates.plates.len() {
            for values in [&mut positions.0, &mut positions.1] {
                let front = values[0];
                values.resize(plate + 1, front);
            }
            let towers = Towers {
                plates: &self.plates,
                project: &self.project,
                config,
                positions: (&positions.0, &positions.1),
                zones: &zones,
            };
            let [x, y] = towers.default_position(plate, &footprint(&towers, plate)?);
            set_at(&mut positions.0, plate, x);
            set_at(&mut positions.1, plate, y);
        }
        Ok(())
    }
}
