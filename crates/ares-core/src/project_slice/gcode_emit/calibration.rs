//! Calibration G-code hooks shared by all modes (`GCode.cpp:3428-3444,
//! 4068-4070, 4249-4259, 6525, 6766-6853, 10371-10402`), the
//! `Calib_Temp_Tower` per-layer temperature branch and the
//! `Calib_PA_Tower` per-layer pressure-advance branch.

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

/// Per-layer inputs of the calibration switch.
pub(super) struct CalibrationLayer {
    pub(super) index: usize,
    pub(super) z: f64,
    pub(super) object_index: usize,
}

/// `GCode.cpp:6774-6798`: the calibration switch runs after the layer-change
/// G-code and `_SET_FAN_SPEED_CHANGING_LAYER`, before the first-layer
/// acceleration and second-layer transition.
pub(super) fn append_layer(
    output: &mut Vec<u8>,
    state: &mut super::motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    layer: CalibrationLayer,
) {
    let Some(params) = traversal.calibration else {
        return;
    };
    if params.mode != CalibMode::PaTower && params.mode != CalibMode::TempTower {
        return;
    }
    let settings = &traversal.resolved.views;
    let belt = settings.full.printer.remaining.belt_printer.0;
    let mut object_name = None;
    let mut object_z = None;
    if belt {
        let (resolved, _) = traversal.print_object_config(layer.object_index);
        object_name = traversal
            .project
            .objects()
            .get(resolved.source_object_index)
            .map(|object| object.name());
        let object = &traversal.objects[layer.object_index];
        let layers = object.physical_layers();
        let z_min = layers.iter().enumerate().find_map(|(index, layer)| {
            object
                .records
                .get(index)
                .is_some_and(|record| record.is_some())
                .then_some(layer.print_z)
        });
        if let (Some(min), Some(max)) = (z_min, layers.last().map(|layer| layer.print_z)) {
            object_z = Some((min, max));
        }
    }
    if params.mode == CalibMode::PaTower {
        // GCode.cpp:6819-6820: writer().set_pressure_advance(interpolate(...))
        // with the default tool=-1; the belt span comes from the object layers.
        let pa = if let Some(z_span) = object_z {
            interpolate_in_object(
                params.start as f32,
                params.end as f32,
                params.step as f32,
                layer.z,
                z_span,
            )
        } else {
            interpolate_value_across_layers(
                params.start as f32,
                params.end as f32,
                params.step as f32,
                layer.index,
                state.total_layer_count,
            )
        };
        let command = super::pressure_advance::command(
            f64::from(pa),
            settings.full.printer.gcode.gcode_flavor,
            super::tags::Tags::of(traversal).is_bbl(),
            None,
        );
        output.extend_from_slice(command.as_bytes());
        return;
    }
    let sectioned = if belt {
        object_name
            .and_then(sectioned_temperature)
            .filter(|&temperature| temperature > 0)
            .map(|temperature| temperature as f32)
    } else {
        None
    };
    let temperature = if let Some(temperature) = sectioned {
        temperature
    } else if let Some(z_span) = object_z {
        interpolate_in_object(params.start as f32, params.end as f32, 5.0, layer.z, z_span)
    } else {
        interpolate_value_across_layers(
            params.start as f32,
            params.end as f32,
            5.0,
            layer.index,
            state.total_layer_count,
        )
    };
    let multiple =
        state.extruders.multiple() && !settings.runtime_gcode.single_extruder_multi_material.0;
    let tool = multiple.then_some(state.extruders.active_id());
    temperature::append_logical(
        output,
        &settings.full.printer.gcode,
        temperature as u32,
        false,
        tool,
    );
}

/// `sscanf(name, "temp_%d", &temperature)`: leading digits are enough and the
/// rest of the object name is ignored (`temp_230 copy` is 230).
fn sectioned_temperature(name: &str) -> Option<i32> {
    let rest = name.strip_prefix("temp_")?.trim_start();
    let bytes = rest.as_bytes();
    let mut end = usize::from(
        bytes
            .first()
            .is_some_and(|byte| *byte == b'+' || *byte == b'-'),
    );
    let digits_start = end;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == digits_start {
        return None;
    }
    rest[..end].parse().ok()
}

fn band_value(start_value: f32, end_value: f32, step: f32, ratio: f32) -> f32 {
    if step > 0.0 {
        let n_bands = ((end_value - start_value).abs() / step).round() as i32 + 1;
        let band = ((ratio * n_bands as f32) as i32).min(n_bands - 1);
        let sign = if end_value >= start_value { 1.0 } else { -1.0 };
        return start_value + sign * (band as f32) * step;
    }
    start_value + ratio * (end_value - start_value)
}

/// `GCode.cpp:10371-10402` belt branch: object own Z span (`z_min` first layer with
/// slices, `z_max` last layer print_z); before/at the bottom or degenerate span uses
/// the start value.
fn interpolate_in_object(
    start_value: f32,
    end_value: f32,
    step: f32,
    layer_z: f64,
    (z_min, z_max): (f64, f64),
) -> f32 {
    if layer_z <= z_min + 1e-4 || z_max - z_min <= 1e-4 {
        return start_value;
    }
    let ratio = ((layer_z - z_min) / (z_max - z_min)).min(1.0) as f32;
    band_value(start_value, end_value, step, ratio)
}

/// `GCode.cpp:10371-10402`, preserving the `float` arithmetic and lround
/// semantics of the original. `layer_index` is upstream `m_layer_index`
/// after `change_layer` (zero-based).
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
    band_value(start_value, end_value, step, ratio)
}

#[cfg(test)]
mod tests {
    use super::sectioned_temperature;

    #[test]
    fn sectioned_temperature_reads_sscanf_prefix() {
        assert_eq!(sectioned_temperature("temp_230"), Some(230));
        assert_eq!(sectioned_temperature("temp_230 copy"), Some(230));
        assert_eq!(sectioned_temperature("temp_230x"), Some(230));
        assert_eq!(sectioned_temperature("temp_+230"), Some(230));
        assert_eq!(sectioned_temperature("temp_abc"), None);
        assert_eq!(sectioned_temperature("other_230"), None);
    }
}
