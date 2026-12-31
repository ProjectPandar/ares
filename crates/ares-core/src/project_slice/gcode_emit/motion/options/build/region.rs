//! The single source of region-scoped `MotionOptions` field
//! resolution: `m_config.apply(print.get_print_region(idx).config())`
//! at `GCode.cpp:6136` (`extrude_perimeters`) and `:6163`
//! (`extrude_infill`) re-applies the whole region config before
//! emitting that region's entities, and the `:6516-6545` feedrate
//! switch (plus flow/pattern/wipe/scarf consumers) reads the
//! region-scoped values from `m_config`.
//!
//! `assemble` builds only non-region fields and then calls `apply`
//! for the initially resolved region (`context::prelude`), so there
//! is exactly one vocabulary for the `full.process.region` fallback
//! and the resolved override — no parallel per-field path to drift.

use super::super::{MotionOptions, helpers::absolute};
use super::scarf;
use crate::options::{
    Nullable, ProjectSettings,
    vector_at::{fop_at, fop_value_at},
};
use crate::{FloatOrPercent, Percent, RegionOptions};

/// Region `config()` apply — `full` carries the print-level
/// `full.process.region` fallback and filament ironing speed vector,
/// `region` is the resolved region being emitted (`None` only on the
/// initial build or `reset_region` without any active region).
///
/// Still deferred upstream consumers (`GCode.cpp`): `is_infill_first`
/// at `:6137-6141`, per-path overhang-band selection, resonance
/// avoidance. `has_sparse_infill` is refreshed here for parity with
/// the region density source; the emit loop additionally resolves it
/// per phase (`:6132-6141` ordering).
pub(in crate::project_slice::gcode_emit) fn apply(
    options: &mut MotionOptions,
    full: &ProjectSettings,
    region: Option<&RegionOptions>,
    wipe_travel_speed: f64,
    nozzle: f64,
) {
    let default = &full.process.region;
    let filament_ironing_speed = full.filament.region.filament_ironing_speed.as_slice();
    options.wall_direction = region.map_or(default.wall_direction, |value| value.wall_direction);
    options.print_flow_ratio =
        region.map_or(default.print_flow_ratio.0, |value| value.print_flow_ratio.0);
    let slot = options.nozzle_config_index;
    options.top_solid_infill_flow_ratio = region.map_or_else(
        || default.top_solid_infill_flow_ratio.get_at(slot),
        |value| value.top_solid_infill_flow_ratio.get_at(slot),
    );
    options.bottom_solid_infill_flow_ratio = region
        .map_or(default.bottom_solid_infill_flow_ratio.0, |value| {
            value.bottom_solid_infill_flow_ratio.0
        });
    options.internal_bridge_flow = region.map_or(default.internal_bridge_flow.0, |value| {
        value.internal_bridge_flow.0
    });
    options.outer_wall_flow_ratio = region.map_or(default.outer_wall_flow_ratio.0, |value| {
        value.outer_wall_flow_ratio.0
    });
    options.inner_wall_flow_ratio = region.map_or(default.inner_wall_flow_ratio.0, |value| {
        value.inner_wall_flow_ratio.0
    });
    options.overhang_flow_ratio = region.map_or(default.overhang_flow_ratio.0, |value| {
        value.overhang_flow_ratio.0
    });
    options.sparse_infill_flow_ratio = region.map_or(default.sparse_infill_flow_ratio.0, |value| {
        value.sparse_infill_flow_ratio.0
    });
    options.internal_solid_infill_flow_ratio = region
        .map_or(default.internal_solid_infill_flow_ratio.0, |value| {
            value.internal_solid_infill_flow_ratio.0
        });
    options.gap_fill_flow_ratio = region.map_or(default.gap_fill_flow_ratio.0, |value| {
        value.gap_fill_flow_ratio.0
    });
    options.first_layer_flow_ratio = region.map_or(default.first_layer_flow_ratio.0, |value| {
        value.first_layer_flow_ratio.0
    });
    options.inner_wall_speed = region.map_or_else(
        || default.inner_wall_speed.get_at(slot),
        |value| value.inner_wall_speed.get_at(slot),
    );
    options.outer_wall_speed = region.map_or_else(
        || default.outer_wall_speed.get_at(slot),
        |value| value.outer_wall_speed.get_at(slot),
    );
    options.small_perimeter_speed = fop_value_at(
        region.map_or(&default.small_perimeter_speed, |value| {
            &value.small_perimeter_speed
        }),
        slot,
        "small_perimeter_speed",
    )
    .map(|speed| match speed {
        FloatOrPercent::Float(0.0) | FloatOrPercent::Percent(Percent(0.0)) => {
            options.outer_wall_speed * 0.5
        }
        _ => absolute(speed, options.outer_wall_speed),
    });
    options.small_perimeter_threshold = region
        .map_or(default.small_perimeter_threshold.get_at(slot), |value| {
            value.small_perimeter_threshold.get_at(slot)
        });
    options.bridge_speed = region.map_or(default.bridge_speed.get_at(slot), |value| {
        value.bridge_speed.get_at(slot)
    });
    options.internal_bridge_speed = absolute(
        region.map_or(default.internal_bridge_speed.get_at(slot), |value| {
            value.internal_bridge_speed.get_at(slot)
        }),
        options.bridge_speed,
    );
    options.sparse_infill_speed = region
        .map_or(default.sparse_infill_speed.get_at(slot), |value| {
            value.sparse_infill_speed.get_at(slot)
        });
    options.internal_solid_infill_speed = region
        .map_or(default.internal_solid_infill_speed.get_at(slot), |value| {
            value.internal_solid_infill_speed.get_at(slot)
        });
    options.top_surface_speed = region.map_or(default.top_surface_speed.get_at(slot), |value| {
        value.top_surface_speed.get_at(slot)
    });
    // `GCode.cpp:9552-9556`: `erIroning` indexes `m_config.filament_ironing_speed`
    // at `get_filament_config_index(m_writer.filament()->id())` with front-clamp
    // (`Config.hpp:676-680,902`), falling back to `m_config.ironing_speed`.
    let ironing_speed_overrides = region.map_or(filament_ironing_speed, |value| {
        value.filament_ironing_speed_source.as_slice()
    });
    let default_ironing_speed =
        region.map_or(default.ironing_speed.0, |value| value.ironing_speed.0);
    options.ironing_speed = ironing_speed_overrides
        .get(options.filament_config_index)
        .or_else(|| ironing_speed_overrides.first())
        .and_then(|value| match value {
            Nullable::Value(speed) => Some(speed.0),
            Nullable::Nil => None,
        })
        .unwrap_or(default_ironing_speed);
    options.gap_infill_speed = region.map_or(default.gap_infill_speed.get_at(slot), |value| {
        value.gap_infill_speed.get_at(slot)
    });
    options.small_support_perimeter_speed = fop_at(
        region.map_or(&default.small_support_perimeter_speed, |value| {
            &value.small_support_perimeter_speed
        }),
        slot,
        "small_support_perimeter_speed",
    );
    options.small_support_perimeter_threshold = region.map_or(
        default.small_support_perimeter_threshold.get_at(slot),
        |value| value.small_support_perimeter_threshold.get_at(slot),
    );
    options.enable_overhang_speed = region.map_or_else(
        || default.enable_overhang_speed.get_at(slot),
        |value| value.enable_overhang_speed.get_at(slot),
    );
    options.slowdown_for_curled_perimeters = region.map_or_else(
        || default.slowdown_for_curled_perimeters.get_at(slot),
        |value| value.slowdown_for_curled_perimeters.get_at(slot),
    );
    options.overhang_speed_bands = [
        Some(fop_at(
            region.map_or(&default.overhang_1_4_speed, |value| {
                &value.overhang_1_4_speed
            }),
            slot,
            "overhang_1_4_speed",
        )),
        Some(fop_at(
            region.map_or(&default.overhang_2_4_speed, |value| {
                &value.overhang_2_4_speed
            }),
            slot,
            "overhang_2_4_speed",
        )),
        Some(fop_at(
            region.map_or(&default.overhang_3_4_speed, |value| {
                &value.overhang_3_4_speed
            }),
            slot,
            "overhang_3_4_speed",
        )),
        Some(fop_at(
            region.map_or(&default.overhang_4_4_speed, |value| {
                &value.overhang_4_4_speed
            }),
            slot,
            "overhang_4_4_speed",
        )),
    ];
    options.bottom_surface_pattern_hilbert = super::fields::hilbert::is_hilbert(
        region.map_or(default.bottom_surface_pattern, |value| {
            value.bottom_surface_pattern
        }),
    );
    options.top_surface_pattern_hilbert =
        super::fields::hilbert::is_hilbert(region.map_or(default.top_surface_pattern, |value| {
            value.top_surface_pattern
        }));
    options.has_sparse_infill = region.map_or(default.sparse_infill_density.0 > 0.0, |value| {
        value.sparse_infill_density.0 > 0.0
    });
    options.role_based_wipe_speed = region.map_or(default.role_based_wipe_speed.0, |value| {
        value.role_based_wipe_speed.0
    });
    options.wipe_speed = absolute(
        region.map_or(default.wipe_speed, |value| value.wipe_speed),
        wipe_travel_speed,
    );
    options.wipe_on_loops = region.map_or(default.wipe_on_loops.0, |value| value.wipe_on_loops.0);
    options.wipe_inward = region.map_or(default.wipe_inward.0, |value| value.wipe_inward.0);
    options.wipe_inward_distance = region.map_or(default.wipe_inward_distance, |value| {
        value.wipe_inward_distance
    });
    options.wipe_before_external_loop = region
        .map_or(default.wipe_before_external_loop.0, |value| {
            value.wipe_before_external_loop.0
        });
    options.wall_loops = region.map_or(default.wall_loops.0, |value| value.wall_loops.0);
    options.inner_wall_follows_outer = region
        .map_or(default.wall_sequence, |value| value.wall_sequence)
        != crate::ProcessWallSequence::InnerOuter;
    options.seam_gap = absolute(
        region.map_or(default.seam_gap, |value| value.seam_gap),
        nozzle,
    );
    scarf::apply(&mut options.scarf, default, region, nozzle);
}
