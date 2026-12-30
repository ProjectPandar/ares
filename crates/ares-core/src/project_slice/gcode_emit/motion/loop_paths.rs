pub(super) mod adaptive_pa;
mod inward;
mod small_perimeter;
mod wipe_before_external;
pub(super) mod wipe_inward;
use inward::{loop_is_counter_clockwise, path_length};

use super::{EmitState, LayerGeometry};
use crate::project_slice::perimeters::classic::{
    chained_loops::ExtrusionLoopRole,
    materialize::{ExtrusionPath, ExtrusionRole, Point3, ZKind},
};

pub(super) fn emit(
    output: &mut Vec<u8>,
    (loop_, unsupported_distance, wipe_support, count_seam): (
        &crate::project_slice::perimeters::classic::chained_loops::ExtrusionLoop,
        Option<f32>,
        Option<&wipe_inward::WipeInwardSupport>,
        bool,
    ),
    geometry: LayerGeometry<'_>,
    state: &mut EmitState,
    region_perimeters: &[Vec<(i64, i64)>],
) -> Result<(), crate::SliceError> {
    let seam_gap_mm = (state.options.seam_gap / geometry.scale.factor()) * geometry.scale.factor();
    let paths = &loop_.paths;
    let loop_role = loop_.role;
    let small_speed = small_perimeter::speed(paths, &state.options, geometry.scale.factor());
    // `GCode.cpp:5896-5900`: overhang/bridge roles keep the default speed.
    let speed_for_path = |path: &ExtrusionPath| {
        matches!(
            path.role,
            ExtrusionRole::ExternalPerimeter | ExtrusionRole::Perimeter
        )
        .then_some(small_speed)
        .flatten()
    };
    if !state.spiral_vase
        && paths.iter().all(|path| path.z_kind != Some(ZKind::Planar))
        && let Some(scarf) = super::scarf::build(
            paths,
            (loop_role, unsupported_distance),
            geometry,
            &state.options,
            state.layer_index,
        )
    {
        // `GCode.cpp:8579`: active scarf disables the ordinary loop clip.
        if count_seam {
            state.total_seam_gap_distance += seam_gap_mm as f32;
            state.total_seam_scarf_distance += scarf.seam_distance as f32;
        }
        wipe_before_external::append(
            output,
            (loop_, paths.len(), 0.0),
            geometry,
            state,
            region_perimeters,
        )?;
        begin_adaptive_loop(state, paths, 0.0, geometry);
        for path in &scarf.paths {
            super::materialized::emit_subpath(
                output,
                state,
                super::materialized::Emission {
                    path: &path.path,
                    end_clip: 0.0,
                    slope: path.slope,
                    geometry,
                },
                speed_for_path(&path.path),
                super::path::WipeMode::Discard,
            )?;
            state.adaptive_pa_emitted = true;
        }
        state.adaptive_pa_flow = None;
        state.adaptive_pa_emitted = false;
        if state.options.wipe {
            state.wipe_path = wipe_points(&scarf.wipe_paths, geometry);
        }
        wipe_inward::finish_loop(
            output,
            (
                loop_,
                &scarf.wipe_paths,
                (loop_role, scarf.wipe_paths.len(), 0.0),
                wipe_support,
            ),
            geometry,
            state,
        );
        return Ok(());
    }
    // `GCode.cpp:4596-4612,5796-5804`: active vase layers keep complete
    // loops for the full-layer SpiralVase filter.
    let mut remaining_clip = if state.spiral_vase_layer {
        0.0
    } else {
        state.options.seam_gap
    };
    let mut path_count = paths.len();
    while remaining_clip > 0.0 && path_count > 0 {
        let length = path_length(&paths[path_count - 1], geometry);
        if length > remaining_clip {
            break;
        }

        path_count -= 1;
        remaining_clip -= length;
    }
    // GCode.cpp:5804-5805 retains the preceding wipe when clipping consumes the loop.
    if path_count == 0 {
        return Ok(());
    }
    if count_seam && !state.spiral_vase_layer {
        state.total_seam_gap_distance += seam_gap_mm as f32;
    }
    wipe_before_external::append(
        output,
        (loop_, path_count, remaining_clip),
        geometry,
        state,
        region_perimeters,
    )?;
    begin_adaptive_loop(
        state,
        paths,
        if state.spiral_vase_layer {
            0.0
        } else {
            state.options.seam_gap
        },
        geometry,
    );
    state.path_scratch.loop_wipe.clear();
    for (index, path) in paths[..path_count].iter().enumerate() {
        let end_clip = if index + 1 == path_count {
            remaining_clip
        } else {
            0.0
        };
        super::materialized::emit_subpath(
            output,
            state,
            super::materialized::Emission {
                path,
                end_clip,
                slope: None,
                geometry,
            },
            speed_for_path(path),
            super::path::WipeMode::AppendLoop,
        )?;
        state.adaptive_pa_emitted = true;
    }
    state.adaptive_pa_flow = None;
    state.adaptive_pa_emitted = false;
    if state.options.wipe {
        state.wipe_path.clear();
        std::mem::swap(&mut state.wipe_path, &mut state.path_scratch.loop_wipe);
    }
    wipe_inward::finish_loop(
        output,
        (
            loop_,
            paths,
            (loop_role, path_count, remaining_clip),
            wipe_support,
        ),
        geometry,
        state,
    );
    Ok(())
}

fn begin_adaptive_loop(
    state: &mut EmitState,
    paths: &[ExtrusionPath],
    end_clip: f64,
    geometry: LayerGeometry<'_>,
) {
    if !state.options.adaptive_pa.enabled {
        return;
    }
    state.adaptive_pa_flow = adaptive_pa::mean(paths, end_clip, geometry.scale);
    state.adaptive_pa_emitted = false;
}

fn wipe_points(paths: &[ExtrusionPath], geometry: LayerGeometry<'_>) -> Vec<super::arc::Point> {
    let mut points = Vec::new();
    for path in paths {
        for point in &path.polyline.points {
            let point = super::arc::Point {
                x: geometry.scale.unscale(point.x),
                y: geometry.scale.unscale(point.y),
            };
            if points.last() != Some(&point) {
                points.push(point);
            }
        }
    }
    points
}
