//! The arrange job's prime tower items (v2.5.0-beta `345efec64`): the tower each plate shows
//! (`GLCanvas3D::reload_scene`, `GLCanvas3D.cpp:3564-3663`; `load_wipe_tower_preview`,
//! `3DScene.cpp:987-1052`; `GLCanvas3D::get_wipe_tower_info`, `GLCanvas3D.cpp:6149-6185`;
//! `WipeTower::get_arrange_polygon`, `ArrangeJob.cpp:122-145`), `prepare_wipe_tower`
//! (`ArrangeJob.cpp:442-528`) with `estimate_wipe_tower_info` (`:416-430`), and the tower
//! position of a plate the arrange adds (`PartPlateList::create_plate`, `PartPlate.cpp:6644-6646`).

use std::collections::BTreeSet;

use super::{MAX_NUM_PLATES, needs_wipe_tower, prepare};
use crate::SliceError;
use crate::arrangement::imex_zones::ImexZoneLayout;
use crate::arrangement::{ArrangeParams, ArrangePolygon};
use crate::options::{ProcessPrintSequence, ProcessTimelapseType};
use crate::plater::plate_list::{Relocation, Towers, tower_seed_position};
use crate::plater::{PlaterSession, TowerMoveNotice};
use crate::project_slice::gcode_emit::wipe_tower_estimate::Footprint;
use crate::project_slice::gcode_emit::wipe_tower_estimate::auto_brim_by_height;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::{DynamicPrintConfig, get_at};

mod compacted;
mod shown;
pub(in crate::plater) use shown::brim_slab;
use shown::{ShownTower, preview_box};

/// `EPSILON` (`libslic3r.h`).
const EPSILON: f64 = 1e-4;

/// The stored tower positions, `wipe_tower_x` and `wipe_tower_y`.
pub(in crate::plater) type TowerPositions = (Vec<f64>, Vec<f64>);

/// Creating a plate fills the position lists from `values.front()` (`PartPlate.cpp:6344-6345`),
/// undefined behaviour on a list `delete_plate` emptied (`:6777-6780`); refused instead. See
/// `docs/architecture/web-plater-tower-position-hole.md`.
pub(in crate::plater) fn check_positions_for_new_plate(
    positions: &TowerPositions,
) -> Result<(), SliceError> {
    if positions.0.is_empty() || positions.1.is_empty() {
        return Err(SliceError::InvalidInput(
            "no prime tower position is left for a new plate: deleting a plate emptied the list (PartPlate.cpp:6777-6780), and creating a plate reads its first entry (PartPlate.cpp:6344)".to_owned(),
        ));
    }
    Ok(())
}

/// `std::clamp(value, 0.0, hi)`.
fn clamp(value: f64, hi: f64) -> f64 {
    if value < 0.0 {
        0.0
    } else if hi < value {
        hi
    } else {
        value
    }
}

/// `ConfigOptionFloats::set_at`: grown with copies of the first value.
pub(in crate::plater) fn set_at(values: &mut Vec<f64>, index: usize, value: f64) {
    if values.len() <= index {
        let first = values[0];
        values.resize(index + 1, first);
    }
    values[index] = value;
}

impl PlaterSession {
    /// Plate filament counts for `from_project` (`OrcaSlicer.cpp:5729-5736`):
    /// `PartPlate::get_extruders_under_cli` (`PartPlate.cpp:3247-3430`) walks
    /// `obj_to_instance_set`, filled by `load_from_3mf_structure` ->
    /// `reload_all_objects` (`PartPlate.cpp:7490-7537,8690`) when the last 3MF
    /// read supplied `plate_data_src` (`OrcaSlicer.cpp:4699`). Inputs without
    /// `<plate>` records count 0.
    fn cli_plate_filament_counts(&self, config: &DynamicPrintConfig, count: usize) -> Vec<i32> {
        if !self.project.has_plate_records {
            return vec![0; count];
        }
        (0..count)
            .map(|plate| {
                self.plates
                    .plate_extruders_under_cli(plate, (&self.project, config), true)
                    .len() as i32
            })
            .collect()
    }

