//! Brim/skirt loop emission (`GCode::extrude_entity("brim"/"skirt")`).

use super::arc;
use super::features::PathProperties;
use super::local_cursor;
use super::path;
use super::state::{EmitState, LayerGeometry};
use crate::geometry::Point;
use crate::project_slice::gcode_emit::motion::SkirtLoopFlow;

pub(in crate::project_slice::gcode_emit) fn emit_brim_loop(
    output: &mut Vec<u8>,
    points: impl Iterator<Item = (i64, i64)>,
    flow: SkirtLoopFlow,
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    state.adaptive_pa_flow = Some(flow.mm3_per_mm * state.current_brim_flow_ratio);
    state.adaptive_pa_emitted = false;
    // `GCode::extrude_entity("brim")` dispatches to `extrude_loop`, which
    // splits every non-perimeter loop at the point nearest the last
    // position (`GCode.cpp:5771`). The projection foot truncates in plate
    // coordinates, so split there and restore, exactly like the skirt
    // (`GCode::generate_skirt` `set_origin(unscale(Point(0,0)))`).
    let points = points.collect::<Vec<_>>();
    if points.len() >= 2 {
        let offset = (
            (state.offset.0 / geometry.scale.factor()).round() as i64,
            (state.offset.1 / geometry.scale.factor()).round() as i64,
        );
        let cursor = local_cursor(state, geometry);
        let plate_target = Point::new(cursor.x() + offset.0, cursor.y() + offset.1);
        let plate = points
            .iter()
            .map(|&(x, y)| Point::new(x + offset.0, y + offset.1))
            .collect::<Vec<_>>();
        let oriented = if state.spiral_vase {
            crate::project_slice::gcode_emit::skirt::orient_for_spiral(
                &plate,
                state.options.wall_direction,
            )
        } else {
            std::borrow::Cow::Borrowed(plate.as_slice())
        };
        let mut split =
            crate::project_slice::gcode_emit::skirt::split_at_nearest(&oriented, plate_target)
                .iter()
                .map(|point| (point.x(), point.y()))
                .collect::<Vec<_>>();
        // Same plate-frame seam-gap clip as the skirt
        // (`GCode.cpp:5804` truncates toward zero on plate ints).
        super::clip::clip_end(
            &mut split,
            state.current_seam_gap_mm() / geometry.scale.factor(),
        );
        path::emit(
            output,
            split
                .iter()
                .map(|point| (point.0 - offset.0, point.1 - offset.1)),
            PathProperties {
                explicit_z: None,
                mm3_per_mm: flow.mm3_per_mm,
                width: flow.width,
                height: flow.height,
                feature: "Brim",
                is_perimeter: false,
                is_support: false,
                // Already clipped in the plate frame above.
                end_clip: 0.0,
                fitting: &[],
                slope: None,
            },
            geometry,
            state,
        )?;
        // `extrude_loop`'s wipe storage (GCode.cpp:5979-5991) concatenates
        // the loop's paths FORWARD (no reverse) — the brim retract's wipe
        // walks the ring from the seam. `path::emit` stored the reversed
        // per-path list; overwrite with the pre-clip split in order.
        if state.options.wipe {
            state.wipe_path = split
                .iter()
                .map(|point| arc::Point {
                    x: geometry.scale.unscale(point.0 - offset.0),
                    y: geometry.scale.unscale(point.1 - offset.1),
                })
                .collect::<Vec<_>>();
        }
        state.adaptive_pa_flow = None;
        state.adaptive_pa_emitted = false;
        return Ok(());
    }
    path::emit(
        output,
        points.into_iter(),
        PathProperties {
            explicit_z: None,
            mm3_per_mm: flow.mm3_per_mm,
            width: flow.width,
            height: flow.height,
            feature: "Brim",
            is_perimeter: false,
            is_support: false,
            end_clip: state.current_seam_gap_mm(),
            fitting: &[],
            slope: None,
        },
        geometry,
        state,
    )?;
    state.adaptive_pa_flow = None;
    state.adaptive_pa_emitted = false;
    Ok(())
}

