//! `Print.cpp:2813-3000`: the single motion-ability warning.

use crate::ValidationWarning;
use crate::{
    FloatOrPercent, GCodeFlavor, options::ProcessObjectSourceOptions,
    project::effective_config::types::BoundedResolvedProjectConfig,
};

const JERK_LOW: &str = "Setting the jerk speed too low could lead to artifacts on curved surfaces";
const JERK_MAX: &str = "The jerk setting exceeds the printer's maximum jerk (machine_max_jerk_x/machine_max_jerk_y).\nOrca will automatically cap the jerk speed to ensure it doesn't surpass the printer's capabilities.\nYou can adjust the maximum jerk setting in your printer's configuration to get higher speeds.";
const JUNCTION_MAX: &str = "Junction deviation setting exceeds the printer's maximum value (machine_max_junction_deviation).\nOrca will automatically cap the junction deviation to ensure it doesn't surpass the printer's capabilities.\nYou can adjust the machine_max_junction_deviation value in your printer's configuration to get higher limits.";
const ACCEL_MAX: &str = "The acceleration setting exceeds the printer's maximum acceleration (machine_max_acceleration_extruding).\nOrca will automatically cap the acceleration speed to ensure it doesn't surpass the printer's capabilities.\nYou can adjust the machine_max_acceleration_extruding value in your printer's configuration to get higher speeds.";
const TRAVEL_MAX: &str = "The travel acceleration setting exceeds the printer's maximum travel acceleration (machine_max_acceleration_travel).\nOrca will automatically cap the travel acceleration speed to ensure it doesn't surpass the printer's capabilities.\nYou can adjust the machine_max_acceleration_travel value in your printer's configuration to get higher speeds.";

fn abs_or_percent(value: FloatOrPercent, ratio: f64) -> f64 {
    match value {
        FloatOrPercent::Float(value) => value,
        FloatOrPercent::Percent(value) => value.0 * ratio / 100.0,
    }
}

fn accel(options: &ProcessObjectSourceOptions, key: &str) -> f64 {
    let default = options.default_acceleration.get_at(0);
    match key {
        "default_acceleration" => default,
        "inner_wall_acceleration" => options.inner_wall_acceleration.get_at(0),
        "outer_wall_acceleration" => options.outer_wall_acceleration.get_at(0),
        "bridge_acceleration" => abs_or_percent(
            options.bridge_acceleration.get_at(0),
            options.outer_wall_acceleration.get_at(0),
        ),
        "initial_layer_acceleration" => options.initial_layer_acceleration.get_at(0),
        "sparse_infill_acceleration" => {
            abs_or_percent(options.sparse_infill_acceleration.get_at(0), default)
        }
        "internal_solid_infill_acceleration" => abs_or_percent(
            options.internal_solid_infill_acceleration.get_at(0),
            default,
        ),
        "top_surface_acceleration" => options.top_surface_acceleration.get_at(0),
        "travel_acceleration" => options.travel_acceleration.get_at(0),
        _ => unreachable!(),
    }
}

fn jerk(options: &ProcessObjectSourceOptions, key: &str) -> f64 {
    match key {
        "default_jerk" => options.default_jerk.get_at(0),
        "outer_wall_jerk" => options.outer_wall_jerk.get_at(0),
        "inner_wall_jerk" => options.inner_wall_jerk.get_at(0),
        "infill_jerk" => options.infill_jerk.get_at(0),
        "top_surface_jerk" => options.top_surface_jerk.get_at(0),
        "initial_layer_jerk" => options.initial_layer_jerk.get_at(0),
        "travel_jerk" => options.travel_jerk.get_at(0),
        _ => unreachable!(),
    }
}

fn exceeded_jerk(options: &ProcessObjectSourceOptions, max_jerk: f64) -> Option<&'static str> {
    [
        "default_jerk",
        "outer_wall_jerk",
        "inner_wall_jerk",
        "infill_jerk",
        "top_surface_jerk",
        "initial_layer_jerk",
        "travel_jerk",
    ]
    .into_iter()
    .find(|&name| jerk(options, name) > max_jerk)
}