    /// `OrcaSlicer.cpp:5729-5812`: the CLI global loop for a loaded project or
    /// plain input. Returns the fixed tower polygons and whether positions were written.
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
        let used = self.project.cli_used_filaments().len();
        let from_project = used == 0;
        let counts = if from_project {
            self.cli_plate_filament_counts(config, count)
        } else {
            vec![used as i32; count]
        };
        let max_count = counts.iter().copied().max().unwrap_or(0);
        let settings = self.project.settings();
        let smooth = self.project.cli_enable_timelapse
            && settings.process.print.timelapse_type == ProcessTimelapseType::Smooth;
        let by_object = settings.process.print.print_sequence == ProcessPrintSequence::ByObject;
        let allowed = config.option("enable_prime_tower").bool() && (smooth || !by_object);
        let needs = |filament_count: i32| {
            if from_project {
                allowed && (filament_count > 1 || (filament_count > 0 && smooth))
            } else {
                filament_count > 0
            }
        };
        if settings.printer.remaining.belt_printer.0 || !needs(max_count) {
            return Ok((items, false));
        }
        let mut seed = if from_project {
            None
        } else {
            let brim = config.option("prime_tower_brim_width").float() as f32;
            let is_i3 = config.option("printer_structure").key() == "i3";
            Some(tower_seed_position(
                is_i3,
                if brim < 0.0 { 8.0 } else { brim },
            ))
        };
        for bed in 0..MAX_NUM_PLATES as usize {
            let valid = bed.min(count - 1);
            let extruder_size = counts.get(bed).copied().unwrap_or(max_count) as usize;
            if !needs(extruder_size as i32) {
                continue;
            }
            if bed < count
                && let Some(seed_pos) = seed
            {
                set_at(&mut positions.0, valid, seed_pos[0]);
                set_at(&mut positions.1, valid, seed_pos[1]);
            }
            let towers = Towers {
                plates: &self.plates,
                project: &self.project,
                config,
                positions: (&positions.0, &positions.1),
                zones,
            };
            // `OrcaSlicer.cpp:5796` + `PartPlate.cpp:3980-3983`: `extruder_size` is
            // a floor over `plate->get_extruders`, which is populated whenever
            // `plate_data_src` ran `load_from_3mf_structure` (`OrcaSlicer.cpp:4699`).
            let (mut item, fitted, _) = if self.project.has_plate_records {
                towers.polygon((valid, valid), extruder_size, true, None)?
            } else {
                towers.polygon_from_count(valid, extruder_size)?
            };
            if bed < count {
                set_at(&mut positions.0, valid, fitted[0]);
                set_at(&mut positions.1, valid, fitted[1]);
                seed = seed.map(|_| fitted);
            }
            item.bed_idx = bed as i32;
            items.push(item);
        }
        Ok((items, true))
    }

    /// `PartPlate::printable_instance_size`: the plate's printable instances not outside it.
    pub(in crate::plater) fn printable_instance_size(
        &self,
        plate: usize,
        (config, zones): (&DynamicPrintConfig, &[ImexZoneLayout]),
    ) -> Result<usize, SliceError> {
        let mut size = 0;
        for &key in &self.plates.plates[plate].instances {
            // `valid_instance` skips a pair whose instance is gone (`PartPlate.cpp:4955-4956`).
            let Some(instance) = self.project.objects()[key.0].instances().get(key.1) else {
                continue;
            };
            if instance.printable()
                && self
                    .plates
                    .contains_totally(plate, key, (&self.project, config, zones))?
            {
                size += 1;
            }
        }
        Ok(size)
    }

    /// One plate's tower: conditions, footprint, clamp and relocation notice; `None` = no tower.
    pub(in crate::plater) fn tower_on_plate(
        &self,
        plate: usize,
        (config, zones): (&DynamicPrintConfig, &[ImexZoneLayout]),
        positions: &mut TowerPositions,
        mut notices: Option<&mut Vec<TowerMoveNotice>>,
    ) -> Result<Option<Footprint>, SliceError> {
        let filaments = config.option("filament_colour").strings().len();
        let need = config.option("timelapse_type").key() == "1"
            || config.option("enable_wrapping_detection").bool();
        // Classic wipe towers are suppressed on a belt printer.
        if config.option("belt_printer").bool()
            || !(config.option("enable_prime_tower").bool() && (need || filaments > 1))
        {
            return Ok(None);
        }
        let global_by_object = config.option("print_sequence").key() == "by object";
        let by_object = prepare::plate_sequence(&self.project, &self.plates, plate)
            .map_or(global_by_object, |sequence| {
                sequence == ProcessPrintSequence::ByObject
            });
        if by_object && self.printable_instance_size(plate, (config, zones))? != 1 {
            return Ok(None);
        }
        if self.plates.plates[plate].instances.is_empty() {
            return Ok(None);
        }
        let towers = Towers {
            plates: &self.plates,
            project: &self.project,
            config,
            positions: (&positions.0, &positions.1),
            zones,
        };
        let footprint = towers.footprint(plate, 0, false)?;
        if footprint.depth <= 0.0 {
            return Ok(None);
        }
        let (x, y) = (
            get_at(&positions.0, plate) as f32,
            get_at(&positions.1, plate) as f32,
        );
        let mut relocation = Relocation::default();
        let (_, clamped, _) = towers.polygon((plate, plate), 0, false, Some(&mut relocation))?;
        let changed = f64::from((x - clamped[0] as f32).abs()) > EPSILON
            || f64::from((y - clamped[1] as f32).abs()) > EPSILON;
        if changed {
            set_at(&mut positions.0, plate, f64::from(clamped[0] as f32));
            set_at(&mut positions.1, plate, f64::from(clamped[1] as f32));
        }
        if changed
            && relocation.moved
            && let Some(notices) = notices.as_deref_mut()
        {
            notices.push(TowerMoveNotice {
                plate: plate as u32 + 1,
                overlaps_objects: relocation.overlaps_objects,
            });
        }
        Ok(Some(footprint))
    }

    /// The towers `reload_scene` shows, per plate, after it re-clamps each stored position.
    pub(in crate::plater) fn shown_towers(
        &self,
        (config, zones): (&DynamicPrintConfig, &[ImexZoneLayout]),
        positions: &mut TowerPositions,
        mut notices: Option<&mut Vec<TowerMoveNotice>>,
    ) -> Result<Vec<Option<ShownTower>>, SliceError> {
        let count = self.plates.plates.len();
        let mut shown = vec![None; count];
        for (plate, slot) in shown.iter_mut().enumerate() {
            let Some(footprint) = self.tower_on_plate(
                plate,
                (config, zones),
                positions,
                notices.as_mut().map(|value| &mut **value),
            )?
            else {
                continue;
            };
            let size = (
                footprint.width as f32,
                footprint.depth as f32,
                footprint.height as f32,
            );
            let is_bbl = crate::print::validate::project_is_bbl(
                self.project.settings(),
                &self.project.documents().project_settings_raw,
                None,
            )?;
            let Some((min, max, top)) =
                preview_box(config, size, footprint.brim_width as f32, is_bbl)
            else {
                continue;
            };
            // `get_wipe_tower_info`: the box offset by the brim option twice, the stored position
            // clamped onto the plate.
            let mut brim = config.option("prime_tower_brim_width").float() as f32;
            if brim < 0.0 {
                brim = auto_brim_by_height(top);
            }
            let mut bb = (
                [f64::from(min[0]), f64::from(min[1])],
                [f64::from(max[0]), f64::from(max[1])],
            );
            for _ in 0..2 {
                let delta = f64::from(brim);
                bb = (
                    [bb.0[0] - delta, bb.0[1] - delta],
                    [bb.1[0] + delta, bb.1[1] + delta],
                );
            }
            let (plate_width, plate_depth) = self.plates.size();
            let pos = [
                clamp(
                    get_at(&positions.0, plate),
                    f64::from(plate_width) - (bb.1[0] - bb.0[0]),
                ),
                clamp(
                    get_at(&positions.1, plate),
                    f64::from(plate_depth) - (bb.1[1] - bb.0[1]),
                ),
            ];
            *slot = Some(ShownTower { bb, pos });
        }
        Ok(shown)
    }

    /// `prepare_wipe_tower` for "Arrange all": each bed's shown tower, else the estimate when one
    /// is needed.
    pub(super) fn prepare_wipe_tower(
        &self,
        (config, zones): (&DynamicPrintConfig, &[ImexZoneLayout]),
        (positions, shown): (&TowerPositions, &[Option<ShownTower>]),
        params: &mut ArrangeParams,
        selected: &[ArrangePolygon],
    ) -> Result<Vec<ArrangePolygon>, SliceError> {
        let mut items = Vec::new();
        if params.is_belt || !config.option("enable_prime_tower").bool() || params.is_seq_print {
            return Ok(items);
        }
        let need = needs_wipe_tower(self.project.settings(), params, selected);
        let count = self.plates.plates.len();
        let mut extruder_ids = BTreeSet::new();
        for plate in 0..count {
            extruder_ids.extend(self.plates.plate_extruders(
                plate,
                (&self.project, config, zones),
                true,
            )?);
        }
        let towers = Towers {
            plates: &self.plates,
            project: &self.project,
            config,
            positions: (&positions.0, &positions.1),
            zones,
        };
        // Locked plates are skipped; the beds count the unlocked ones (`ArrangeJob.cpp:504-526`).
        let mut unlocked = 0;
        for bed in 0..MAX_NUM_PLATES as usize {
            let valid = bed.min(count - 1);
            if bed < count && self.plates.plates[valid].locked {
                continue;
            }
            let item = match shown.get(bed).copied().flatten() {
                Some(tower) => {
                    let ap = tower.arrange_polygon();
                    Some(self.grow_tower_polygon(ap, params, selected)?)
                }
                None if need => {
                    let ap = towers
                        .polygon((valid, bed), extruder_ids.len(), false, None)?
                        .0;
                    Some(self.grow_tower_polygon(ap, params, selected)?)
                }
                None => None,
            };
            if let Some(mut item) = item {
                item.bed_idx = unlocked;
                items.push(item);
            }
            unlocked += 1;
        }
        Ok(items)
    }

    /// `create_plate`'s `set_default_wipe_tower_pos_for_plate(new_index, true)` for each plate from
    /// `first` on: the stored positions resized to the plates, the new plates' positions set.
    pub(in crate::plater) fn place_new_towers(
        &self,
        config: &DynamicPrintConfig,
        positions: &mut TowerPositions,
        first: usize,
    ) -> Result<(), SliceError> {
        let zones = self.plates.imex_zones(&self.project, config);
        for plate in first..self.plates.plates.len() {
            let count = plate + 1;
            for values in [&mut positions.0, &mut positions.1] {
                let front = values[0];
                values.resize(count, front);
            }
            let towers = Towers {
                plates: &self.plates,
                project: &self.project,
                config,
                positions: (&positions.0, &positions.1),
                zones: &zones,
            };
            let [x, y] = towers.default_position(plate)?;
            set_at(&mut positions.0, plate, f64::from(x as f32));
            set_at(&mut positions.1, plate, f64::from(y as f32));
        }
        Ok(())
    }
}
