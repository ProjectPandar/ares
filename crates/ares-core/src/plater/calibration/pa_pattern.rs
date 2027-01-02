//! `Plater::_calib_pa_pattern` + `_calib_pa_pattern_gen_gcode`
//! (`Plater.cpp:16942-17175`).

use super::super::selection;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::pa_pattern_config::{object_extruder_id, pattern_starting_point};
use crate::{CalibParams, PlaterSession, SliceError};

impl PlaterSession {
    pub(super) fn prepare_pa_pattern(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        while !self.project.objects().is_empty() {
            self.delete_object(0)?;
        }
        self.project.fold_calibration_volume_translation();
        let edits = self
            .project
            .apply_pressure_advance_pattern_settings(&params)?;
        let edited = self.project.project_with_calibration_edits(&edits)?;
        let is_bbl = edited.calibration_is_bbl()?;
        let speeds = if params.speeds.is_empty() {
            vec![edited.settings().process.region.outer_wall_speed.get_at(0)]
        } else {
            params.speeds.clone()
        };
        let accels = if params.accelerations.is_empty() {
            let accel = edited
                .settings()
                .process
                .object
                .outer_wall_acceleration
                .get_at(0);
            self.calibration_notices.push(format!(
                "INFO:\nNo accelerations provided for calibration. Use default acceleration value {}mm/s²",
                accel as i64
            ));
            vec![accel]
        } else {
            params.accelerations.clone()
        };
        if params.speeds.is_empty() {
            let speed = edited.settings().process.region.outer_wall_speed.get_at(0);
            self.calibration_notices.push(format!(
                "INFO:\nNo speeds provided for calibration. Use default optimal speed {}mm/s",
                speed as i64
            ));
        }
        let side = self.primitive_size_fields(crate::PrimitiveShape::Cube)[0].value;
        let cube = self
            .add_primitive(crate::PrimitiveShape::Cube, &[side; 3], false)?
            .expect("no selection active");
        let origin = self.project.plate_origin();
        let xy_offset = [origin.0, origin.1];
        let start = pattern_starting_point(&self.project, cube);
        let base = crate::calibration::pa_pattern::PaPatternConfig::from_settings(
            edited.settings(),
            is_bbl,
            &params,
            crate::calibration::pa_pattern_config::PaPatternPlacement {
                starting_point: start,
                xy_offset,
                speed_accel: None,
                writer_index: object_extruder_id(self.project.objects().get(cube).unwrap()),
            },
        );
        let (min, max) = selection::instance_bounding_box(&self.project, (cube, 0));
        let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        self.project.scale_calibration_volume(
            cube,
            [
                (base.print_size_x() + 4.0) / size[0],
                (base.print_size_y() + 4.0) / size[1],
                base.max_layer_z() / size[2],
            ],
        );
        let mut arranged = Vec::new();
        for _ in 0..speeds.len() * accels.len() {
            let mut item = super::super::arrange_job::polygon::instance_arrange_polygon(
                &self.project,
                (cube, 0),
            );
            item.bed_idx = 0;
            arranged.push(item);
        }
        let config = super::super::arrange_job::params::arrange_config(edited.settings())?;
        let ap = crate::arrangement::ArrangeParams::default();
        let bedpts = crate::arrangement::get_shrink_bedpts(&config, &ap);
        let bed = crate::arrangement::Bed::from_points(&bedpts);
        crate::arrangement::arrange(&mut arranged, &[], &bed, &ap);
        let (min, max) = selection::instance_bounding_box(&self.project, (cube, 0));
        let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        self.project.scale_calibration_volume(
            cube,
            [
                crate::calibration::pa_pattern::PaPatternConfig::handle_xy_size() / size[0],
                crate::calibration::pa_pattern::PaPatternConfig::handle_xy_size() / size[1],
                base.max_layer_z() / size[2],
            ],
        );
        let handle_offset = base.handle_pos_offset();
        let mut objects = Vec::new();
        let mut next_label = self.next_identify_id();
        for (test_idx, item) in arranged.iter().enumerate() {
            let tspd = speeds[test_idx % speeds.len()];
            let tacc = accels[test_idx / speeds.len()];
            let object = if test_idx == 0 {
                cube
            } else {
                let object = self.project.append_clone_object(cube, next_label);
                next_label = next_label.saturating_add(1);
                object
            };
            let name = format!("pa_pattern_{}_{}", tspd as i32, tacc as i32);
            self.project.rename_object(object, &name);
            if speeds.len() > 1 {
                let token = super::option_token("outer_wall_speed", &vec![tspd])?;
                self.set_object_option(object, "outer_wall_speed", Some(&token))?;
            }
            if accels.len() > 1 {
                let token = super::option_token("outer_wall_acceleration", &vec![tacc])?;
                self.set_object_option(object, "outer_wall_acceleration", Some(&token))?;
            }
            let plate_idx = item.bed_idx.max(0) as usize;
            while self.plates.plates.len() <= plate_idx {
                self.add_plate()?;
            }
            let plate_origin = self.plates.plate_origin(plate_idx);
            let translation = crate::Point3d::new(
                plate_origin[0]
                    + item.translation.x() as f64 * crate::arrangement::SCALING_FACTOR
                    + handle_offset[0],
                plate_origin[1]
                    + item.translation.y() as f64 * crate::arrangement::SCALING_FACTOR
                    + handle_offset[1],
                handle_offset[2],
            );
            let transform = crate::Transform3d::IDENTITY.pretranslated(translation);
            self.project.set_instance_transform(object, 0, transform);
            self.project.ensure_objects_on_bed(&[object]);
            self.notify_instance_update((object, 0), true);
            objects.push((object, tspd, tacc, plate_origin));
        }
        let edited_after = self.project.project_with_calibration_edits(&edits)?;
        let plates = self.plates();
        if let Some(plate) = plates.first() {
            let mut plate_objects: Vec<usize> =
                plate.instances.iter().map(|&(object, _)| object).collect();
            plate_objects.sort_unstable();
            plate_objects.dedup();
            let map = edited_after.refresh_pa_pattern_custom_gcodes(
                &plate_objects,
                plate.origin,
                0,
                &params,
            )?;
            if let Some(info) = map.get(&0) {
                self.project.set_plate_custom_gcodes(0, info.clone());
            }
        }
        self.finish_pressure_advance_calibration(Some(params))?;
        Ok(edits)
    }
}
