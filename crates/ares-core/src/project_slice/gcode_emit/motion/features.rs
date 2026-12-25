use super::{EmitState, MotionOptions, options::helpers::rounded_acceleration};
use crate::ExtrusionRole;
use crate::project_slice::perimeters::classic::materialize::{FittedMove, Point3, ZKind};

fn is_first_layer_for_path(state: &EmitState) -> bool {
    // `GCode.cpp:9326-9328`: `path_on_first_layer` is `on_first_layer()`
    // (`layer->id() == 0 && abs(bottom_z) < EPSILON`, `GCode.hpp:991`)
    // on flat beds; belt printers use their band point test.
    state.path_on_first_layer()
}

/// Feature string → the upstream `ExtrusionRole` discriminant used by the
/// `;_EXTRUSION_ROLE:n` markers (`GCode.cpp:6774`,
/// `ExtrusionEntity.hpp` enumerator order).
pub(super) fn role_id(feature: &str) -> u32 {
    match feature {
        "Inner wall" => 1,
        "Outer wall" => 2,
        "Overhang wall" => 3,
        "Sparse infill" => 4,
        "Solid infill" => 5,
        "Internal solid infill" => 5,
        "Top surface" => 6,
        "Bottom surface" => 7,
        "Ironing" => 8,
        "Bridge" => 9,
        "Internal bridge" | "Internal Bridge" => 10,
        "Gap fill" | "Gap infill" => 11,
        "Skirt" => 12,
        "Brim" => 13,
        "Support" => 14,
        "Support interface" => 15,
        "Support transition" => 16,
        "Prime tower" => 17,
        _ => 0,
    }
}

#[derive(Clone, Copy)]
pub(super) struct ZProfile<'a> {
    pub(super) points: &'a [Point3],
    pub(super) kind: ZKind,
}

#[derive(Clone, Copy)]
pub(super) struct PathProperties<'a> {
    pub(super) explicit_z: Option<ZProfile<'a>>,
    pub(super) mm3_per_mm: f64,
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) feature: &'static str,
    pub(super) is_perimeter: bool,
    pub(super) is_support: bool,
    pub(super) end_clip: f64,
    pub(super) fitting: &'a [FittedMove],
    pub(super) slope: Option<super::scarf::Slope>,
}

/// `is_infill` (`ExtrusionEntity.hpp:73-82`): the infill-jerk class.
/// `erGapFill` is NOT a member (gap fill takes `default_jerk`) while
/// `erIroning` IS; `erTopSolidInfill` is a member, so a zero
/// `top_surface_jerk` still falls through to `infill_jerk`.
fn is_infill(feature: &str) -> bool {
    matches!(
        feature,
        "Bridge"
            | "Internal Bridge"
            | "Sparse infill"
            | "Internal solid infill"
            | "Top surface"
            | "Bottom surface"
            | "Ironing"
    )
}

/// `is_external_perimeter` (`ExtrusionEntity.hpp:64-66`): only the true
/// external perimeter — the overhang wall is NOT a member.
pub(super) fn is_external_perimeter(feature: &str) -> bool {
    matches!(feature, "Outer wall")
}

/// `is_internal_perimeter` (`ExtrusionEntity.hpp:59-62`): only
/// `erPerimeter`.
fn is_internal_perimeter(feature: &str) -> bool {
    matches!(feature, "Inner wall")
}

fn max_volumetric_speed(options: &MotionOptions, height: f32, width: f32) -> f64 {
    if !options.filament_adaptive_volumetric_speed {
        return options.max_volumetric_speed;
    }
    let fitted = super::adaptive_volumetric::calc_max_volumetric_speed(
        f64::from(height),
        f64::from(width),
        &options.volumetric_speed_coefficients,
    );
    if fitted < options.max_volumetric_speed {
        fitted
    } else {
        options.max_volumetric_speed
    }
}

