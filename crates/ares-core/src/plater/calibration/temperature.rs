//! `Plater::calib_temp` preparation (`Plater.cpp:17448-17740`): a fresh
//! project from the selected presets with the calibration model loaded and
//! edited through the ordinary plater operations. The model bytes are given
//! by the caller; `ares-core` has no filesystem access.

use crate::calibration::CalibrationPresetEdits;
use crate::calibration::temperature;
use crate::{
    CalibMode, CalibParams, CustomGCodeInfo, CustomGCodeMode, ProcessBrimType,
    ProcessSeamScarfType, ProfileSliceRequest, SliceError,
    gcode_processor::{CustomGCodeItem, CustomGCodeType},
};
use crate::{CutPlacement, CutPlacementChoice, CutSeparate, PlaterSession};

impl PlaterSession {
    /// `Plater::calib_temp` (`Plater.cpp:17448-17647`) with a fresh project
    /// from the caller's selected presets. The DRC model bytes are supplied by
    /// the caller; calibration parameters stay execution-local on the session
    /// and are never written into the saved project.
    pub async fn calibrate_temperature<'a>(
        input: Vec<u8>,
        request: impl crate::ProfileRequest<'a>,
        params: CalibParams,
    ) -> Result<(Self, CalibrationPresetEdits), SliceError> {
        let base = request.request();
        let placed = crate::GuiProfileSliceRequest(ProfileSliceRequest {
            placement: crate::Placement::Center,
            ..base
        });
        let mut session = Self::load_with_profiles(input, placed).await?;
        let edits = session.prepare_temperature(params.clone())?;
        if params.mode == CalibMode::TempTower {
            session.project.refresh_calibration_settings()?;
            session.refresh_calibration_input();
        }
        Ok((session, edits))
    }

    fn prepare_temperature(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        if params.mode != CalibMode::TempTower {
            return Ok(CalibrationPresetEdits::default());
        }
        self.project.fold_calibration_volume_translation();
        if self.project.settings().printer.remaining.belt_printer.0 {
            return self.prepare_belt_temperature(params);
        }
        let nozzle = temperature::nozzle_diameter(
            &self.project.settings().project.print.nozzle_diameter.0,
            params.extruder_id,
        );
        let start_temp = temperature::rounded_temperature(params.start);
        let scale = nozzle / temperature::BASE_NOZZLE_DIAMETER;
        let (upper, lower) = temperature::upright_cut_heights(params.start, params.end);
        let placement = CutPlacement {
            upper: CutPlacementChoice::KeepOrientation,
            lower: CutPlacementChoice::KeepOrientation,
        };
        let height = |session: &PlaterSession| {
            let (min, max) =
                super::super::selection::instance_bounding_box(&session.project, (0, 0));
            max[2] - min[2]
        };
        if let Some(z) = upper
            && z < height(self)
        {
            self.cut_horizontal(
                (0, 0),
                z,
                CutSeparate {
                    keep: [false, true],
                    placement,
                    keep_paint: false,
                },
            )?;
        }
        if let Some(z) = lower
            && z < height(self)
        {
            self.cut_horizontal(
                (0, 0),
                z,
                CutSeparate {
                    keep: [true, false],
                    placement,
                    keep_paint: false,
                },
            )?;
        }
        if params.nozzle_based_resize && (scale - 1.0).abs() > crate::calibration::EPSILON {
            self.project.scale_calibration_volume(0, [scale; 3]);
        }
        self.project.ensure_objects_on_bed(&[0]);

        let edits = self.project.apply_temperature_calibration_settings(
            start_temp,
            nozzle,
            params.nozzle_based_resize,
        )?;
        if params.nozzle_based_resize {
            let token = super::option_token("layer_height", &(nozzle / 2.0))?;
            self.set_object_option(0, "layer_height", Some(&token))?;
        }
        for (key, token) in [
            (
                "brim_type",
                super::option_token("brim_type", &ProcessBrimType::OuterOnly)?,
            ),
            ("brim_width", super::option_token("brim_width", &5.0_f64)?),
            (
                "brim_object_gap",
                super::option_token("brim_object_gap", &0.0_f64)?,
            ),
            (
                "alternate_extra_wall",
                super::option_token("alternate_extra_wall", &false)?,
            ),
            (
                "seam_slope_type",
                super::option_token("seam_slope_type", &ProcessSeamScarfType::None)?,
            ),
            (
                "overhang_reverse",
                super::option_token("overhang_reverse", &false)?,
            ),
            (
                "precise_z_height",
                super::option_token("precise_z_height", &false)?,
            ),
        ] {
            self.set_object_option(0, key, Some(&token))?;
        }
        self.finish_temperature_calibration(Some(params))?;
        Ok(edits)
    }

    pub(super) fn refresh_calibration_input(&mut self) {
        self.input =
            super::super::session::SessionInput::Model(Box::new(self.project.copy_stl_model()));
    }

    /// Store the prepared project as the saved 3MF representation the refresh
    /// pass and the pinned probe load.
    fn finish_temperature_calibration(
        &mut self,
        params: Option<CalibParams>,
    ) -> Result<(), SliceError> {
        self.calibration = params;
        self.loaded_instances = self
            .project
            .objects()
            .iter()
            .map(|object| {
                (
                    object.id(),
                    object
                        .instances()
                        .iter()
                        .map(|instance| instance.instance_id())
                        .collect(),
                )
            })
            .collect();
        self.refresh_calibration_input();
        Ok(())
    }

    fn nozzle_diameter(&self, extruder_id: i32) -> f64 {
        temperature::nozzle_diameter(
            &self.project.settings().project.print.nozzle_diameter.0,
            extruder_id,
        )
    }

    fn bed_center_x(&self) -> f64 {
        let points = &self.project.settings().printer.remaining.printable_area.0;
        let Some(first) = points.first() else {
            return 0.0;
        };
        let (min, max) = points
            .iter()
            .skip(1)
            .fold((first.x, first.x), |(min, max), point| {
                (min.min(point.x), max.max(point.x))
            });
        (min + max) * 0.5
    }

    fn belt_angle_radians(&self) -> f64 {
        use crate::BeltRotationAxis;
        let settings = self.project.settings();
        if !settings.printer.remaining.belt_printer.0 {
            return 0.0;
        }
        if !matches!(
            settings.printer.remaining.belt_slice_rotation,
            BeltRotationAxis::X | BeltRotationAxis::Y
        ) {
            return 0.0;
        }
        let radians =
            -settings.printer.remaining.belt_slice_rotation_angle.0 * std::f64::consts::PI / 180.0;
        if radians.abs() > crate::calibration::EPSILON {
            radians.abs()
        } else {
            0.0
        }
    }

    fn prepare_belt_temperature(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        if params.test_model < 1 {
            self.prepare_belt_sectioned(params)
        } else {
            self.prepare_belt_overhang(params)
        }
    }

    fn prepare_belt_sectioned(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let nozzle = self.nozzle_diameter(params.extruder_id);
        let start_temp = temperature::rounded_temperature(params.start);
        let end_temp = temperature::rounded_temperature(params.end);
        let n_blocks = ((start_temp - end_temp) / temperature::TEMPERATURE_STEP + 1).max(1);
        let scale = nozzle / temperature::BASE_NOZZLE_DIAMETER;
        let placement = CutPlacement {
            upper: CutPlacementChoice::KeepOrientation,
            lower: CutPlacementChoice::KeepOrientation,
        };
        let template = self.project.objects()[0].clone();
        let height = |session: &PlaterSession, object: usize| {
            let (min, max) =
                super::super::selection::instance_bounding_box(&session.project, (object, 0));
            max[2] - min[2]
        };
        let mut blocks = Vec::new();
        for index in 0..n_blocks {
            let temp = start_temp - index * temperature::TEMPERATURE_STEP;
            let object = if index == 0 {
                0
            } else {
                let identify = self.next_identify_id();
                let appended = self.project.append_clipboard_object(&template, identify);
                self.notify_instance_update((appended, 0), true);
                appended
            };
            let block_bottom = ((500 - temp) as f64 / f64::from(temperature::TEMPERATURE_STEP))
                .round()
                * temperature::BASE_BLOCK_HEIGHT;
            if block_bottom + temperature::BASE_BLOCK_HEIGHT < height(self, object) {
                self.cut_horizontal(
                    (object, 0),
                    block_bottom + temperature::BASE_BLOCK_HEIGHT - crate::calibration::EPSILON,
                    CutSeparate {
                        keep: [false, true],
                        placement,
                        keep_paint: false,
                    },
                )?;
            }
            if block_bottom > 0.0 {
                self.cut_horizontal(
                    (object, 0),
                    block_bottom + crate::calibration::EPSILON,
                    CutSeparate {
                        keep: [true, false],
                        placement,
                        keep_paint: false,
                    },
                )?;
            }
            if (scale - 1.0).abs() > crate::calibration::EPSILON {
                self.scale_instance(object, 0, [scale; 3])?;
            }
            self.project.ensure_objects_on_bed(&[object]);
            self.project.rename_object(object, &format!("temp_{temp}"));
            let token = super::option_token("layer_height", &(nozzle / 2.0))?;
            self.set_object_option(object, "layer_height", Some(&token))?;
            for (key, token) in [
                (
                    "alternate_extra_wall",
                    super::option_token("alternate_extra_wall", &false)?,
                ),
                (
                    "seam_slope_type",
                    super::option_token("seam_slope_type", &ProcessSeamScarfType::None)?,
                ),
                (
                    "overhang_reverse",
                    super::option_token("overhang_reverse", &false)?,
                ),
                (
                    "precise_z_height",
                    super::option_token("precise_z_height", &false)?,
                ),
            ] {
                self.set_object_option(object, key, Some(&token))?;
            }
            blocks.push(object);
        }
        let angle = self.belt_angle_radians();
        let cot = 1.0 / angle.tan().max(0.1);
        let mut cursor = 20.0;
        for object in blocks {
            let (min, max) =
                super::super::selection::instance_bounding_box(&self.project, (object, 0));
            let size_y = max[1] - min[1];
            let size_z = max[2] - min[2];
            self.translate_instance(object, 0, [0.0, cursor - min[1], 0.0])?;
            cursor += size_y + size_z * cot + 5.0;
        }
        let edits = self
            .project
            .apply_belt_sectioned_calibration_settings(start_temp, nozzle)?;
        self.finish_temperature_calibration(Some(params))?;
        Ok(edits)
    }

    fn prepare_belt_overhang(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let start_temp = temperature::rounded_temperature(params.start);
        let end_temp = temperature::rounded_temperature(params.end);
        let step = if start_temp >= end_temp {
            -temperature::TEMPERATURE_STEP
        } else {
            temperature::TEMPERATURE_STEP
        };
        let mut temps = Vec::new();
        let mut value = start_temp;
        while (step < 0 && value >= end_temp) || (step > 0 && value <= end_temp) {
            temps.push(value);
            value += step;
        }
        if temps.is_empty() {
            temps.push(start_temp);
        }
        let (min, max) = super::super::selection::instance_bounding_box(&self.project, (0, 0));
        let shift_x = self.bed_center_x() - (min[0] + max[0]) * 0.5;
        self.translate_instance(0, 0, [shift_x, -min[1], 0.0])?;
        for (key, token) in [
            (
                "brim_type",
                super::option_token("brim_type", &ProcessBrimType::NoBrim)?,
            ),
            (
                "seam_slope_type",
                super::option_token("seam_slope_type", &ProcessSeamScarfType::None)?,
            ),
            (
                "overhang_reverse",
                super::option_token("overhang_reverse", &false)?,
            ),
        ] {
            self.set_object_option(0, key, Some(&token))?;
        }
        let edits = self
            .project
            .apply_belt_overhang_calibration_settings(temps[0])?;
        const PITCH_Y: f64 = 74.718;
        let angle = self
            .project
            .settings()
            .printer
            .remaining
            .belt_slice_rotation_angle
            .0;
        let zone_topz = PITCH_Y * (angle * std::f64::consts::PI / 180.0).cos();
        let layer_height = self.project.settings().process.object.layer_height.0;
        let into_provino = 70.0 * layer_height;
        let gcodes = temps
            .iter()
            .enumerate()
            .skip(1)
            .map(|(index, &temp)| CustomGCodeItem {
                print_z: index as f64 * zone_topz + into_provino,
                kind: CustomGCodeType::Custom,
                raw_kind: CustomGCodeType::Custom.number(),
                extruder: 1,
                color: String::new(),
                extra: format!("M104 S{temp} ; belt temp zone {temp}"),
            })
            .collect();
        self.project.set_plate_custom_gcodes(
            0,
            CustomGCodeInfo {
                mode: CustomGCodeMode::SingleExtruder,
                gcodes,
            },
        );
        self.finish_temperature_calibration(None)?;
        Ok(edits)
    }
}
