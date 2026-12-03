use crate::{
    LayerConfigRange, Project, ProjectObject, SliceError,
    project::effective_config::{
        candidates::z_shrinkage_compensation, resolve_bounded_project_config,
    },
};

use super::{
    bounds, extruders,
    parameters::{SlicingParameters, slicing_parameters},
};

mod adaptive;
mod brush;
mod smooth;
mod texture;
pub use adaptive::generate_adaptive_layer_height_profile;
pub(crate) use brush::BrushDraft;
pub use brush::{LayerHeightEditAction, LayerHeightEditStamp, adjust_layer_height_profile};
pub(crate) use smooth::smooth_current_layer_height_profile;
pub use smooth::{HeightProfileSmoothingParams, smooth_layer_height_profile};
pub use texture::{LayerHeightTexture, LayerHeightTextureLevel};

const EPSILON: f64 = 1e-4;

// Slicing.cpp:882–914 checks the shape and heights of the effective profile.
pub(super) fn is_fixed(parameters: &SlicingParameters, profile: &[f64]) -> bool {
    let approx = |a: f64, b: f64| (a - b).abs() < EPSILON;
    let len = profile.len();
    if !matches!(len, 4 | 8)
        || !approx(profile[1], profile[3])
        || (len == 8 && (profile[2] != profile[4] || !approx(profile[5], profile[7])))
    {
        return false;
    }
    let first = parameters.first_object_layer_height;
    let nominal = parameters.layer_height;
    if profile[2] < 0.5 * first + EPSILON || !approx(profile[3], first) {
        return false;
    }
    let second_midpoint = first + 0.5 * nominal;
    if second_midpoint > profile[len - 2] {
        return true;
    }
    if second_midpoint < profile[len - 4] + EPSILON {
        return false;
    }
    approx(profile[len - 1], nominal)
}

fn profile_object(project: &Project, object_index: usize) -> Result<&ProjectObject, SliceError> {
    project.objects().get(object_index).ok_or_else(|| {
        SliceError::InvalidInput(format!("invalid project object index {object_index}"))
    })
}

fn profile_slicing_parameters(
    project: &Project,
    object_index: usize,
    source: &ProjectObject,
) -> Result<SlicingParameters, SliceError> {
    if source.instances().is_empty() {
        return Err(SliceError::InvalidInput(format!(
            "project object {object_index} has no instances"
        )));
    }
    let resolved = resolve_bounded_project_config(project)?;
    let settings = &resolved.views.full;
    if settings.printer.remaining.belt_printer.0 {
        return Err(SliceError::UnsupportedProjectFeature(
            "adaptive layer height on a belt printer".to_owned(),
        ));
    }
    let (config_index, object) = resolved
        .objects
        .iter()
        .enumerate()
        .find(|(_, object)| object.source_object_index == object_index)
        .ok_or_else(|| {
            SliceError::InvalidInput(format!("project object {object_index} is not printable"))
        })?;
    let object_extruders = extruders::collect_project_object_extruders(
        project.objects(),
        &resolved.objects,
        resolved.logical_filament_count,
    );
    // GLCanvas3D.cpp:854–859,2203–2206 passes the float object maximum and print shrinkage.
    let object_z = f64::from(bounds::object_height(source)? as f32);
    let shrinkage_z = z_shrinkage_compensation(settings, resolved.logical_filament_count);
    slicing_parameters(
        settings,
        &object.object,
        object_z,
        shrinkage_z,
        &object_extruders[config_index],
    )
}