impl PathProperties<'_> {
    pub(super) fn kinematics(self, state: &EmitState, requested_speed: Option<f64>) -> (u32, f64) {
        let options = &state.options;
        let first_layer = is_first_layer_for_path(state);
        let speed = self.speed(state, first_layer, requested_speed);
        // `GCode.cpp:6414`: default acceleration of zero disables all per-print
        // acceleration switches.
        if options.default_acceleration.is_nan() || options.default_acceleration <= 0.0 {
            return (0, speed);
        }
        // `GCode.cpp:6418-6438`: first layer uses its own value when set,
        // otherwise each role picks only an option above zero and every
        // remaining case falls back to the default.
        let acceleration = if first_layer && options.initial_layer_acceleration > 0.0 {
            options.initial_layer_acceleration
        } else {
            match self.feature {
                "Bridge" | "Overhang wall" | "Internal Bridge"
                    if options.bridge_acceleration > 0.0 =>
                {
                    options.bridge_acceleration
                }
                "Sparse infill" if options.sparse_infill_acceleration > 0.0 => {
                    options.sparse_infill_acceleration
                }
                "Internal solid infill" if options.internal_solid_infill_acceleration > 0.0 => {
                    options.internal_solid_infill_acceleration
                }
                "Outer wall" if options.outer_wall_acceleration > 0.0 => {
                    options.outer_wall_acceleration
                }
                "Inner wall" if options.inner_wall_acceleration > 0.0 => {
                    options.inner_wall_acceleration
                }
                "Top surface" if options.top_surface_acceleration > 0.0 => {
                    options.top_surface_acceleration
                }
                _ => options.default_acceleration,
            }
        };
        (rounded_acceleration(acceleration), speed)
    }
}

