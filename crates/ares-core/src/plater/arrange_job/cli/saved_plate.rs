use super::super::{ArrangeSettings, set_at};
use super::cli_settings;
use crate::SliceError;
use crate::arrangement::{
    ArrangePolygon, Bed, SCALING_FACTOR, arrange, get_shrink_bedpts, update_arrange_items,
};
use crate::geometry::{ExPolygon, Point, Polygon};
use crate::plater::{PlaterSession, plate_list::Towers};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

pub(super) struct SavedPlateAttempt {
    pub(super) failed: bool,
    pub(super) single_object: bool,
    pub(super) real_duplicate_count: u32,
    pub(super) tower: Option<super::super::TowerPositions>,
}

impl PlaterSession {
    /// `OrcaSlicer.cpp:5814–6093`: pack only the loaded selected plate into bed zero,
    /// then map the result back onto that plate in the project grid.
    pub(super) fn arrange_saved_plate(
        &mut self,
        plate: usize,
        options: (bool, Option<bool>, Option<bool>, bool),
        duplicate_count: u32,
        prepared_full: Option<&DynamicPrintConfig>,
    ) -> Result<SavedPlateAttempt, SliceError> {
        let (allow_rotations, allow_multicolor_oneplate, align_to_y_axis, need_skip) = options;
        let duplicate_active = duplicate_count > 0;
        self.plates.plates[plate].locked = false;
        // OrcaSlicer.cpp:5817: `partplate_list.select_plate(plate_to_slice - 1)`.
        self.project.set_partplate_curr_index(plate as u32);
        let sequence =
            super::super::prepare::real_print_sequence(&self.project, &self.plates, plate);
        let defaults = cli_settings(self);
        let arrange_settings = ArrangeSettings {
            enable_rotation: allow_rotations,
            allow_multi_materials_on_same_plate: allow_multicolor_oneplate
                .unwrap_or(defaults.allow_multi_materials_on_same_plate),
            align_to_y_axis: align_to_y_axis.unwrap_or(defaults.align_to_y_axis),
            ..defaults
        };
        let mut params = super::super::params::arrange_params(
            self.project.settings(),
            arrange_settings,
            0.0,
            Some(sequence),
        );
        let config = super::super::params::arrange_config(self.project.settings())?;
        let full = match prepared_full {
            Some(full) => full.clone(),
            None => super::super::full_config(&self.project)?,
        };
        let mut prepared = self.prepare_partplate(plate, &full, false);
        let (keys, mut items): (Vec<_>, Vec<_>) = prepared.selected.into_iter().unzip();
        let duplicate_single_object = duplicate_active && items.len() as u32 == duplicate_count + 1;
        let mut positions = self.tower_positions();
        let (tower, drop_tower_warning) = self.saved_plate_tower(
            plate,
            &full,
            (params.is_seq_print && items.len() > 1, need_skip),
            &mut positions,
        )?;
        if drop_tower_warning {
            self.project
                .push_saved_project_diagnostic(crate::SavedProjectDiagnostic::ArrangeDropWipeTower);
        }
        let has_tower = tower.is_some();
        let tower_positions = has_tower.then(|| positions.clone());
        let mut fixed: Vec<_> = tower.into_iter().collect();
        fixed.extend(super::super::exclusion_items(
            self.project.settings(),
            &full,
            plate as i32 + 1,
            0,
        ));
        params.excluded_regions = super::super::exclusion_items(
            self.project.settings(),
            &full,
            1,
            (1.0 / SCALING_FACTOR) as i64,
        );
        update_arrange_items(&mut items, &mut fixed, &config, &mut params);
        let bed = Bed::from_points(&get_shrink_bedpts(&config, &params));
        arrange(&mut items, &fixed, &bed, &params);
        let failed = items.iter().any(|ap| ap.bed_idx != 0);
        let real_duplicate_count = items.iter().filter(|ap| ap.bed_idx == 0).count() as u32;
        if failed && !duplicate_single_object {
            return Ok(SavedPlateAttempt {
                failed,
                single_object: duplicate_single_object,
                real_duplicate_count,
                tower: tower_positions,
            });
        }
        prepared.selected = keys.into_iter().zip(items).collect();
        let (keys, mut unprintable): (Vec<_>, Vec<_>) = prepared.unprintable.into_iter().unzip();
        arrange(&mut unprintable, &[], &bed, &params);
        prepared.unprintable = keys.into_iter().zip(unprintable).collect();
        self.finalize(prepared, Some(plate), &[], &full)?;

        let instances = self.plates.plates[plate]
            .instances
            .iter()
            .map(|&(object, instance)| {
                let instance = &self.project.objects()[object].instances()[instance];
                [
                    instance.object_id(),
                    instance.instance_id(),
                    instance
                        .saved_identify_id()
                        .unwrap_or_else(|| instance.labeled_id()),
                ]
            })
            .collect();
        self.project.replace_plate_instances(plate, instances);
        if has_tower {
            self.project
                .apply_plater_edits(&crate::plater::PlaterEdits {
                    wipe_tower: Some(positions),
                    ..crate::plater::PlaterEdits::NONE
                });
        }
        Ok(SavedPlateAttempt {
            failed,
            single_object: duplicate_single_object,
            real_duplicate_count,
            tower: tower_positions,
        })
    }

