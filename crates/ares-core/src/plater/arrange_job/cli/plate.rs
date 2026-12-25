//! Arrange of one selected plate (`OrcaSlicer.cpp:5814-6093`).

use super::{Prepared, arrange_cli_assembly, cli_settings, pack_cli_plate_bed};
use crate::arrangement::{ArrangePolygon, SCALING_FACTOR, arrange};
use crate::geometry::{ExPolygon, Point, Polygon};
use crate::options::PrinterStructure;
use crate::plater::arrange_job::{
    ArrangeSettings, PlaterSession, TowerPositions, exclusion_items, full_config, params, prepare,
    prepared_full_config, set_at,
};
use crate::plater::plate_list::{Towers, tower_seed_position};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{Project, SliceError};
enum PlateArrangeOutcome {
    Fitted {
        project: Box<Project>,
        single_object: bool,
        fitted_count: Option<u32>,
    },
    Overflow,
    RestoreOriginal,
}

pub(crate) fn arrange_cli_project_plate(
    mut project: Project,
    plate: u32,
    options: (bool, Option<bool>, Option<bool>),
    repetitions: (u32, &[i32]),
    preparation: Prepared<'_>,
) -> Result<Project, SliceError> {
    let (duplicate_count, skip_objects) = repetitions;
    let index = plate_index(&project, plate)?;
    project.prepare_import_scope(Some(plate));
    if duplicate_count == 0 {
        return match arrange_plate(project, index, options, 0, preparation)? {
            PlateArrangeOutcome::Fitted { project, .. } => Ok(*project),
            PlateArrangeOutcome::Overflow | PlateArrangeOutcome::RestoreOriginal => {
                Err(SliceError::AssemblyArrangeFailed)
            }
        };
    }
    // OrcaSlicer.cpp:5631-6211: binary-search multi-object repetitions and fall back to original.
    let mut original = project.clone();
    original.cli_sliced_count = Some(None);
    let (mut low, mut up, mut current) = (0, duplicate_count, duplicate_count);
    loop {
        let mut candidate = original.clone();
        candidate.duplicate_plate_instances(index, current, skip_objects);
        match arrange_plate(candidate, index, options, current, preparation)? {
            PlateArrangeOutcome::Fitted {
                mut project,
                single_object,
                fitted_count,
            } => {
                if single_object || current == up || current == up - 1 {
                    project.cli_sliced_count = Some(Some(fitted_count.unwrap_or(current + 1)));
                    return Ok(*project);
                }
                low = current;
                current = (up + low) / 2;
            }
            PlateArrangeOutcome::RestoreOriginal => return Ok(original),
            PlateArrangeOutcome::Overflow => {
                if current <= 1 {
                    return Ok(original);
                }
                if current == low {
                    up = current;
                    low -= 1;
                    current -= 1;
                } else {
                    up = current;
                    current = (up + low) / 2;
                }
                if current == 0 {
                    return Ok(original);
                }
            }
        }
    }
}

/// Arranges the object that `--assemble` made of a 3MF, with its repetitions.
pub(crate) fn arrange_cli_assembled_archive(
    project: Project,
    assembly: &crate::Assembly<'_>,
    preparation: Prepared<'_>,
) -> Result<(Project, bool), SliceError> {
    let options = assembly.arrange_options;
    let Some(plate) = assembly.plate else {
        return arrange_cli_assembly(project, options, preparation);
    };
    let index = plate_index(&project, plate)?;
    let duplicate_count = u32::try_from(assembly.repetitions.saturating_sub(1)).unwrap_or(0);
    let original = (duplicate_count > 0).then(|| {
        let mut restored = project.clone();
        restored.cli_sliced_count = Some(None);
        restored
    });
    let project = match arrange_plate(
        project,
        index,
        (
            options.allow_rotations,
            options.allow_multicolor_oneplate,
            options.align_to_y_axis,
        ),
        duplicate_count,
        preparation,
    )? {
        PlateArrangeOutcome::Fitted {
            mut project,
            fitted_count,
            ..
        } => {
            if let Some(count) = fitted_count {
                project.cli_sliced_count = Some(Some(count));
            }
            *project
        }
        PlateArrangeOutcome::RestoreOriginal => {
            original.ok_or(SliceError::AssemblyArrangeFailed)?
        }
        PlateArrangeOutcome::Overflow => return Err(SliceError::AssemblyArrangeFailed),
    };
    Ok((project, !options.allow_rotations))
}