/// `GCode.cpp::extrude_path`: belt brim is open and always on the belt plane.
/// Leave `state.on_first_layer` untouched so `travel_to` (`GCode.cpp:10522`)
/// observes the no-arg `on_first_layer()` state (`false` when `m_layer` is
/// null on the apron, `GCode.cpp:6197`), while `path_on_first_layer()` keeps
/// pointwise belt-plane classification (`GCode.hpp:998-1003`).
pub(in crate::project_slice::gcode_emit) fn emit_belt_brim(
    output: &mut Vec<u8>,
    paths: &[crate::project_slice::belt::brim::BandPath],
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    state.belt_brim_emit = true;
    let travel_speed = std::mem::replace(
        &mut state.travel_feedrate,
        state.options.first_layer_travel_feedrate,
    );
    state.use_external_mp = true;
    let speed = state
        .current_support_speed
        .get_at(state.options.nozzle_config_index);
    let result = paths.iter().try_for_each(|path| {
        path::emit_with_speed(
            output,
            path.polyline.points().iter().map(|p| (p.x(), p.y())),
            (
                PathProperties {
                    explicit_z: None,
                    mm3_per_mm: path.mm3_per_mm,
                    width: path.width,
                    height: path.height,
                    feature: "Brim",
                    is_perimeter: false,
                    is_support: false,
                    end_clip: 0.0,
                    fitting: &[],
                    slope: None,
                },
                Some(speed),
            ),
            geometry,
            state,
        )
    });
    state.use_external_mp = false;
    state.avoid_crossing_disabled_once = true;
    state.travel_feedrate = travel_speed;
    state.belt_brim_emit = false;
    result
}

/// Flow and clipping state for the skirt loop (`GCode.cpp:5804`, `Flow.hpp::Flow`).
pub(in crate::project_slice::gcode_emit) struct SkirtLoopParameters {
    pub(in crate::project_slice::gcode_emit) flow: SkirtLoopFlow,
    // The skirt seam gap is clipped by the caller on the plate-frame
    // polyline (`GCode.cpp:5804`); `preclipped` suppresses the local-frame
    // `end_clip` inside `path::emit`.
    pub(in crate::project_slice::gcode_emit) preclipped: bool,
}

pub(in crate::project_slice::gcode_emit) fn emit_skirt_loop(
    output: &mut Vec<u8>,
    points: impl Iterator<Item = (i64, i64)>,
    SkirtLoopParameters { flow, preclipped }: SkirtLoopParameters,
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
) -> Result<(), crate::SliceError> {
    state.adaptive_pa_flow = Some(flow.mm3_per_mm);
    state.adaptive_pa_emitted = false;
    // GCode.cpp:4438-4441 passes the live object speed before layer/role overrides.
    path::emit_with_speed(
        output,
        points,
        (
            PathProperties {
                explicit_z: None,
                mm3_per_mm: flow.mm3_per_mm,
                width: flow.width,
                height: flow.height,
                feature: "Skirt",
                is_perimeter: false,
                is_support: false,
                // `GCode::extrude_loop` clips every loop by the seam gap
                // (`GCode.cpp:5778-5790`) on the plate-frame polyline; the
                // skirt caller pre-clips in that frame, so `path::emit` must
                // not clip again.
                end_clip: if preclipped {
                    0.0
                } else {
                    state.options.seam_gap
                },
                fitting: &[],
                slope: None,
            },
            Some(
                state
                    .current_support_speed
                    .get_at(state.options.nozzle_config_index),
            ),
        ),
        geometry,
        state,
    )?;
    state.adaptive_pa_flow = None;
    state.adaptive_pa_emitted = false;
    // `GCode.cpp:5979-5991` stores loop wipe paths forward so the wipe
    // wraps from the loop end back toward the path start.
    if state.options.wipe {
        state.wipe_path.reverse();
    }
    Ok(())
}
