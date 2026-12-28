//! Calibration G-code hooks shared by all modes (`GCode.cpp:3428-3444,
//! 4068-4070, 4249-4259, 6525, 6766-6853, 10371-10402`) and the
//! `Calib_Temp_Tower` per-layer temperature branch.

use super::temperature;
use crate::CalibMode;
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

pub(super) fn mode(traversal: &PreparedPostClassicTraversal) -> CalibMode {
    traversal
        .calibration
        .map_or(CalibMode::None, |params| params.mode)
}

pub(super) fn is_active(traversal: &PreparedPostClassicTraversal) -> bool {
    mode(traversal) != CalibMode::None
}

/// `GCode.cpp:6774-6798`: the calibration switch runs after the layer-change
/// G-code and `_SET_FAN_SPEED_CHANGING_LAYER`, before the first-layer
/// acceleration and second-layer transition.
pub(super) fn append_layer(
    output: &mut Vec<u8>,
    state: &mut super::motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    layer_index: usize,
) {
    let Some(params) = traversal.calibration else {
        return;
    };
    match params.mode {
        CalibMode::TempTower => {
            let temperature = interpolate_value_across_layers(
                params.start as f32,
                params.end as f32,
                5.0,
                layer_index,
                state.total_layer_count,
            );
            let settings = &traversal.resolved.views;
            let multiple = state.extruders.multiple()
                && !settings.runtime_gcode.single_extruder_multi_material.0;
            let tool = multiple.then_some(state.extruders.active_id());
            temperature::append_logical(
                output,
                &settings.full.printer.gcode,
                temperature as u32,
                false,
                tool,
            );
        }
        _ => {}
    }
}

/// `GCode.cpp:10371-10402`, preserving the `float` arithmetic and lround
/// semantics of the original. `layer_index` is upstream `m_layer_index`
/// after `change_layer` (one-based).
pub(crate) fn interpolate_value_across_layers(
    start_value: f32,
    end_value: f32,
    step: f32,
    layer_index: usize,
    layer_count: usize,
) -> f32 {
    if layer_count <= 1 || layer_index <= 1 {
        return start_value;
    }
    let ratio = (layer_index as f32) / ((layer_count as f32) - 1.0);
    if step > 0.0 {
        let n_bands = ((end_value - start_value).abs() / step).round() as i32 + 1;
        let band = ((ratio * n_bands as f32) as i32).min(n_bands - 1);
        let sign = if end_value >= start_value { 1.0 } else { -1.0 };
        return start_value + sign * (band as f32) * step;
    }
    start_value + ratio * (end_value - start_value)
}