fn plate_index(project: &Project, plate: u32) -> Result<usize, SliceError> {
    project
        .plates()
        .iter()
        .position(|saved| saved.id() == plate)
        .ok_or(SliceError::MissingProjectPlate(plate))
}

fn arrange_plate(
    project: Project,
    index: usize,
    options: (bool, Option<bool>, Option<bool>),
    duplicate_count: u32,
    preparation: Prepared<'_>,
) -> Result<PlateArrangeOutcome, SliceError> {
    let (allow_rotations, allow_multicolor_oneplate, align_to_y_axis) = options;
    let prepared_full = preparation
        .map(|(context, overrides)| prepared_full_config(&project, context, overrides))
        .transpose()?;
    let mut session = PlaterSession::with_project(Vec::new(), project);
    let outcome = session.arrange_saved_plate(
        index,
        (
            allow_rotations,
            allow_multicolor_oneplate,
            align_to_y_axis,
            duplicate_count,
        ),
        prepared_full.as_ref(),
    )?;
    Ok(match outcome {
        SavedPlateOutcome::Fitted {
            single_object,
            fitted_count,
        } => PlateArrangeOutcome::Fitted {
            project: Box::new(session.project),
            single_object,
            fitted_count,
        },
        SavedPlateOutcome::Overflow => PlateArrangeOutcome::Overflow,
        SavedPlateOutcome::RestoreOriginal => PlateArrangeOutcome::RestoreOriginal,
    })
}

enum SavedPlateOutcome {
    Fitted {
        single_object: bool,
        fitted_count: Option<u32>,
    },
    Overflow,
    RestoreOriginal,
}