impl PathProperties<'_> {
    pub(super) fn jerk(self, state: &EmitState) -> f64 {
        let options = &state.options;
        if options.default_jerk.is_nan() || options.default_jerk <= 0.0 {
            return 0.0;
        }
        if is_first_layer_for_path(state) && options.initial_layer_jerk > 0.0 {
            return options.initial_layer_jerk;
        }
        match self.feature {
            feature if is_external_perimeter(feature) && options.outer_wall_jerk > 0.0 => {
                options.outer_wall_jerk
            }
            feature if is_internal_perimeter(feature) && options.inner_wall_jerk > 0.0 => {
                options.inner_wall_jerk
            }
            "Top surface" if options.top_surface_jerk > 0.0 => options.top_surface_jerk,
            feature if is_infill(feature) && options.infill_jerk > 0.0 => options.infill_jerk,
            _ => options.default_jerk,
        }
    }

    fn speed(&self, state: &EmitState, first_layer: bool, requested_speed: Option<f64>) -> f64 {
        let options = &state.options;
        let is_perimeter = matches!(self.feature, "Inner wall" | "Outer wall" | "Overhang wall");
        // `GCode.cpp:5896-5900,6516-6531`: a caller speed bypasses role
        // defaults; only inner/outer perimeter defaults receive the scarf cap.
        let base = requested_speed.unwrap_or_else(|| {
            let role_speed = self.role_speed(options);
            match self.feature {
                "Inner wall" | "Outer wall" if self.slope.is_some() => {
                    let scarf_speed = match options.scarf.speed {
                        Some(crate::FloatOrPercent::Float(value)) => value,
                        Some(crate::FloatOrPercent::Percent(value)) => role_speed * value.0 / 100.0,
                        None => role_speed,
                    };
                    role_speed.min(scarf_speed)
                }
                _ => role_speed,
            }
        });
        // `GCode.cpp:9569-9577`: a zero resolved speed falls back to the
        // filament volumetric limit divided by the path's effective flow,
        // before the first-layer and ramp overrides. The adaptive fit
        // (`GCode.cpp:9180-9199`) narrows only this local limit.
        let base = if base == 0.0 {
            max_volumetric_speed(options, self.height, self.width)
                / super::extrusion::effective_flow_at_emission(*self, state)
        } else {
            base
        };
        // `GCode.cpp:9458-9464`: the first-layer speed override applies to
        // `on_first_layer()` OR `object_layer_over_raft()` — the first
        // object layer over a raft prints at `initial_layer_speed` even
        // though its `layer->id()` is `raft_count`, not 0. Bottom surface
        // keeps its own role speed (`initial_layer_infill_speed` already).
        // Brim joins perimeters here, not in the slowdown ramp below.
        let first_layer_like = first_layer || state.object_layer_over_raft;
        let speed = if first_layer_like && self.feature != "Bottom surface" {
            if is_perimeter || self.feature == "Brim" {
                options.initial_layer_speed
            } else {
                options.initial_layer_infill_speed
            }
        } else {
            let layer = state
                .belt_piece
                .map_or(state.layer_index, |(_, layer)| layer);
            self.slow_down_layer_ramp(options, layer, is_perimeter, base)
        };
        // `GCode.cpp:6599-6604`: a positive skirt speed overrides the role
        // default on every layer; zero keeps the layer default.
        if self.feature == "Skirt" && options.skirt_speed > 0.0 {
            options.skirt_speed
        } else {
            speed
        }
    }

    /// `GCode.cpp:6618-6651`: on external perimeters, a volumetric-capped
    /// speed below `max_resonance_avoidance_speed` drops to the band `min`
    /// in the lower half and boosts to `max` in the upper half. The
    /// `m_resonance_avoidance` flag resets to true after every path, so it
    /// only gates the `speed > max` case the `speed < max` test already
    /// excludes.
    pub(super) fn resonance_avoided(self, options: &MotionOptions, speed: f64) -> f64 {
        let Some((min, max)) = options.resonance_avoidance else {
            return speed;
        };
        if self.feature != "Outer wall" || !speed.is_finite() || speed >= max {
            speed
        } else if speed < min + ((max - min) / 2.0) {
            speed.min(min)
        } else {
            max
        }
    }

    /// `GCode.cpp:6569-6588`: with `slow_down_layers > 1`, early layers ramp
    /// from the first-layer speed toward the configured speed via
    /// `lerp(first, speed, layer/N)`; the raft variant anchors the ramp
    /// above the raft layers.
    fn slow_down_layer_ramp(
        &self,
        options: &MotionOptions,
        layer_index: usize,
        is_perimeter: bool,
        speed: f64,
    ) -> f64 {
        if options.slow_down_layers <= 1 {
            return speed;
        }
        let ramp_layers = options.slow_down_layers as usize;
        let offset = if options.raft_layers == 0 {
            if layer_index == 0 || layer_index >= ramp_layers {
                return speed;
            }
            layer_index
        } else {
            let raft_layers = options.raft_layers as usize;
            if layer_index <= raft_layers || layer_index - raft_layers >= ramp_layers {
                return speed;
            }
            layer_index - raft_layers
        };
        let first_layer_speed = if is_perimeter {
            options.initial_layer_speed
        } else {
            options.initial_layer_infill_speed
        };
        if first_layer_speed >= speed {
            return speed;
        }
        let factor = offset as f64 / ramp_layers as f64;
        speed.min(first_layer_speed + factor * (speed - first_layer_speed))
    }

    fn role_speed(&self, options: &MotionOptions) -> f64 {
        match self.feature {
            "Outer wall" => options.outer_wall_speed,
            "Bridge" | "Overhang wall" => options.bridge_speed,
            "Internal Bridge" => options.internal_bridge_speed,
            "Top surface" => options.top_surface_speed,
            "Ironing" => options.ironing_speed,
            "Sparse infill" => options.sparse_infill_speed,
            "Internal solid infill" => options.internal_solid_infill_speed,
            "Gap infill" => options.gap_infill_speed,
            "Brim" | "Support" => options.support_speed,
            // `GCode.cpp:6548-6550`: interface paths use
            // `support_interface_speed`, not the support speed.
            "Support interface" => options.support_interface_speed,
            // `GCode.cpp:6540`: `erBottomSurface` always resolves to
            // `initial_layer_infill_speed` (and the first-layer override
            // at `:6568` deliberately skips it).
            "Bottom surface" => options.initial_layer_infill_speed,
            // `GCode.cpp:6524`: `erSupportTransition` shares the
            // bridge speed with overhang walls/bridge infill.
            "Support transition" => options.bridge_speed,
            // `GCode.cpp:4438-4441`: skirt entities are extruded with
            // an explicit `support_speed` argument (not the role
            // switch); `skirt_speed > 0` overrides it at `:6599`.
            "Skirt" => options.support_speed,
            _ => options.inner_wall_speed,
        }
    }
}

