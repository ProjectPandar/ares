// Arachne wall-path parameter preparation and the first-slice scope gate
// from OrcaSlicer v2.4.2 `Arachne/WallToolPaths.cpp:26-71::make_paths_params`
// (called by `PerimeterGenerator.cpp:2166`) and the per-record dispatch scope
// of `PerimeterGenerator::process_arachne`
// (`PerimeterGenerator.cpp:2093-2519`). Configurations outside the ported
// vertical slice stay typed-rejected; there is no classic fallback.

use crate::{ObjectOptions, OrcaFloats, RegionOptions, SliceError, geometry::CoordinateScale};

const EPSILON: f64 = 1e-4;

/// `Arachne::WallToolPathsParams` as produced by `make_paths_params`, in
/// scaled coordinates (`WallToolPaths.cpp:26-71`).
#[derive(Clone, Copy, Debug)]
pub(in crate::project_slice) struct ArachneWallParams {
    pub(in crate::project_slice) min_feature_size: i64,
    pub(in crate::project_slice) min_length_factor: f64,
    pub(in crate::project_slice) min_bead_width: i64,
    pub(in crate::project_slice) wall_transition_filter_deviation: i64,
    pub(in crate::project_slice) wall_transition_length: i64,
    pub(in crate::project_slice) wall_transition_angle: f64,
    pub(in crate::project_slice) wall_distribution_count: i32,
    pub(in crate::project_slice) wall_maximum_resolution: i64,
    pub(in crate::project_slice) wall_maximum_deviation: i64,
}

/// The per-record configuration `process_arachne` derives before generating
/// walls (`PerimeterGenerator.cpp:2107-2125,2113-2141,2273-2280`).
#[derive(Clone, Copy, Debug)]
pub(in crate::project_slice) struct ArachneRecordConfig {
    pub(in crate::project_slice) params: ArachneWallParams,
    pub(in crate::project_slice) scaled_resolution: f64,
    pub(in crate::project_slice) surface_simplify_resolution: f64,
    pub(in crate::project_slice) is_bottom_layer: bool,
    pub(in crate::project_slice) is_topmost_layer: bool,
    pub(in crate::project_slice) only_one_wall_first_layer: bool,
    pub(in crate::project_slice) only_one_wall_top: bool,
    pub(in crate::project_slice) top_fill_replaces_inner_walls: bool,
    pub(in crate::project_slice) raft_layers: i32,
    pub(in crate::project_slice) precise_outer_wall: bool,
    pub(in crate::project_slice) outer_wall_first: bool,
    pub(in crate::project_slice) outer_walls_first_for_brim: bool,
}

/// Print-level inputs to `PerimeterGenerator::process_arachne`.
#[derive(Clone, Copy)]
pub(in crate::project_slice) struct PrintParameters<'a> {
    pub(in crate::project_slice) enable_arc_fitting: bool,
    pub(in crate::project_slice) resolution: f64,
    pub(in crate::project_slice) nozzle_diameters: &'a OrcaFloats,
    pub(in crate::project_slice) scale: CoordinateScale,
}

pub(in crate::project_slice) fn validate_record(
    region: &RegionOptions,
    object: &ObjectOptions,
    layer_id: usize,
    upper_layer_index: Option<usize>,
    PrintParameters {
        enable_arc_fitting,
        resolution,
        nozzle_diameters,
        scale,
    }: PrintParameters<'_>,
) -> Result<ArachneRecordConfig, SliceError> {
    let nozzle_index = region
        .outer_wall_filament_id
        .0
        .checked_sub(1)
        .and_then(|index| usize::try_from(index).ok())
        .filter(|index| *index < nozzle_diameters.0.len())
        .unwrap_or(0);
    let _ = nozzle_index;
    // `m_scaled_resolution` floor of `1e-4` and the arc-fitting resolution
    // reduction (`PerimeterGenerator.cpp:2119-2122`).
    let effective_resolution = if resolution > EPSILON {
        resolution
    } else {
        EPSILON
    };
    let scaled_resolution = effective_resolution / scale.factor();
    let surface_simplify_resolution = if enable_arc_fitting {
        0.2 * scaled_resolution
    } else {
        scaled_resolution
    };
    // PerimeterGenerator.cpp:3204-3212 (`brim_puts_outer_walls_first`).
    let outer_walls_first_for_brim = layer_id == 0
        && object.brim_width.0 > 0.0
        && matches!(
            object.brim_type,
            crate::ProcessBrimType::OuterOnly
                | crate::ProcessBrimType::OuterAndInner
                | crate::ProcessBrimType::LeadingEdgeOnly
        );
    Ok(ArachneRecordConfig {
        params: make_paths_params(layer_id, object, nozzle_diameters, scale)?,
        scaled_resolution,
        surface_simplify_resolution,
        is_bottom_layer: i32::try_from(layer_id).is_ok_and(|layer| layer == object.raft_layers.0),
        is_topmost_layer: upper_layer_index.is_none(),
        // v2.5.0-beta PerimeterGenerator.cpp:628-631,2682,2708-2711.
        only_one_wall_first_layer: region.only_one_wall_first_layer.0
            && region.bottom_shell_layers.0 > 0,
        // v2.5.0-beta PerimeterGenerator.cpp:619-622,2681,2713-2716,2735-2739.
        only_one_wall_top: region.only_one_wall_top.0 && region.top_shell_layers.0 > 0,
        // PerimeterGenerator.cpp:637–640.
        top_fill_replaces_inner_walls: super::super::top_wall::top_fill_replaces_inner_walls(
            region,
        ),
        raft_layers: object.raft_layers.0,
        precise_outer_wall: region.precise_outer_wall.0
            && region.wall_sequence == crate::ProcessWallSequence::InnerOuter,
        // v2.5.0-beta PerimeterGenerator.cpp:2909-2911.
        outer_wall_first: is_outer_wall_first(region, layer_id) || outer_walls_first_for_brim,
        outer_walls_first_for_brim,
    })
}

