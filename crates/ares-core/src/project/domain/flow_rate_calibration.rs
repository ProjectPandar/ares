//! Flow-rate calibration writes (`Plater.cpp:17270-17434`): per-object
//! options from the model names and the process/printer preset edits. The
//! scaling and belt setup live in the plater session.

use super::Project;
use super::pressure_advance_calibration::parameter_index;
use crate::SliceError;
use crate::calibration::CalibrationPresetEdits;
use crate::calibration::edits::{object_token, scalar_token};
use crate::calibration::flow_rate;
use crate::options::{Nullable, OrcaFloat};
use crate::{
    FlowRateParams, ProcessCenterOfSurfacePattern, ProcessExtraBridgeLayer, ProcessGapFillTarget,
    ProcessInfillPattern, ProcessIroningType, ProcessSeamScarfType, ProcessSurfaceFillOrder,
};

fn nullable_get_at(values: &[Nullable<OrcaFloat>], index: usize) -> f64 {
    match values.get(index).or_else(|| values.first()) {
        Some(Nullable::Value(value)) => value.0,
        Some(Nullable::Nil) | None => f64::NAN,
    }
}

impl Project {
    fn flow_rate_speeds(
        &self,
        key: &str,
        line_width: f32,
        layer_height: f32,
        linear: bool,
        pass: i32,
    ) -> Result<Vec<Option<f64>>, SliceError> {
        let extruder_nums = self.settings.project.print.nozzle_diameter.0.len().max(1);
        let extruder_types = &self.settings.printer.gcode.extruder_type.0;
        let volume_types = &self.settings.project.gcode.nozzle_volume_type.0;
        let (variants, speeds, ratios) = self.slot_one_filament_values();
        let groups = &self.settings.printer.remaining.extruder_variant_list.0;
        let volume = flow_rate::flow_volume(line_width, layer_height)?;
        let target = match key {
            "internal_solid_infill_speed" => {
                &self.settings.process.region.internal_solid_infill_speed.0
            }
            _ => &self.settings.process.region.top_surface_speed.0,
        };
        let mut values = Vec::with_capacity(extruder_nums * volume_types.len());
        for index in 0..extruder_nums {
            let extruder_type = extruder_types.get(index).copied().unwrap_or_default();
            let volume_type = volume_types.get(index).copied().unwrap_or_default();
            let variant = crate::options::canonical_variant(extruder_type, volume_type);
            let filament_index = crate::options::get_index_for_extruder(
                (index as i32 + 1, &variant),
                None,
                &variants,
                groups,
                1,
            )
            .unwrap_or(0);
            let max_vol = speeds
                .get(filament_index)
                .or_else(|| speeds.first())
                .copied()
                .unwrap_or(0.0);
            let cur_flowrate = ratios
                .get(filament_index)
                .or_else(|| ratios.first())
                .copied()
                .unwrap_or(f64::NAN);
            let max_speed = flow_rate::max_speed(max_vol, cur_flowrate, volume, linear, pass);
            let print_index = parameter_index(
                &self.settings,
                key,
                index as i32,
                extruder_type,
                volume_type,
            );
            let speed = flow_rate::capped_speed(nullable_get_at(target, print_index), max_speed);
            let value = (!speed.is_nan()).then_some(speed);
            values.extend(std::iter::repeat_n(value, volume_types.len()));
        }
        Ok(values)
    }

    fn top_solid_flow_ratio_count(&self, object: usize) -> usize {
        self.object_config(object)
            .get("top_solid_infill_flow_ratio")
            .map_or(1, |value| value.split(',').count())
    }

