use crate::{
    ProjectSettings,
    options::{
        GCodeOptions, OrcaFloats, RetractLiftEnforce, ZHopType,
        project_config_views::ProjectConfigViews,
    },
};

use super::value::{Config, Value};

/// `PrintApply.cpp:1665` exposes filament overrides to templates without
/// changing the full configuration used for serialization.
pub(super) fn insert(config: &mut Config, views: &ProjectConfigViews) {
    let gcode = &views.runtime_gcode;
    let print = &views.runtime.project.print;
    let defaults = ProjectSettings::default();
    let default_gcode = GCodeOptions::from_sources(
        &defaults.printer.gcode,
        &defaults.process.gcode,
        &defaults.filament.gcode,
        &defaults.project.gcode,
    );
    let default_print = &defaults.project.print;
    // GCode.cpp:3830 sets `retract_length` unconditionally from print.config().
    config.insert("retract_length", floats(&gcode.retraction_length));
    for (name, values, default) in [
        (
            "deretraction_speed",
            &gcode.deretraction_speed,
            &default_gcode.deretraction_speed,
        ),
        (
            "retract_length_toolchange",
            &gcode.retract_length_toolchange,
            &default_gcode.retract_length_toolchange,
        ),
        (
            "retract_lift_above",
            &gcode.retract_lift_above,
            &default_gcode.retract_lift_above,
        ),
        (
            "retract_lift_below",
            &gcode.retract_lift_below,
            &default_gcode.retract_lift_below,
        ),
        (
            "retract_restart_extra",
            &gcode.retract_restart_extra,
            &default_gcode.retract_restart_extra,
        ),
        (
            "retract_restart_extra_toolchange",
            &gcode.retract_restart_extra_toolchange,
            &default_gcode.retract_restart_extra_toolchange,
        ),
        (
            "retraction_length",
            &gcode.retraction_length,
            &default_gcode.retraction_length,
        ),
        (
            "retraction_minimum_travel",
            &print.retraction_minimum_travel,
            &default_print.retraction_minimum_travel,
        ),
        (
            "retraction_speed",
            &gcode.retraction_speed,
            &default_gcode.retraction_speed,
        ),
        (
            "wipe_distance",
            &print.wipe_distance,
            &default_print.wipe_distance,
        ),
        ("z_hop", &gcode.z_hop, &default_gcode.z_hop),
    ] {
        if values != default {
            config.insert(name, floats(values));
        }
    }
    config.insert("retract_length", floats(&gcode.retraction_length));
    for (name, values, default) in [
        (
            "retract_after_wipe",
            &gcode.retract_after_wipe,
            &default_gcode.retract_after_wipe,
        ),
        (
            "retract_before_wipe",
            &gcode.retract_before_wipe,
            &default_gcode.retract_before_wipe,
        ),
    ] {
        if values != default {
            config.insert(
                name,
                Value::List(
                    values
                        .0
                        .iter()
                        .map(|value| Value::Percent(value.0))
                        .collect(),
                ),
            );
        }
    }
    for (name, values, default) in [
        (
            "retract_when_changing_layer",
            &print.retract_when_changing_layer,
            &default_print.retract_when_changing_layer,
        ),
        ("wipe", &print.wipe, &default_print.wipe),
    ] {
        if values != default {
            config.insert(
                name,
                Value::List(
                    values
                        .0
                        .iter()
                        .map(|value| Value::option_bool(value.0))
                        .collect(),
                ),
            );
        }
    }

    // `PlaceholderParser.cpp:1361` exposes enumeration vectors as integers.
    if gcode.z_hop_types != default_gcode.z_hop_types {
        config.insert(
            "z_hop_types",
            Value::List(
                gcode
                    .z_hop_types
                    .0
                    .iter()
                    .map(|value| {
                        let index = match value {
                            ZHopType::Auto => 0,
                            ZHopType::Normal => 1,
                            ZHopType::Slope => 2,
                            ZHopType::Spiral => 3,
                        };
                        Value::Enum {
                            index,
                            text: super::super::value::option_enum_text(
                                "z_hop_types",
                                index as usize,
                            )
                            .to_owned(),
                        }
                    })
                    .collect(),
            ),
        );
    }
    if gcode.retract_lift_enforce != default_gcode.retract_lift_enforce {
        config.insert(
            "retract_lift_enforce",
            Value::List(
                gcode
                    .retract_lift_enforce
                    .0
                    .iter()
                    .map(|value| {
                        let index = match value {
                            RetractLiftEnforce::AllSurfaces => 0,
                            RetractLiftEnforce::TopOnly => 1,
                            RetractLiftEnforce::BottomOnly => 2,
                            RetractLiftEnforce::TopAndBottom => 3,
                        };
                        Value::Enum {
                            index,
                            text: super::super::value::option_enum_text(
                                "retract_lift_enforce",
                                index as usize,
                            )
                            .to_owned(),
                        }
                    })
                    .collect(),
            ),
        );
    }
}

fn floats(values: &OrcaFloats) -> Value {
    Value::List(
        values
            .0
            .iter()
            .map(|value| Value::number(value.0))
            .collect(),
    )
}
