//! `Plater::calib_VFA` arithmetic (`Plater.cpp:17886-17968`,
//! `GCode.cpp:6844-6852,10371-10402`, `calib.hpp:65-67`).

/// `libslic3r.h:52` `EPSILON`.
pub(crate) const EPSILON: f64 = 1e-4;
/// `calib.hpp:65`: printed layers per speed block.
pub(crate) const LAYERS_PER_BLOCK: f64 = 25.0;
/// `calib.hpp:66`: base block height of the reference model.
pub(crate) const BASE_BLOCK_HEIGHT: f64 = 5.0;
/// `calib.hpp:67`: base nozzle diameter of the reference model.
pub(crate) const BASE_NOZZLE_DIAMETER: f64 = 0.4;

/// `Plater.cpp:17900-17908`: nozzle diameter at the clamped extruder index,
/// falling back to 0.4 when missing or non-positive.
pub(crate) fn nozzle_diameter(values: &[crate::options::OrcaFloat], extruder_id: i32) -> f64 {
    let mut nozzle = BASE_NOZZLE_DIAMETER;
    if let Some(last) = values.len().checked_sub(1) {
        let index = usize::try_from(extruder_id.max(0)).unwrap_or(0).min(last);
        nozzle = values[index].0;
    }
    if nozzle <= 0.0 {
        BASE_NOZZLE_DIAMETER
    } else {
        nozzle
    }
}

/// `Plater.cpp:17911`: the dialog's resolved layer height, else nozzle / 2.
pub(crate) fn layer_height(vfa_layer_height: f64, nozzle: f64) -> f64 {
    if vfa_layer_height > 0.0 {
        vfa_layer_height
    } else {
        nozzle / 2.0
    }
}

/// `Plater.cpp:17918`: `5.0 * ((end - start) / step + 1) - EPSILON`.
pub(crate) fn cut_height(start: f64, end: f64, step: f64) -> f64 {
    BASE_BLOCK_HEIGHT * ((end - start) / step + 1.0) - EPSILON
}

/// `Plater.cpp:17927-17928`: XY and Z scale factors when resizing.
pub(crate) fn scale(nozzle: f64, layer_height: f64) -> (f64, f64) {
    (
        nozzle / BASE_NOZZLE_DIAMETER,
        (LAYERS_PER_BLOCK * layer_height) / BASE_BLOCK_HEIGHT,
    )
}
use serde::Serialize;

use crate::{ConfigOverrides, FloatOrPercent, OrcaFloat, PresetCatalogHandle, SliceError};

/// `VFA_Test_Dlg::on_start` inputs (`calib_dlg.cpp:886-1027`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VfaDialogParams {
    pub start: f64,
    pub end: f64,
    pub step: f64,
    pub resize: bool,
    pub auto_adjust: bool,
}

/// Which of the original's three clamped-speed questions applies.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VfaClampQuestion {
    ContinueAnyway,
    EnableAutoAdjust,
    EnableAutoScaleAndAutoAdjust,
}

