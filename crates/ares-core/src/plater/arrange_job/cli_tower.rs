use super::MAX_NUM_PLATES;
use super::wipe_tower::{TowerPositions, set_at};
use crate::SliceError;
use crate::arrangement::ArrangePolygon;
use crate::arrangement::imex_zones::ImexZoneLayout;
use crate::options::{ProcessPrintSequence, ProcessTimelapseType};
use crate::plater::PlaterSession;
use crate::plater::plate_list::{Towers, tower_seed_position};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

impl PlaterSession {
    /// `OrcaSlicer.cpp:5729-5812`: the CLI global loop for a loaded project.
    /// Returns the fixed tower polygons and whether loaded positions were written.
    pub(super) fn cli_project_wipe_towers(
        &self,
        (config, zones): (&DynamicPrintConfig, &[ImexZoneLayout]),
        positions: &mut TowerPositions,
    ) -> Result<(Vec<ArrangePolygon>, bool), SliceError> {
        let mut items = Vec::new();
        let count = self.plates.plates.len();
        if count == 0 {
            return Ok((items, false));
        }
        let used_filaments = self.project.cli_used_filaments();
        let from_project = used_filaments == 0;
        let mut counts = Vec::with_capacity(count);
        if from_project {
            for plate in 0..count {
                counts.push(
                    self.plates
                        .plate_extruders(plate, (&self.project, config, zones), true)?
                        .len() as i32,
                );
            }
        } else {
            counts.resize(count, used_filaments as i32);
        }
        let max_count = counts.iter().copied().max().unwrap_or(0);
        let settings = self.project.settings();
        let smooth = settings.process.print.timelapse_type == ProcessTimelapseType::Smooth;
        let by_object = settings.process.print.print_sequence == ProcessPrintSequence::ByObject;
        let allowed = config.option("enable_prime_tower").bool() && (smooth || !by_object);
        let needs = |filament_count: i32| {
            if !from_project {
                filament_count > 0
            } else {
                allowed && (filament_count > 1 || (filament_count > 0 && smooth))
            }
        };
        if settings.printer.remaining.belt_printer.0 || !needs(max_count) {
            return Ok((items, false));
        }
        let raw_brim = config.option("prime_tower_brim_width").float() as f32;
        let seed = tower_seed_position(
            config.option("printer_structure").key() == "i3",
            if raw_brim < 0.0 { 8.0 } else { raw_brim },
        );
        for bed in 0..MAX_NUM_PLATES as usize {
            let valid = bed.min(count - 1);
            let extruder_size = counts.get(bed).copied().unwrap_or(max_count) as usize;
            if !needs(extruder_size as i32) {
                continue;
            }
            if bed < count && !from_project {
                set_at(&mut positions.0, valid, seed[0]);
                set_at(&mut positions.1, valid, seed[1]);
            }
            let towers = Towers {
                plates: &self.plates,
                project: &self.project,
                config,
                positions: (&positions.0, &positions.1),
                zones,
            };
            let (mut item, fitted, _) =
                towers.polygon((valid, valid), extruder_size, true, None)?;
            if bed < count {
                set_at(&mut positions.0, valid, fitted[0]);
                set_at(&mut positions.1, valid, fitted[1]);
            }
            item.bed_idx = bed as i32;
            items.push(item);
        }
        Ok((items, true))
    }
}