pub(super) fn warning(resolved: &BoundedResolvedProjectConfig) -> Option<ValidationWarning> {
    let settings = &resolved.views.full;
    let options = &settings.process.object;
    let flavor = settings.printer.gcode.gcode_flavor;
    let max_junction_deviation = settings
        .printer
        .machine
        .machine_max_junction_deviation
        .0
        .first()
        .map_or(0.0, |value| value.0);
    let ignore_jerk = flavor == GCodeFlavor::MarlinFirmware && max_junction_deviation > 0.0;
    let mut text = None;
    let mut key = None;
    let mut warning_key = None;
    if !ignore_jerk {
        if options.default_jerk.get_at(0) == 1.0
            || options.outer_wall_jerk.get_at(0) == 1.0
            || options.inner_wall_jerk.get_at(0) == 1.0
        {
            text = Some(JERK_LOW);
            let jerk_key = if options.outer_wall_jerk.get_at(0) == 1.0 {
                "outer_wall_jerk"
            } else if options.inner_wall_jerk.get_at(0) == 1.0 {
                "inner_wall_jerk"
            } else {
                "default_jerk"
            };
            key = Some(jerk_key);
            warning_key = Some(jerk_key);
        }
        if warning_key.is_none() && options.default_jerk.get_at(0) > 0.0 {
            let max_jerk = settings
                .printer
                .machine
                .machine_max_jerk_x
                .0
                .first()
                .map_or(0.0, |value| value.0)
                .min(
                    settings
                        .printer
                        .machine
                        .machine_max_jerk_y
                        .0
                        .first()
                        .map_or(0.0, |value| value.0),
                );
            if let Some(name) = exceeded_jerk(options, max_jerk) {
                text = Some(JERK_MAX);
                key = Some(name);
                warning_key = Some(name);
            }
        }
    }
    if warning_key.is_none()
        && flavor == GCodeFlavor::MarlinFirmware
        && options.default_junction_deviation.get_at(0) > max_junction_deviation
    {
        text = Some(JUNCTION_MAX);
        key = Some("default_junction_deviation");
    }
    let max_accel = settings
        .printer
        .machine
        .machine_max_acceleration_extruding
        .0
        .first()
        .map_or(0.0, |value| value.0);
    if warning_key.is_none() && options.default_acceleration.get_at(0) > 0.0 && max_accel > 0.0 {
        let support_travel = matches!(
            flavor,
            GCodeFlavor::Repetier | GCodeFlavor::MarlinFirmware | GCodeFlavor::RepRapFirmware
        );
        let keys: &[&str] = if support_travel {
            &[
                "default_acceleration",
                "inner_wall_acceleration",
                "outer_wall_acceleration",
                "bridge_acceleration",
                "initial_layer_acceleration",
                "sparse_infill_acceleration",
                "internal_solid_infill_acceleration",
                "top_surface_acceleration",
            ]
        } else {
            &[
                "default_acceleration",
                "inner_wall_acceleration",
                "outer_wall_acceleration",
                "bridge_acceleration",
                "initial_layer_acceleration",
                "sparse_infill_acceleration",
                "internal_solid_infill_acceleration",
                "top_surface_acceleration",
                "travel_acceleration",
            ]
        };
        for &name in keys {
            if accel(options, name) > max_accel {
                text = Some(ACCEL_MAX);
                key = Some(name);
                break;
            }
        }
        if support_travel {
            let max_travel = settings
                .printer
                .machine
                .machine_max_acceleration_travel
                .0
                .first()
                .map_or(0.0, |value| value.0);
            if max_travel > 0.0 && options.travel_acceleration.get_at(0) > max_travel {
                text = Some(TRAVEL_MAX);
                key = Some("travel_acceleration");
            }
        }
    }
    text.map(|text| ValidationWarning::from_check(text, key, None))
}