/// `VFA_Test_Dlg::on_start`'s result (`calib_dlg.cpp:950-1026`). Text is
/// already formatted with the original `%.0f` / `%.1f` / `%.2f` shapes.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum VfaAdjustment {
    Nothing,
    #[serde(rename_all = "camelCase")]
    LayerHeightReduced {
        layer_height: f64,
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    LayerHeightAndEndLowered {
        layer_height: f64,
        end: f64,
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    SpeedClamped {
        question: VfaClampQuestion,
        text: String,
    },
}

fn get_at(values: &[OrcaFloat], extruder_id: i32, fallback: f64) -> f64 {
    if values.is_empty() {
        return fallback;
    }
    let index = usize::try_from(extruder_id.max(0))
        .unwrap_or(0)
        .min(values.len() - 1);
    values[index].0
}

fn absolute_width(width: FloatOrPercent, nozzle: f64) -> f64 {
    match width {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(percent) => nozzle * percent.0 / 100.0,
    }
}

/// `VFA_Test_Dlg::on_start` (`calib_dlg.cpp:899-1026`): decide whether the
/// requested VFA tower needs a lower layer height, a lower end speed, or only
/// a clamped-speed confirmation, using the composed selected presets and the
/// compatible process presets.
pub fn vfa_adjustment(
    catalog: &PresetCatalogHandle,
    selection_json: &str,
    overrides: &ConfigOverrides,
    params: VfaDialogParams,
) -> Result<VfaAdjustment, SliceError> {
    let selection = crate::profiles::parse_selection(selection_json)?;
    let settings = catalog.composed_settings(&selection, overrides.preset_edits(), overrides)?;
    let printer = selection.machine().ok_or_else(|| {
        SliceError::InvalidInput("VFA calibration needs a selected printer".to_owned())
    })?;
    let extruder = 0;
    let nozzle_diameter = get_at(&settings.project.print.nozzle_diameter.0, extruder, 0.4);
    let preset_lh = settings.process.object.layer_height.0;
    let preset_lh = if preset_lh > 0.0 {
        preset_lh
    } else {
        nozzle_diameter / 2.0
    };
    let default_lh = if params.resize {
        nozzle_diameter / 2.0
    } else {
        preset_lh
    };
    let max_vol = get_at(
        &settings.filament.gcode.filament_max_volumetric_speed.0,
        extruder,
        0.0,
    );
    let machine_min_lh = get_at(&settings.project.print.min_layer_height.0, extruder, 0.0);
    let machine_max_lh = get_at(&settings.project.print.max_layer_height.0, extruder, 0.0);
    let outer = absolute_width(
        settings.process.region.outer_wall_line_width,
        nozzle_diameter,
    );
    let line = absolute_width(settings.process.object.line_width, nozzle_diameter);
    let line_width = if outer > 0.0 {
        outer
    } else if line > 0.0 {
        line
    } else {
        nozzle_diameter
    };
    let speed_limit = |lh: f64| -> Result<f64, SliceError> {
        let mm3 = crate::project_slice::calibration_flow_volume(line_width, lh)?;
        Ok(if mm3 > 0.0 { max_vol / mm3 } else { 1e9 })
    };
    let clamp_text = |question: &str| -> Result<String, SliceError> {
        Ok(format!(
            "The end speed ({:.0} mm/s) exceeds the filament's maximum volumetric speed ({:.1} mm³/s), which limits the outer wall to about {:.0} mm/s at this line width and layer height.\nSpeeds above this will be clamped, so the upper blocks of the tower will not print at the requested speed.\n\n{question}",
            params.end,
            max_vol,
            speed_limit(default_lh)?,
        ))
    };
    if !(max_vol > 0.0 && nozzle_diameter > 0.0 && params.end > speed_limit(default_lh)?) {
        return Ok(VfaAdjustment::Nothing);
    }
    if params.auto_adjust && params.resize {
        let mut candidates: Vec<f64> = catalog
            .compatible_process_layer_heights(printer)?
            .into_iter()
            .filter(|lh| {
                !(machine_min_lh > 0.0 && *lh < machine_min_lh - 1e-6)
                    && !(machine_max_lh > 0.0 && *lh > machine_max_lh + 1e-6)
            })
            .collect();
        candidates.sort_by(|a, b| a.total_cmp(b));
        let mut unique: Vec<f64> = Vec::with_capacity(candidates.len());
        for lh in candidates {
            if unique.last().is_none_or(|last| (lh - last).abs() >= 1e-6) {
                unique.push(lh);
            }
        }
        let mut chosen_lh = 0.0;
        for &lh in unique.iter().rev() {
            if lh > default_lh + 1e-6 {
                continue;
            }
            if speed_limit(lh)? >= params.end {
                chosen_lh = lh;
                break;
            }
        }
        if chosen_lh > 0.0 {
            let text = format!(
                "The end speed ({:.0} mm/s) exceeds the filament's maximum volumetric speed ({:.1} mm³/s) at the default layer height ({:.2} mm).\n\nThe layer height has been reduced to {:.2} mm (a value used by this printer's profiles) so the tower can reach the requested speed.",
                params.end, max_vol, default_lh, chosen_lh,
            );
            return Ok(VfaAdjustment::LayerHeightReduced {
                layer_height: chosen_lh,
                text,
            });
        }
        if let Some(&min_lh) = unique.first() {
            let reachable = speed_limit(min_lh)?;
            let mut new_end = (reachable / params.step).floor() * params.step;
            if new_end < params.start + params.step {
                new_end = params.start + params.step;
            }
            let text = format!(
                "Even at the smallest layer height used by this printer's profiles ({:.2} mm) the end speed ({:.0} mm/s) exceeds the filament's maximum volumetric speed ({:.1} mm³/s).\n\nThe layer height will be set to {:.2} mm and the end speed lowered to {:.0} mm/s.\n\nContinue?",
                min_lh, params.end, max_vol, min_lh, new_end,
            );
            return Ok(VfaAdjustment::LayerHeightAndEndLowered {
                layer_height: min_lh,
                end: new_end,
                text,
            });
        }
        return Ok(VfaAdjustment::SpeedClamped {
            question: VfaClampQuestion::ContinueAnyway,
            text: clamp_text("Continue anyway?")?,
        });
    }
    let (question, question_text) = if params.resize {
        (
            VfaClampQuestion::EnableAutoAdjust,
            r#"Enable "Auto-adjust" to fix this automatically, or continue anyway?"#,
        )
    } else {
        (
            VfaClampQuestion::EnableAutoScaleAndAutoAdjust,
            r#"Enable "Auto-scale for nozzle" and "Auto-adjust" to fix this automatically, or continue anyway?"#,
        )
    };
    Ok(VfaAdjustment::SpeedClamped {
        question,
        text: clamp_text(question_text)?,
    })
}