    /// The selected plate keeps its saved tower as a fixed polygon (`OrcaSlicer.cpp:5856–5952`).
    fn saved_plate_tower(
        &self,
        plate: usize,
        config: &DynamicPrintConfig,
        (sequential_multi_object, need_skip): (bool, bool),
        (xs, ys): &mut super::super::TowerPositions,
    ) -> Result<(Option<ArrangePolygon>, bool), SliceError> {
        let printer = self.project.settings();
        let smooth =
            self.project.cli_enable_timelapse && config.option("timelapse_type").key() == "1";
        if printer.printer.remaining.belt_printer.0 || (sequential_multi_object && !smooth) {
            return Ok((None, false));
        }
        let (Some(x), Some(y)) = (xs.get(plate).or(xs.first()), ys.get(plate).or(ys.first()))
        else {
            return Ok((None, false));
        };
        let zones = self.plates.imex_zones(&self.project, config);
        let saved_filaments = if need_skip {
            0
        } else {
            self.project
                .slice_info_plate(plate)
                .map_or(0, |info| info.filament_count)
        };
        let filament_count = if saved_filaments == 0 {
            self.plates
                .plate_extruders_under_cli(plate, (&self.project, config), true)
                .len()
        } else {
            saved_filaments
        };
        let wrapping = config.option("enable_wrapping_detection").bool()
            && !printer.printer.gcode.wrapping_exclude_area.0.is_empty();
        if filament_count <= 1 && !smooth && !wrapping {
            return Ok((None, true));
        }
        let towers = Towers {
            plates: &self.plates,
            project: &self.project,
            config,
            positions: (xs, ys),
            zones: &zones,
        };
        // `PartPlate.cpp:4502-4512`: duplicated pairs are not in the stale
        // outside set, so the footprint counts every selected-plate object.
        let footprint = towers.footprint(plate, filament_count, self.project.is_cli_assembled())?;
        let (width, depth, brim) = (
            footprint.width as f32,
            footprint.depth as f32,
            footprint.brim_width as f32,
        );
        let (bed_width, bed_depth) = self.plates.size();
        let x = (*x as f32)
            .min(bed_width as f32 - width - 15.0 - brim)
            .max(15.0);
        let y = (*y as f32)
            .min(bed_depth as f32 - depth - 15.0 - brim)
            .max(15.0);
        set_at(xs, plate, f64::from(x));
        set_at(ys, plate, f64::from(y));
        let point = |x: f32, y: f32| Point::new((x / 1e-6_f32) as i64, (y / 1e-6_f32) as i64);
        let contour = Polygon::new(vec![
            point(x - brim, y - brim),
            point(x + width + brim, y - brim),
            point(x + width + brim, y + depth + brim),
            point(x - brim, y + depth + brim),
        ]);
        Ok((
            Some(ArrangePolygon {
                poly: ExPolygon::new(contour, Vec::new()),
                bed_idx: 0,
                rotation: f64::from(config.option("wipe_tower_rotation_angle").float() as f32),
                name: "WipeTower".to_owned(),
                is_virt_object: true,
                is_wipe_tower: true,
                priority: 1,
                ..ArrangePolygon::default()
            }),
            false,
        ))
    }
}
