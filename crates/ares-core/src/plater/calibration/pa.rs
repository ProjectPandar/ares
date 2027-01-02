//! `Plater::calib_pa` + `_calib_pa_tower` preparation
//! (`Plater.cpp:16903-17249`): a fresh pressure-advance tower project with
//! printed speed caps, object overrides, optional height cut and belt
//! counter-rotation/support setup. Calibration parameters stay execution-local.

use super::super::selection;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::temperature;
use crate::{
    BeltRotationAxis, CalibMode, CalibParams, CutPlacement, CutPlacementChoice, CutSeparate,
    PlaterSession, ProcessBrimType, ProcessSeamPosition, ProcessSeamScarfType,
    ProcessSupportBasePattern, ProcessSupportStyle, ProcessSupportType, ProfileSliceRequest,
    SliceError, geometry::Matrix3,
};

impl PlaterSession {
    /// `Plater::calib_pa` (`Plater.cpp:16903-16940`) for the PA Tower method.
    pub async fn calibrate_pressure_advance<'a>(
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
        let edits = match params.mode {
            CalibMode::PaTower => session.prepare_pa_tower(params.clone())?,
            CalibMode::PaLine => session.prepare_pa_line(params.clone())?,
            CalibMode::PaPattern => session.prepare_pa_pattern(params.clone())?,
            _ => return Ok((session, CalibrationPresetEdits::default())),
        };
        session.project.refresh_calibration_settings()?;
        session.refresh_calibration_input();
        Ok((session, edits))
    }

    pub(super) fn prepare_pa_line(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let edits = self.project.apply_pressure_advance_common_settings()?;
        self.finish_pressure_advance_calibration(Some(params))?;
        Ok(edits)
    }

    pub(super) fn prepare_pa_tower(
        &mut self,
        params: CalibParams,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        self.project.fold_calibration_volume_translation();
        let mut edits = self.project.apply_pressure_advance_calibration_settings()?;
        for (key, token) in [
            (
                "alternate_extra_wall",
                super::option_token("alternate_extra_wall", &false)?,
            ),
            (
                "seam_position",
                super::option_token("seam_position", &ProcessSeamPosition::Back)?,
            ),
            ("wall_loops", super::option_token("wall_loops", &2_i32)?),
            (
                "top_shell_layers",
                super::option_token("top_shell_layers", &0_i32)?,
            ),
            (
                "bottom_shell_layers",
                super::option_token("bottom_shell_layers", &0_i32)?,
            ),
            (
                "sparse_infill_density",
                super::option_token("sparse_infill_density", &0.0_f64)?,
            ),
            (
                "brim_type",
                super::option_token("brim_type", &ProcessBrimType::BrimEars)?,
            ),
            (
                "brim_object_gap",
                super::option_token("brim_object_gap", &0.0_f64)?,
            ),
            (
                "brim_ears_max_angle",
                super::option_token("brim_ears_max_angle", &135.0_f64)?,
            ),
            ("brim_width", super::option_token("brim_width", &6.0_f64)?),
            (
                "seam_slope_type",
                super::option_token("seam_slope_type", &ProcessSeamScarfType::None)?,
            ),
        ] {
            self.set_object_option(0, key, Some(&token))?;
        }
        let new_height = ((params.end - params.start) / params.step).ceil() + 1.0;
        let placement = CutPlacement {
            upper: CutPlacementChoice::KeepOrientation,
            lower: CutPlacementChoice::KeepOrientation,
        };
        let (min, max) = selection::instance_bounding_box(&self.project, (0, 0));
        if new_height < max[2] - min[2] {
            self.cut_horizontal(
                (0, 0),
                new_height,
                CutSeparate {
                    keep: [false, true],
                    placement,
                    keep_paint: false,
                },
            )?;
        }
        edits.merge(self.apply_belt_calibration_mode()?);
        self.finish_pressure_advance_calibration(Some(params))?;
        Ok(edits)
    }

    /// `_calib_apply_belt_mode` (`Plater.cpp:16806-16900`): counter-rotate
    /// the test objects in slicing space and enable the tree-support wedge.
    pub(super) fn apply_belt_calibration_mode(
        &mut self,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let settings = self.project.settings();
        if !settings.printer.remaining.belt_printer.0 {
            return Ok(CalibrationPresetEdits::default());
        }
        if !matches!(
            settings.printer.remaining.belt_slice_rotation,
            BeltRotationAxis::X | BeltRotationAxis::Y
        ) {
            return Ok(CalibrationPresetEdits::default());
        }
        let angle_rad =
            -settings.printer.remaining.belt_slice_rotation_angle.0 * std::f64::consts::PI / 180.0;
        if angle_rad.abs() <= temperature::EPSILON {
            return Ok(CalibrationPresetEdits::default());
        }
        let axis = settings.printer.remaining.belt_slice_rotation;
        let edits = self.project.disable_belt_calibration_skirt()?;
        let mut object_idxs = Vec::new();
        for object in 0..self.project.objects().len() {
            if self.project.objects()[object].instances().len() != 1 {
                continue;
            }
            object_idxs.push(object);
            self.prepare_belt_object(object, angle_rad, axis)?;
        }
        if object_idxs.len() > 1 {
            shift_belt_rows(&mut self.project, &object_idxs, angle_rad);
        }
        Ok(edits)
    }

    fn prepare_belt_object(
        &mut self,
        object: usize,
        angle_rad: f64,
        axis: BeltRotationAxis,
    ) -> Result<(), SliceError> {
        for (key, token) in [
            (
                "enable_support",
                super::option_token("enable_support", &true)?,
            ),
            (
                "support_type",
                super::option_token("support_type", &ProcessSupportType::TreeManual)?,
            ),
            (
                "support_style",
                super::option_token("support_style", &ProcessSupportStyle::TreeHybrid)?,
            ),
            (
                "support_on_build_plate_only",
                super::option_token("support_on_build_plate_only", &false)?,
            ),
            (
                "support_base_pattern",
                super::option_token(
                    "support_base_pattern",
                    &ProcessSupportBasePattern::Rectilinear,
                )?,
            ),
        ] {
            self.set_object_option(object, key, Some(&token))?;
        }
        let old = self.project.objects()[object].instances()[0].transform();
        let rotation_transform = super::super::eigen::rotation_transform(match axis {
            BeltRotationAxis::X => [angle_rad, 0.0, 0.0],
            _ => [0.0, angle_rad, 0.0],
        });
        let matrix = rotation_transform.as_matrix();
        let mut rows = [[0.0; 4]; 4];
        for (row, values) in rows.iter_mut().enumerate() {
            values[..3].copy_from_slice(&matrix[row][..3]);
        }
        rows[3][3] = 1.0;
        let rotation: Matrix3 = std::array::from_fn(|r| std::array::from_fn(|c| rows[r][c]));
        let transformed = super::super::transformation::rotated_instance(old, rotation);
        self.project.set_instance_transform(object, 0, transformed);
        self.project.ensure_objects_on_bed(&[object]);
        Ok(())
    }

    pub fn take_calibration_notices(&mut self) -> Vec<String> {
        std::mem::take(&mut self.calibration_notices)
    }

    pub(super) fn finish_pressure_advance_calibration(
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
}