pub(super) fn for_fill(role: ExtrusionRole) -> &'static str {
    match role {
        ExtrusionRole::InternalInfill => "Sparse infill",
        ExtrusionRole::SolidInfill => "Internal solid infill",
        ExtrusionRole::TopSolidInfill => "Top surface",
        ExtrusionRole::BottomSurface => "Bottom surface",
        ExtrusionRole::Ironing => "Ironing",
        ExtrusionRole::BridgeInfill => "Bridge",
        ExtrusionRole::InternalBridgeInfill => "Internal Bridge",
        ExtrusionRole::GapFill => "Gap infill",
        ExtrusionRole::Skirt => "Skirt",
        ExtrusionRole::Brim => "Brim",
        ExtrusionRole::SupportMaterial => "Support",
        ExtrusionRole::SupportMaterialInterface => "Support interface",
        ExtrusionRole::SupportTransition => "Support transition",
        ExtrusionRole::WipeTower => "Prime tower",
        ExtrusionRole::Custom => "Custom",
        ExtrusionRole::Perimeter => "Inner wall",
        ExtrusionRole::ExternalPerimeter => "Outer wall",
        ExtrusionRole::OverhangPerimeter => "Overhang wall",
        ExtrusionRole::None | ExtrusionRole::Mixed => "Mixed",
    }
}

impl PathProperties<'_> {
    /// `extrude_support` and `extrude_infill` describe the shared ironing
    /// feature differently (`GCode.cpp:9012-9016`).
    pub(super) fn description_feature(&self) -> &'static str {
        if self.is_support && self.feature == "Ironing" {
            "Support ironing"
        } else {
            self.feature
        }
    }
}

/// The extrude descriptions upstream passes per entity family
/// (`GCode.cpp:6144/6160/4438/4503`); only emitted under `gcode_comments`.
pub(super) fn feature_description(feature: &str) -> &'static str {
    match feature {
        "Skirt" => "skirt",
        "Brim" => "brim",
        "Inner wall" | "Outer wall" | "Overhang wall" => "perimeter",
        "Ironing" => "ironing",
        "Support ironing" => "support ironing",
        "Support" => "support material",
        "Support interface" => "support material interface",
        "Support transition" => "support transition",
        _ => "infill",
    }
}

/// `GCode::_extrude` appends " (bridge)" to the extrude description
/// whenever `is_bridge(role)` (`ExtrusionEntity.hpp:99-103`:
/// BridgeInfill | InternalBridgeInfill | OverhangPerimeter).
pub(super) fn is_bridge_feature(feature: &str) -> bool {
    matches!(feature, "Bridge" | "Internal Bridge" | "Overhang wall")
}

/// Fused trailing ` ; <description>[ (bridge)]\n` bytes for `G1` extrusion moves.
#[inline(always)]
pub(super) fn feature_comment_line_end(gcode_comments: bool, feature: &str) -> &'static [u8] {
    if !gcode_comments {
        return b"\n";
    }
    match feature {
        "Inner wall" | "Outer wall" => b" ; perimeter\n",
        "Overhang wall" => b" ; perimeter (bridge)\n",
        "Bridge" | "Internal Bridge" => b" ; infill (bridge)\n",
        "Ironing" => b" ; ironing\n",
        "Support ironing" => b" ; support ironing\n",
        "Support" => b" ; support material\n",
        "Support interface" => b" ; support material interface\n",
        "Support transition" => b" ; support transition\n",
        "Skirt" => b" ; skirt\n",
        "Brim" => b" ; brim\n",
        _ => b" ; infill\n",
    }
}
