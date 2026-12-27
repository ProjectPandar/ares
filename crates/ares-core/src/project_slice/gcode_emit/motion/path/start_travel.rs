mod approach;
mod dispatch;
mod restate;
mod retract;
mod route;

use super::PathProperties;
use crate::project_slice::gcode_emit::motion::{
    EmitState, LayerGeometry, append_object_start, exclusion, features, lerp,
};

pub(in crate::project_slice::gcode_emit::motion) enum TowerTravelZ {
    Layer,
    Explicit(f64),
    Type2Entry,
}

#[derive(Clone, Copy)]
pub(in crate::project_slice::gcode_emit::motion) enum TowerTravelComment {
    WipeTower,
    StartPos,
    NozzleChangeStartPos,
}

impl TowerTravelComment {
    const fn suffix(self) -> &'static str {
        match self {
            Self::WipeTower => " ; Travel to a Wipe Tower",
            Self::StartPos => " ; Move to start pos",
            Self::NozzleChangeStartPos => " ; Move to nozzle change start pos",
        }
    }
}

/// `travel_to(erMixed)` accepts an explicit Z without `_extrude`'s Z restatement.
pub(in crate::project_slice::gcode_emit::motion) fn tower_travel(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    first_scaled: (i64, i64),
    geometry: LayerGeometry<'_>,
    (z, comment): (TowerTravelZ, TowerTravelComment),
) -> Result<(), crate::SliceError> {
    let (first_x, first_y) = exclusion::point_to_gcode(
        crate::geometry::Point::new(first_scaled.0, first_scaled.1),
        state,
        geometry.scale,
    );
    let comment = if state.options.gcode_comments {
        comment.suffix()
    } else {
        ""
    };
    let request = approach::Approach {
        first_scaled,
        first_x,
        first_y,
        feature: "Mixed",
        is_perimeter: false,
        comment,
        geometry,
        first_position: !state.positioned,
        layer_change_travel: state.layer_change_travel_pending && state.positioned,
        slope_start_z: None,
        explicit_z: match z {
            TowerTravelZ::Explicit(z) => Some(z),
            _ => None,
        },
        target_z: match z {
            TowerTravelZ::Layer => state.layer_z,
            TowerTravelZ::Explicit(z) => z,
            TowerTravelZ::Type2Entry => state.type2_entry_z,
        },
        type2_entry: matches!(z, TowerTravelZ::Type2Entry),
    };
    approach::emit_needs_travel(output, state, request)
}

pub(super) struct Request<'a> {
    pub(super) first_scaled: (i64, i64),
    pub(super) force_no_extrusion: bool,
    pub(super) first_x: f64,
    pub(super) first_y: f64,
    pub(super) properties: PathProperties<'a>,
    pub(super) geometry: LayerGeometry<'a>,
}

pub(super) fn emit(
    output: &mut Vec<u8>,
    state: &mut EmitState,
    request: Request<'_>,
) -> Result<(), crate::SliceError> {
    let Request {
        first_scaled,
        force_no_extrusion,
        first_x,
        first_y,
        properties,
        geometry,
    } = request;
    let after_contour = std::mem::replace(
        &mut state.last_path_z_contoured,
        properties.explicit_z.is_some(),
    );
    let first_position = !state.positioned;
    // `GCode.cpp:9363–9382` snapshots the generator position before travel,
    // independently of the writer's clarity flag.
    let undefined_at_entry = !state.last_position_defined;
    let layer_change_travel = state.layer_change_travel_pending && !first_position;
    let slope_start_z = properties
        .slope
        .filter(|slope| (slope.z_begin - slope.z_end).abs() > super::SOURCE_EPSILON_MM)
        .map(|slope| {
            lerp(
                state.layer_z - f64::from(properties.height),
                state.layer_z,
                slope.z_begin,
            )
        });
    // `GCode.cpp:6359-6368`: `slope_need_z_travel =
    // m_writer.will_move_z(target_z)` — the writer's live nozzle z
    // (with the lift band), not the nominal layer z.
    let slope_needs_z_travel =
        slope_start_z.is_some_and(|target| approach::travel_will_move_z(state, target));
    let contour_z = properties
        .explicit_z
        .map(|profile| state.layer_z + geometry.scale.unscale(profile.points[0].z));
    // GCode.cpp:7480-7482 restores nominal Z through travel_to_xyz.
    let travel_z = slope_start_z
        .or(contour_z)
        .or(after_contour.then_some(state.layer_z));
    let target_z = travel_z.unwrap_or(state.layer_z);
    let layer_travel_feedrate = state.travel_feedrate;
    state.belt_travel_width = f64::from(properties.width);
    state.belt_travel_is_brim = properties.feature == "Brim";
    state.travel_feedrate = state.pointwise_travel_feedrate([first_x, first_y, target_z]);
    // `GCode.cpp:9226-9227`: the writer's clear flag is not part of the condition, and the
    // change-layer flag counts whatever the writer position.
    let needs_travel = undefined_at_entry
        || state.last_scaled_position != first_scaled
        || state.layer_change_travel_pending
        || slope_needs_z_travel;
    if needs_travel {
        let comment = first_travel_comment(
            state.options.gcode_comments,
            force_no_extrusion,
            properties.description_feature(),
        );
        approach::emit_needs_travel(
            output,
            state,
            approach::Approach {
                first_scaled,
                first_x,
                first_y,
                feature: properties.feature,
                is_perimeter: properties.is_perimeter,
                comment,
                geometry,
                first_position,
                layer_change_travel,
                slope_start_z: travel_z,
                target_z,
                explicit_z: slope_start_z.or(contour_z),
                type2_entry: false,
            },
        )?;
    }
    state.belt_travel_width = 0.;
    state.belt_travel_is_brim = false;
    state.travel_feedrate = layer_travel_feedrate;
    append_object_start(output, state);
    restate::restate(
        output,
        state,
        restate::RestateContext {
            is_sloped: properties.slope.is_some(),
            contour_z,
            undefined_at_entry,
            slope_needs_z_travel,
        },
    );
    // `GCode.cpp:9383`: `_extrude_piece` clears the flag after the
    // restatement check.
    state.layer_change_travel_pending = false;
    Ok(())
}

fn first_travel_comment(
    gcode_comments: bool,
    force_no_extrusion: bool,
    feature: &str,
) -> &'static str {
    if !gcode_comments {
        return "";
    }
    let bridge = features::is_bridge_feature(feature);
    if force_no_extrusion {
        if bridge {
            " ; move to first move inwards before retraction/seam (bridge) point"
        } else {
            " ; move to first move inwards before retraction/seam point"
        }
    } else {
        match (features::feature_description(feature), bridge) {
            ("skirt", false) => " ; move to first skirt point",
            ("brim", false) => " ; move to first brim point",
            ("perimeter", false) => " ; move to first perimeter point",
            ("perimeter", true) => " ; move to first perimeter (bridge) point",
            ("ironing", false) => " ; move to first ironing point",
            ("support ironing", false) => " ; move to first support ironing point",
            ("support transition", false) => " ; move to first support transition point",
            ("support material", false) => " ; move to first support material point",
            ("support material interface", false) => {
                " ; move to first support material interface point"
            }
            ("infill", true) => " ; move to first infill (bridge) point",
            _ => " ; move to first infill point",
        }
    }
}