impl PlaterSession {
    /// `OrcaSlicer.cpp:5814–6263`: pack only the loaded selected plate into bed zero,
    /// then map the result back onto that plate in the project grid.
    fn arrange_saved_plate(
        &mut self,
        plate: usize,
        options: (bool, Option<bool>, Option<bool>, u32),
        prepared_full: Option<&DynamicPrintConfig>,
    ) -> Result<SavedPlateOutcome, SliceError> {
        let (allow_rotations, allow_multicolor_oneplate, align_to_y_axis, duplicate_count) =
            options;
        let duplicate_active = duplicate_count > 0;
        self.plates.plates[plate].locked = false;
        let settings = self.project.settings();
        let sequence = prepare::real_print_sequence(&self.project, &self.plates, plate);
        let defaults = cli_settings(self);
        let arrange_settings = ArrangeSettings {
            enable_rotation: allow_rotations,
            allow_multi_materials_on_same_plate: allow_multicolor_oneplate
                .unwrap_or(defaults.allow_multi_materials_on_same_plate),
            align_to_y_axis: align_to_y_axis.unwrap_or(defaults.align_to_y_axis),
            ..defaults
        };
        let mut params = params::arrange_params(settings, arrange_settings, 0.0, Some(sequence));
        let config = params::arrange_config(settings)?;
        let full = match prepared_full {
            Some(full) => full.clone(),
            None => full_config(&self.project)?,
        };
        let mut prepared = self.prepare_partplate(plate, &full);
        let (keys, mut items): (Vec<_>, Vec<_>) = prepared.selected.into_iter().unzip();
        if items.is_empty() && !duplicate_active {
            return Err(SliceError::NoSuitableObjects(
                "No printable objects to arrange on the selected plate.".to_owned(),
            ));
        }
        let single_object = duplicate_active && items.len() == duplicate_count as usize + 1;
        let mut positions = self.tower_positions();
        if duplicate_active {
            // OrcaSlicer.cpp:5857-5865
            let is_i3 = settings.printer.gcode.printer_structure == PrinterStructure::I3;
            let [x, y] = tower_seed_position(is_i3, 0.0);
            set_at(&mut positions.0, plate, x);
            set_at(&mut positions.1, plate, y);
        }
        let tower = self.saved_plate_tower(
            plate,
            &full,
            params.is_seq_print && items.len() > 1,
            &mut positions,
        )?;
        let has_tower = tower.is_some();
        let mut fixed: Vec<_> = tower.into_iter().collect();
        fixed.extend(exclusion_items(settings, &full, plate as i32 + 1, 0));
        params.excluded_regions =
            exclusion_items(settings, &full, 1, (1.0 / SCALING_FACTOR) as i64);
        let bed = pack_cli_plate_bed(&mut items, &mut fixed, &config, &mut params);
        let fitted_count = if single_object {
            let count = items.iter().filter(|ap| ap.bed_idx == 0).count();
            if count <= 1 {
                return Ok(SavedPlateOutcome::RestoreOriginal);
            }
            Some(count as u32)
        } else {
            if items.iter().any(|ap| ap.bed_idx != 0) {
                return Ok(SavedPlateOutcome::Overflow);
            }
            None
        };
        prepared.selected = keys.into_iter().zip(items).collect();
        let (keys, mut unprintable): (Vec<_>, Vec<_>) = prepared.unprintable.into_iter().unzip();
        arrange(&mut unprintable, &[], &bed, &params);
        prepared.unprintable = keys.into_iter().zip(unprintable).collect();
        self.finalize(prepared, Some(plate), &[], None)?;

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
        Ok(SavedPlateOutcome::Fitted {
            single_object,
            fitted_count,
        })
    }

    /// The selected plate keeps its saved tower as a fixed polygon (`OrcaSlicer.cpp:5856–5952`).
    fn saved_plate_tower(
        &self,
        plate: usize,
        config: &DynamicPrintConfig,
        sequential_multi_object: bool,
        (xs, ys): &mut TowerPositions,
    ) -> Result<Option<ArrangePolygon>, SliceError> {
        let printer = self.project.settings();
        let smooth =
            self.project.cli_enable_timelapse && config.option("timelapse_type").key() == "1";
        if printer.printer.remaining.belt_printer.0 || (sequential_multi_object && !smooth) {
            return Ok(None);
        }
        let (Some(x), Some(y)) = (xs.get(plate).or(xs.first()), ys.get(plate).or(ys.first()))
        else {
            return Ok(None);
        };
        let zones = self.plates.imex_zones(&self.project, config);
        let extruders = self
            .plates
            .plate_extruders_under_cli(plate, (&self.project, config, &zones))?;
        let wrapping = config.option("enable_wrapping_detection").bool()
            && !printer.printer.gcode.wrapping_exclude_area.0.is_empty();
        if extruders.len() <= 1 && !smooth && !wrapping {
            return Ok(None);
        }
        let towers = Towers {
            plates: &self.plates,
            project: &self.project,
            config,
            positions: (xs, ys),
            zones: &zones,
        };
        let footprint = towers.footprint(plate, extruders.len(), false)?;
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
        Ok(Some(ArrangePolygon {
            poly: ExPolygon::new(contour, Vec::new()),
            bed_idx: 0,
            rotation: f64::from(config.option("wipe_tower_rotation_angle").float() as f32),
            name: "WipeTower".to_owned(),
            is_virt_object: true,
            is_wipe_tower: true,
            priority: 1,
            ..ArrangePolygon::default()
        }))
    }
}