/// `is_outer_wall_first` (`PerimeterGenerator.cpp:2273-2280`): the layer-0
/// rule disables the inner-outer-inner sequence.
pub(in crate::project_slice) fn is_outer_wall_first(
    region: &RegionOptions,
    layer_id: usize,
) -> bool {
    if layer_id == 0 {
        region.wall_sequence == crate::ProcessWallSequence::OuterInner
    } else {
        matches!(
            region.wall_sequence,
            crate::ProcessWallSequence::OuterInner | crate::ProcessWallSequence::InnerOuterInner
        )
    }
}

/// `make_paths_params` (`WallToolPaths.cpp:26-71`).
fn make_paths_params(
    layer_id: usize,
    object: &ObjectOptions,
    nozzle_diameters: &OrcaFloats,
    scale: CoordinateScale,
) -> Result<ArachneWallParams, SliceError> {
    let min_nozzle_diameter = nozzle_diameters
        .0
        .iter()
        .map(|diameter| diameter.0)
        .fold(f64::INFINITY, f64::min);
    if !min_nozzle_diameter.is_finite() {
        return Err(invalid("invalid Orca option nozzle_diameter"));
    }
    // `WallToolPaths.hpp:29-36` stores the mm fields as `float` before
    // `WallToolPaths.cpp:98-101,529` scales them via `scaled<coord_t>(float)`.
    let scaled_percent = |percent: f64| -> Result<i64, SliceError> {
        scale
            .checked_scale_f32((percent * 0.01 * min_nozzle_diameter) as f32)
            .ok_or_else(|| invalid("arachne wall parameters exceed the coordinate range"))
    };
    let scaled_float = |value: f64, key: &str| -> Result<i64, SliceError> {
        scale
            .checked_scale(value)
            .ok_or_else(|| SliceError::InvalidInput(format!("invalid Orca option {key}")))
    };
    Ok(ArachneWallParams {
        min_feature_size: scaled_percent(object.min_feature_size.0)?,
        // `WallToolPaths.cpp:55-58`: a factor of 0 reads as unset.
        min_length_factor: if object.min_length_factor.0 == 0.0 {
            0.5
        } else {
            f64::from(object.min_length_factor.0 as f32)
        },
        min_bead_width: if layer_id == 0 {
            scaled_percent(object.initial_layer_min_bead_width.0)?
        } else {
            scaled_percent(object.min_bead_width.0)?
        },
        wall_transition_filter_deviation: scaled_percent(
            object.wall_transition_filter_deviation.0,
        )?,
        wall_transition_length: scaled_percent(object.wall_transition_length.0)?,
        wall_transition_angle: object.wall_transition_angle.0,
        wall_distribution_count: object.wall_distribution_count.0,
        wall_maximum_resolution: scaled_float(
            object.wall_maximum_resolution.0,
            "wall_maximum_resolution",
        )?,
        wall_maximum_deviation: scaled_float(
            object.wall_maximum_deviation.0,
            "wall_maximum_deviation",
        )?,
    })
}

fn invalid(message: &str) -> SliceError {
    SliceError::InvalidInput(message.to_owned())
}