// PrintObject.cpp:3805-3833: validate stored data before regenerating from ranges.
pub(super) fn update_layer_height_profile(
    parameters: &SlicingParameters,
    stored: &[f64],
    ranges: &[LayerConfigRange],
) -> Result<Vec<f64>, SliceError> {
    let mut profile = stored.to_vec();
    if !profile.is_empty()
        && (!profile.len().is_multiple_of(2)
            || (profile[profile.len() - 2] - parameters.object_print_z_uncompensated_max
                + parameters.object_print_z_min)
                .abs()
                > 1e-3)
    {
        profile.clear();
    }
    if profile.is_empty() || profile[1] != parameters.first_object_layer_height {
        // Retain the existing raw range rejection before Slicing.cpp:249 would
        // dereference a missing height. A retained profile bypasses this path.
        if ranges.iter().any(|range| range.layer_height().is_none()) {
            return Err(SliceError::UnsupportedProjectFeature(
                "layer_config_ranges".to_owned(),
            ));
        }
        return Ok(layer_height_profile_from_ranges(parameters, ranges));
    }
    Ok(profile)
}

pub(super) fn layer_height_profile_from_ranges(
    parameters: &SlicingParameters,
    ranges: &[LayerConfigRange],
) -> Vec<f64> {
    let first = parameters.first_object_layer_height;
    let top = parameters.object_print_z_uncompensated_max - parameters.object_print_z_min;
    let compensated_top = parameters.object_print_z_max - parameters.object_print_z_min;
    let mut profile = Vec::with_capacity(ranges.len() * 4 + 8);
    let mut previous_high = None;

    if parameters.first_object_layer_height_fixed() {
        append(&mut profile, 0.0, first);
        append(&mut profile, first, first);
        previous_high = Some(first);
    }
    for range in ranges {
        let Some(height) = range.layer_height() else {
            continue;
        };
        let mut low = range.min_z();
        let high = range.max_z().min(compensated_top);
        if let Some(previous) = previous_high {
            low = low.max(previous);
        }
        if low + EPSILON < high {
            let last_z = if profile.is_empty() {
                0.0
            } else {
                profile[profile.len() - 2]
            };
            if low > last_z + EPSILON {
                append(&mut profile, last_z, parameters.layer_height);
                append(&mut profile, low, parameters.layer_height);
            }
            append(&mut profile, low, height.0);
            append(&mut profile, high, height.0);
            previous_high = Some(high);
        }
    }
    let remaining_start = if profile.is_empty() {
        0.0
    } else {
        profile[profile.len() - 2]
    };
    if remaining_start < top {
        append(&mut profile, remaining_start, parameters.layer_height);
        append(&mut profile, top, parameters.layer_height);
    }
    profile
}

fn append(profile: &mut Vec<f64>, z: f64, height: f64) {
    if !profile.is_empty() {
        let last_z = profile.len() - 2;
        let last_height = profile.len() - 1;
        if approximately_equal(profile[last_height], height)
            && approximately_equal(profile[last_z], z)
        {
            return;
        }
        if approximately_equal(profile[last_height], height)
            && profile.len() >= 4
            && approximately_equal(profile[profile.len() - 3], height)
        {
            profile[last_z] = z;
            return;
        }
    }
    profile.extend([z, height]);
}

// Slicing.cpp:883–914: recognize the fixed first-layer and nominal-height steps.
fn check_object_layers_fixed(slicing: &SlicingParameters, profile: &[f64]) -> bool {
    if !matches!(profile.len(), 4 | 8) || profile[0] != 0.0 {
        return false;
    }
    if !approximately_equal(profile[1], profile[3])
        || (profile.len() == 8
            && (profile[2] != profile[4] || !approximately_equal(profile[5], profile[7])))
    {
        return false;
    }
    let first = slicing.first_object_layer_height;
    if profile[2] < 0.5 * first + EPSILON || !approximately_equal(profile[3], first) {
        return false;
    }
    let next_midpoint = first + 0.5 * slicing.layer_height;
    next_midpoint > profile[profile.len() - 2]
        || (next_midpoint >= profile[profile.len() - 4] + EPSILON
            && approximately_equal(profile[profile.len() - 1], slicing.layer_height))
}

fn approximately_equal(left: f64, right: f64) -> bool {
    (left - right).abs() < EPSILON
}
