//! Object-scoped `m_config` fields (`GCode.cpp:6653,7627-7628,7861-7862`).

use super::super::super::MotionOptions;
use super::super::super::helpers::{absolute, acceleration};
use crate::options::{GCodeOptions, ProjectSettings, vector_at::fop_at};
use crate::project::effective_config::types::ResolvedProjectObject;

pub(in crate::project_slice::gcode_emit::motion::options::build) fn apply(
    options: &mut MotionOptions,
    full: &ProjectSettings,
    gcode: &GCodeOptions,
    object: Option<&ResolvedProjectObject>,
    nozzle_index: usize,
) {
    let object_config = object.map(|value| &value.object);
    let travel_acceleration = object_config.map_or(
        full.process.object.travel_acceleration.get_at(nozzle_index),
        |value| value.travel_acceleration.get_at(nozzle_index),
    );
    let outer_wall_acceleration = acceleration(
        object_config,
        full.process
            .object
            .outer_wall_acceleration
            .get_at(nozzle_index),
        |value| value.outer_wall_acceleration.get_at(nozzle_index),
    );
    let default_acceleration = acceleration(
        object_config,
        full.process
            .object
            .default_acceleration
            .get_at(nozzle_index),
        |value| value.default_acceleration.get_at(nozzle_index),
    );
    let travel_jerk = object_config.map_or(
        full.process.object.travel_jerk.get_at(nozzle_index),
        |value| value.travel_jerk.get_at(nozzle_index),
    );
    options.set_other_flow_ratios = object_config
        .map_or(full.process.object.set_other_flow_ratios.0, |value| {
            value.set_other_flow_ratios.0
        });
    options.raft_layers = object_config
        .map_or(full.process.object.raft_layers.0.max(0) as u32, |value| {
            value.raft_layers.0.max(0) as u32
        });
    options.support_speed = object_config.map_or(
        full.process.object.support_speed.get_at(nozzle_index),
        |value| value.support_speed.get_at(nozzle_index),
    );
    options.small_support_perimeter_speed = object_config.map_or(
        full.process
            .object
            .small_support_perimeter_speed
            .get_at(nozzle_index),
        |value| value.small_support_perimeter_speed.get_at(nozzle_index),
    );
    options.small_support_perimeter_threshold = object_config.map_or(
        full.process
            .object
            .small_support_perimeter_threshold
            .get_at(nozzle_index),
        |value| value.small_support_perimeter_threshold.get_at(nozzle_index),
    );
    options.support_flow_ratio = object_config
        .map_or(full.process.object.support_flow_ratio.0, |value| {
            value.support_flow_ratio.0
        });
    options.support_interface_flow_ratio = object_config.map_or(
        full.process.object.support_interface_flow_ratio.0,
        |value| value.support_interface_flow_ratio.0,
    );
    options.support_type =
        object_config.map_or(full.process.object.support_type, |value| value.support_type);
    options.support_interface_speed = object_config.map_or(
        full.process
            .object
            .support_interface_speed
            .get_at(nozzle_index),
        |value| value.support_interface_speed.get_at(nozzle_index),
    );
    options.initial_layer_acceleration = acceleration(
        object_config,
        full.process
            .object
            .initial_layer_acceleration
            .get_at(nozzle_index),
        |value| value.initial_layer_acceleration.get_at(nozzle_index),
    );
    options.default_acceleration = default_acceleration;
    options.outer_wall_acceleration = outer_wall_acceleration;
    options.inner_wall_acceleration = acceleration(
        object_config,
        full.process
            .object
            .inner_wall_acceleration
            .get_at(nozzle_index),
        |value| value.inner_wall_acceleration.get_at(nozzle_index),
    );
    options.bridge_acceleration = absolute(
        fop_at(
            object_config.map_or(&full.process.object.bridge_acceleration, |value| {
                &value.bridge_acceleration
            }),
            nozzle_index,
            "bridge_acceleration",
        ),
        outer_wall_acceleration,
    );
    options.sparse_infill_acceleration = absolute(
        fop_at(
            object_config.map_or(&full.process.object.sparse_infill_acceleration, |value| {
                &value.sparse_infill_acceleration
            }),
            nozzle_index,
            "sparse_infill_acceleration",
        ),
        default_acceleration,
    );
    options.internal_solid_infill_acceleration = absolute(
        fop_at(
            object_config.map_or(
                &full.process.object.internal_solid_infill_acceleration,
                |value| &value.internal_solid_infill_acceleration,
            ),
            nozzle_index,
            "internal_solid_infill_acceleration",
        ),
        default_acceleration,
    );
    options.top_surface_acceleration = acceleration(
        object_config,
        full.process
            .object
            .top_surface_acceleration
            .get_at(nozzle_index),
        |value| value.top_surface_acceleration.get_at(nozzle_index),
    );
    options.initial_layer_travel_acceleration = absolute(
        fop_at(
            &gcode.initial_layer_travel_acceleration,
            nozzle_index,
            "initial_layer_travel_acceleration",
        ),
        travel_acceleration,
    );
    options.travel_acceleration = travel_acceleration;
    options.default_jerk = object_config.map_or(
        full.process.object.default_jerk.get_at(nozzle_index),
        |value| value.default_jerk.get_at(nozzle_index),
    );
    options.outer_wall_jerk = object_config.map_or(
        full.process.object.outer_wall_jerk.get_at(nozzle_index),
        |value| value.outer_wall_jerk.get_at(nozzle_index),
    );
    options.inner_wall_jerk = object_config.map_or(
        full.process.object.inner_wall_jerk.get_at(nozzle_index),
        |value| value.inner_wall_jerk.get_at(nozzle_index),
    );
    options.top_surface_jerk = object_config.map_or(
        full.process.object.top_surface_jerk.get_at(nozzle_index),
        |value| value.top_surface_jerk.get_at(nozzle_index),
    );
    options.infill_jerk = object_config.map_or(
        full.process.object.infill_jerk.get_at(nozzle_index),
        |value| value.infill_jerk.get_at(nozzle_index),
    );
    options.initial_layer_jerk = object_config.map_or(
        full.process.object.initial_layer_jerk.get_at(nozzle_index),
        |value| value.initial_layer_jerk.get_at(nozzle_index),
    );
    options.initial_layer_travel_jerk = absolute(
        fop_at(
            &gcode.initial_layer_travel_jerk,
            nozzle_index,
            "initial_layer_travel_jerk",
        ),
        travel_jerk,
    );
    options.travel_jerk = travel_jerk;
    options.default_junction_deviation = object_config.map_or(
        full.process
            .object
            .default_junction_deviation
            .get_at(nozzle_index),
        |value| value.default_junction_deviation.get_at(nozzle_index),
    );
    options.seam_position = object_config.map_or(full.process.object.seam_position, |value| {
        value.seam_position
    });
}