    fn write_flow_rate_object(
        &mut self,
        object: usize,
        params: FlowRateParams,
        cur_flowrate: f64,
        infill_line_width: f32,
        internal_speed: &[Option<f64>],
        top_speed: &[Option<f64>],
    ) -> Result<(), SliceError> {
        self.ensure_objects_on_bed(&[object]);
        let modifier = flow_rate::parse_modifier(self.objects[object].name());
        let print_flow_ratio = flow_rate::flow_ratio(params.linear, cur_flowrate, modifier);
        let flow_ratios = vec![1.0_f32; self.top_solid_flow_ratio_count(object)];
        let line_width =
            serde_json::json!({"value": f64::from(infill_line_width), "percent": false});
        let min_width_top_surface = serde_json::json!({"value": 100.0, "percent": true});
        let writes = [
            ("wall_loops", object_token("wall_loops", &1_i32)?),
            (
                "only_one_wall_top",
                object_token("only_one_wall_top", &true)?,
            ),
            (
                "thick_internal_bridges",
                object_token("thick_internal_bridges", &false)?,
            ),
            (
                "enable_extra_bridge_layer",
                object_token(
                    "enable_extra_bridge_layer",
                    &ProcessExtraBridgeLayer::Disabled,
                )?,
            ),
            (
                "internal_bridge_density",
                object_token("internal_bridge_density", &100.0_f64)?,
            ),
            (
                "sparse_infill_density",
                object_token("sparse_infill_density", &35.0_f64)?,
            ),
            (
                "min_width_top_surface",
                object_token("min_width_top_surface", &min_width_top_surface)?,
            ),
            (
                "bottom_shell_layers",
                object_token("bottom_shell_layers", &2_i32)?,
            ),
            (
                "top_shell_layers",
                object_token("top_shell_layers", &5_i32)?,
            ),
            (
                "top_shell_thickness",
                object_token("top_shell_thickness", &0.0_f64)?,
            ),
            (
                "bottom_shell_thickness",
                object_token("bottom_shell_thickness", &0.0_f64)?,
            ),
            ("detect_thin_wall", object_token("detect_thin_wall", &true)?),
            (
                "filter_out_gap_fill",
                object_token("filter_out_gap_fill", &0.0_f64)?,
            ),
            (
                "sparse_infill_pattern",
                object_token("sparse_infill_pattern", &ProcessInfillPattern::Rectilinear)?,
            ),
            ("fill_multiline", object_token("fill_multiline", &1_i32)?),
            (
                "top_surface_line_width",
                object_token("top_surface_line_width", &line_width)?,
            ),
            (
                "internal_solid_infill_line_width",
                object_token("internal_solid_infill_line_width", &line_width)?,
            ),
            (
                "top_surface_pattern",
                object_token("top_surface_pattern", &params.pattern)?,
            ),
            (
                "top_solid_infill_flow_ratio",
                object_token("top_solid_infill_flow_ratio", &flow_ratios)?,
            ),
            (
                "infill_direction",
                object_token("infill_direction", &45.0_f64)?,
            ),
            (
                "solid_infill_direction",
                object_token("solid_infill_direction", &135.0_f64)?,
            ),
            (
                "center_of_surface_pattern",
                object_token(
                    "center_of_surface_pattern",
                    &ProcessCenterOfSurfacePattern::EachSurface,
                )?,
            ),
            (
                "separated_infills",
                object_token("separated_infills", &false)?,
            ),
            (
                "align_infill_direction_to_model",
                object_token("align_infill_direction_to_model", &true)?,
            ),
            (
                "ironing_type",
                object_token("ironing_type", &ProcessIroningType::NoIroning)?,
            ),
            (
                "internal_solid_infill_speed",
                object_token("internal_solid_infill_speed", &internal_speed)?,
            ),
            (
                "top_surface_speed",
                object_token("top_surface_speed", &top_speed)?,
            ),
            (
                "seam_slope_type",
                object_token("seam_slope_type", &ProcessSeamScarfType::None)?,
            ),
            (
                "gap_fill_target",
                object_token("gap_fill_target", &ProcessGapFillTarget::Nowhere)?,
            ),
            (
                "calib_flowrate_topinfill_special_order",
                object_token("calib_flowrate_topinfill_special_order", &true)?,
            ),
            (
                "top_surface_fill_order",
                object_token("top_surface_fill_order", &ProcessSurfaceFillOrder::Default)?,
            ),
            (
                "print_flow_ratio",
                object_token("print_flow_ratio", &print_flow_ratio)?,
            ),
        ];
        for (key, value) in writes {
            self.set_object_option(object, key, Some(&value))?;
        }
        Ok(())
    }

    /// `Plater.cpp:17305-17390`: per-object flow writes and the preset edits.
    pub(crate) fn apply_flow_rate_calibration_settings(
        &mut self,
        params: FlowRateParams,
        nozzle_diameter: f32,
        layer_height: f64,
        first_layer_height: f64,
    ) -> Result<CalibrationPresetEdits, SliceError> {
        let cur_flowrate = nullable_get_at(&self.settings.filament.gcode.filament_flow_ratio, 0);
        let infill_line_width = nozzle_diameter * 1.2_f32;
        let layer_height_f32 = layer_height as f32;
        let internal_speed = self.flow_rate_speeds(
            "internal_solid_infill_speed",
            infill_line_width,
            layer_height_f32,
            params.linear,
            params.pass,
        )?;
        let top_speed = self.flow_rate_speeds(
            "top_surface_speed",
            infill_line_width,
            layer_height_f32,
            params.linear,
            params.pass,
        )?;
        for object in 0..self.objects.len() {
            self.write_flow_rate_object(
                object,
                params,
                cur_flowrate,
                infill_line_width,
                &internal_speed,
                &top_speed,
            )?;
        }
        let mut edits = CalibrationPresetEdits::default();
        edits.process_scalar(
            self,
            "max_volumetric_extrusion_rate_slope",
            scalar_token("max_volumetric_extrusion_rate_slope", &0.0_f64)?,
        );
        edits.process_scalar(
            self,
            "layer_height",
            scalar_token("layer_height", &layer_height)?,
        );
        edits.process_scalar(
            self,
            "alternate_extra_wall",
            scalar_token("alternate_extra_wall", &false)?,
        );
        edits.process_scalar(
            self,
            "initial_layer_print_height",
            scalar_token("initial_layer_print_height", &first_layer_height)?,
        );
        edits.process_scalar(
            self,
            "reduce_crossing_wall",
            scalar_token("reduce_crossing_wall", &true)?,
        );
        edits.process_scalar(
            self,
            "enable_wrapping_detection",
            scalar_token("enable_wrapping_detection", &false)?,
        );
        edits.printer_scalar(
            self,
            "resonance_avoidance",
            scalar_token("resonance_avoidance", &false)?,
        );
        Ok(edits)
    }
}