fn object_y(project: &crate::Project, object: usize) -> f64 {
    project.objects()[object].instances()[0]
        .transform()
        .as_matrix()[1][3]
}

fn belt_rows(project: &crate::Project, mut sorted: Vec<usize>) -> Vec<Vec<usize>> {
    sorted.sort_by(|&a, &b| object_y(project, a).total_cmp(&object_y(project, b)));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    let mut row_y = f64::NAN;
    for object in sorted {
        let oy = object_y(project, object);
        if rows.is_empty() || oy - row_y > 1.0 {
            rows.push(Vec::new());
        }
        rows.last_mut().unwrap().push(object);
        row_y = oy;
    }
    rows
}

fn row_extent(project: &crate::Project, row: &[usize]) -> (f64, f64) {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for &object in row {
        let (lower, upper) = selection::instance_bounding_box(project, (object, 0));
        min = min.min(lower[1]);
        max = max.max(upper[1]);
    }
    (min, max)
}

fn shift_belt_rows(project: &mut crate::Project, object_idxs: &[usize], angle_rad: f64) {
    let rows = belt_rows(project, object_idxs.to_vec());
    let wedge_factor = angle_rad.tan().abs();
    let mut cursor = f64::NAN;
    for row in rows {
        let (rmin, rmax) = row_extent(project, &row);
        if cursor.is_nan() {
            cursor = rmin;
        }
        let shift = cursor - rmin;
        for &object in &row {
            let old = project.objects()[object].instances()[0].transform();
            let mut rows = *old.as_matrix();
            rows[1][3] += shift;
            project.set_instance_transform(object, 0, crate::Transform3d::from_rows(rows));
        }
        cursor += (rmax - rmin) * (1.0 + wedge_factor) + 5.0;
    }
}
