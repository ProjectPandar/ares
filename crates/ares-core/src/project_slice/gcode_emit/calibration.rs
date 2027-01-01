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
        .as_ref()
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
) -> Result<(), crate::SliceError> {
    let Some(params) = traversal.calibration.as_ref() else {
        return Ok(());
    };
    if !matches!(
        params.mode,
        CalibMode::PaTower
            | CalibMode::TempTower
            | CalibMode::RetractionTower
            | CalibMode::VolSpeedTower
            | CalibMode::VfaTower
            | CalibMode::InputShapingFreq
            | CalibMode::InputShapingDamp
            | CalibMode::Cornering
    ) {
        return Ok(());
    }
    let settings = &traversal.resolved.views;
    let belt = settings.full.printer.remaining.belt_printer.0;
    let mut object_name = None;
    let mut object_z = None;
    let mut belt_calib_z = layer.z;
    if belt {
        let (resolved, _) = traversal.print_object_config(layer.object_index);
        object_name = traversal
            .project
            .objects()
            .get(resolved.source_object_index)
            .map(|object| object.name());
        let object = &traversal.objects[layer.object_index];
        let layers = object.physical_layers();
        let first = layers.iter().enumerate().find_map(|(index, layer)| {
            object
                .records
                .get(index)
                .is_some_and(|record| record.is_some())
                .then_some(layer)
        });
        if let Some(first) = first {
            belt_calib_z = layer.z - (first.print_z - first.height);
            if let Some(max) = layers.last().map(|layer| layer.print_z) {
                object_z = Some((first.print_z, max));
            }
        }
    }
    if matches!(params.mode, CalibMode::VolSpeedTower | CalibMode::VfaTower) {
        let speed = if params.mode == CalibMode::VolSpeedTower {
            crate::calibration::max_flow::outer_wall_speed(params.start, params.step, belt_calib_z)
        } else {
            let speed = if let Some(z_span) = object_z {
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
            f64::from(speed).round()
        };
        state.options.calibration_outer_wall_speed = Some(speed);
        state.options.outer_wall_speed = speed;
        return Ok(());
    }
    if params.mode == CalibMode::RetractionTower {
        let length = crate::calibration::retraction::retraction_length(
            params.start,
            params.step,
            belt_calib_z,
        );
        state.options.retraction_length = length;
        let comment = crate::calibration::retraction::comment(belt_calib_z, length);
        output.extend_from_slice(comment.as_bytes());
        return Ok(());
    }
    if matches!(
        params.mode,
        CalibMode::InputShapingFreq | CalibMode::InputShapingDamp
    ) {
        let flavor = settings.full.printer.gcode.gcode_flavor;
        let comments = settings.full.process.print.gcode_comments.0;
        let mut lines = Vec::new();
        if layer.index == 1 {
            if params.mode == CalibMode::InputShapingFreq {
                lines.push(super::machine::envelope::set_input_shaping(
                    flavor,
                    'A',
                    params.start as f32,
                    0.0,
                    &params.shaper_type,
                )?);
            } else {
                lines.push(super::machine::envelope::set_input_shaping(
                    flavor,
                    'X',
                    0.0,
                    params.freq_start_x as f32,
                    &params.shaper_type,
                )?);
                lines.push(super::machine::envelope::set_input_shaping(
                    flavor,
                    'Y',
                    0.0,
                    params.freq_start_y as f32,
                    &params.shaper_type,
                )?);
            }
        } else if params.mode == CalibMode::InputShapingFreq {
            let same_range = params.freq_start_x == params.freq_start_y
                && params.freq_end_x == params.freq_end_y;
            let interpolate = |start: f64, end: f64| -> f32 {
                interpolate_input_shaping(start, end, &layer, state.total_layer_count, object_z)
            };
            if same_range {
                lines.push(super::machine::envelope::set_input_shaping(
                    flavor,
                    'A',
                    0.0,
                    interpolate(params.freq_start_x, params.freq_end_x),
                    "",
                )?);
            } else {
                lines.push(super::machine::envelope::set_input_shaping(
                    flavor,
                    'X',
                    0.0,
                    interpolate(params.freq_start_x, params.freq_end_x),
                    "",
                )?);
                lines.push(super::machine::envelope::set_input_shaping(
                    flavor,
                    'Y',
                    0.0,
                    interpolate(params.freq_start_y, params.freq_end_y),
                    "",
                )?);
            }
        } else {
            let damping = interpolate_input_shaping(
                params.start,
                params.end,
                &layer,
                state.total_layer_count,
                object_z,
            );
            lines.push(super::machine::envelope::set_input_shaping(
                flavor, 'A', damping, 0.0, "",
            )?);
        }
        for line in lines {
            if line.is_empty() {
                continue;
            }
            output.extend_from_slice(line.as_bytes());
            if comments {
                output.extend_from_slice(b" ; Override input shaping");
            }
            output.push(b'\n');
        }
        return Ok(());
    }
    if params.mode == CalibMode::Cornering {
        let flavor = settings.full.printer.gcode.gcode_flavor;
        let value = interpolate_input_shaping(
            params.start,
            params.end,
            &layer,
            state.total_layer_count,
            object_z,
        );
        let junction = &settings
            .full
            .printer
            .machine
            .machine_max_junction_deviation
            .0;
        if crate::calibration::input_shaping::has_junction_deviation(flavor, junction) {
            let command = crate::gcode_junction_deviation::junction_deviation_command(
                flavor,
                f64::from(value),
                state.options.max_junction_deviation,
                state.options.gcode_comments,
            );
            output.extend_from_slice(command.as_bytes());
        } else {
            super::motion::jerk::set(output, state, f64::from(value));
        }
        return Ok(());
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
        return Ok(());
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
    Ok(())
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

fn interpolate_input_shaping(
    start: f64,
    end: f64,
    layer: &CalibrationLayer,
    layer_count: usize,
    object_z: Option<(f64, f64)>,
) -> f32 {
    if let Some(z_span) = object_z {
        interpolate_in_object(start as f32, end as f32, 0.0, layer.z, z_span)
    } else {
        interpolate_value_across_layers(start as f32, end as f32, 0.0, layer.index, layer_count)
    }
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

/// `GCode.cpp:3916-3945`: the PA placeholder bounds are the bed inset by 25
/// mm; PA Line narrows X to the generated pattern extents.
pub(super) fn pa_first_layer_hull(
    traversal: &PreparedPostClassicTraversal,
) -> Option<Vec<crate::geometry::Point>> {
    let params = traversal.calibration.as_ref()?;
    if !matches!(params.mode, CalibMode::PaLine | CalibMode::PaPattern) {
        return None;
    }
    let settings = &traversal.resolved.views.full;
    let points: Vec<[f64; 2]> = settings
        .printer
        .remaining
        .printable_area
        .0
        .iter()
        .map(|point| [point.x, point.y])
        .collect();
    if points.is_empty() {
        return None;
    }
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for point in &points {
        for axis in 0..2 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let mut bbox = [
        [min[0] + 25.0, min[1] + 25.0],
        [max[0] - 25.0, max[1] - 25.0],
    ];
    if params.mode == CalibMode::PaLine {
        let nozzle = settings
            .project
            .print
            .nozzle_diameter
            .0
            .first()
            .map_or(0.4, |value| value.0);
        let config = crate::calibration::pa_line::PaLineConfig::new(
            nozzle,
            settings.process.print.initial_layer_print_height.0,
            0.0,
            crate::calibration::pa_line::PaLineMaterial {
                print_flow_ratio: 1.0,
                filament_diameter: 1.75,
                filament_flow_ratio: 1.0,
            },
            crate::calibration::pa_line::PaLineEnvironment {
                bed_points: points,
                bbl_tags: super::tags::Tags::of(traversal).is_bbl(),
                draw_numbers: true,
            },
        );
        let (extent_min, extent_max) = config.print_extents();
        bbox[0][0] = bbox[0][0].max(extent_min[0]);
        bbox[1][0] = bbox[1][0].min(extent_max[0]);
    }
    let scale = traversal.scale;
    let point = |value: [f64; 2]| {
        Some(crate::geometry::Point::new(
            scale.checked_scale(value[0])?,
            scale.checked_scale(value[1])?,
        ))
    };
    Some(vec![
        point([bbox[0][0], bbox[0][1]])?,
        point([bbox[1][0], bbox[0][1]])?,
        point([bbox[1][0], bbox[1][1]])?,
        point([bbox[0][0], bbox[1][1]])?,
    ])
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
