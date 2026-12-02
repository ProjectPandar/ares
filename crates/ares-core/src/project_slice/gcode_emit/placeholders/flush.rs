use crate::{
    ProjectPrimeVolumeMode::{Default, Fast, Saving},
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::{Value, value};

pub(super) fn insert(config: &mut value::Config, traversal: &PreparedPostClassicTraversal) {
    let settings = &traversal.resolved.views.full;
    let (filament, print) = (&settings.filament.gcode, &settings.filament.print);
    let speeds = filament
        .filament_flush_volumetric_speed
        .iter()
        .enumerate()
        .map(|(index, value)| flush_speed(value, &filament.filament_max_volumetric_speed, index))
        .map(Value::number)
        .collect();
    config.insert("flush_volumetric_speeds", Value::List(speeds));

    let values = match settings.project.print.prime_volume_mode {
        Fast => &filament.filament_flush_temp_fast,
        Default | Saving => &filament.filament_flush_temp,
    };
    let temperatures = values
        .iter()
        .enumerate()
        .map(|(index, value)| flush_temperature(value, &print.nozzle_temperature_range_high, index))
        .map(|value| Value::Integer(i64::from(value)))
        .collect();
    config.insert("flush_temperatures", Value::List(temperatures));
}

fn flush_speed(
    value: &crate::Nullable<crate::OrcaFloat>,
    fallback: &crate::OrcaFloats,
    index: usize,
) -> f64 {
    match value {
        crate::Nullable::Value(value) if value.0 != 0.0 => value.0,
        _ => float_at(fallback, index),
    }
}

fn flush_temperature(
    value: &crate::Nullable<crate::OrcaInt>,
    fallback: &crate::OrcaInts,
    index: usize,
) -> i32 {
    match value {
        crate::Nullable::Value(value) if value.0 != 0 => value.0,
        _ => int_at(fallback, index),
    }
}

fn float_at(values: &crate::OrcaFloats, index: usize) -> f64 {
    values
        .0
        .get(index)
        .or_else(|| values.0.first())
        .map_or(0.0, |value| value.0)
}

fn int_at(values: &crate::OrcaInts, index: usize) -> i32 {
    values
        .0
        .get(index)
        .or_else(|| values.0.first())
        .map_or(0, |value| value.0)
}
