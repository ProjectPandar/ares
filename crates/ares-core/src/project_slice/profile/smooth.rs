use std::f64::consts::PI;

use crate::{Project, SliceError};

use super::{
    SlicingParameters, profile_object, profile_slicing_parameters, update_layer_height_profile,
};

/// Options from `Slicing.hpp:169–176`, used by the Smooth button in `GLCanvas3D.cpp:421–458`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeightProfileSmoothingParams {
    /// Gaussian radius in knots. Zero is treated as one.
    pub radius: u32,
    /// Do not raise any height above its input value.
    pub keep_min: bool,
}

impl Default for HeightProfileSmoothingParams {
    fn default() -> Self {
        Self {
            radius: 5,
            keep_min: false,
        }
    }
}

/// Smooths the given object's profile without editing the project or moving its Z knots.
///
/// `object_index` indexes [`Project::objects`]. `profile` contains alternating finite,
/// nonnegative, nondecreasing Z values and finite positive heights. This ports
/// `Slicing.cpp:419–524`, called by the layer editor after loading or generating a profile.
/// The returned profile is not rounded. Belt printers are not supported.
pub fn smooth_layer_height_profile(
    project: &Project,
    object_index: usize,
    profile: &[f64],
    params: HeightProfileSmoothingParams,
) -> Result<Vec<f64>, SliceError> {
    let source = profile_object(project, object_index)?;
    let slicing = profile_slicing_parameters(project, object_index, source)?;
    smooth_profile(&slicing, profile, params)
}

/// Smooth using the profile initialized by the editor (`GLCanvas3D.cpp:805–822`).
pub(crate) fn smooth_current_layer_height_profile(
    project: &Project,
    object_index: usize,
    params: HeightProfileSmoothingParams,
) -> Result<Vec<f64>, SliceError> {
    let source = profile_object(project, object_index)?;
    let slicing = profile_slicing_parameters(project, object_index, source)?;
    let profile = update_layer_height_profile(
        &slicing,
        source.layer_height_profile(),
        source.layer_config_ranges(),
    )?;
    smooth_profile(&slicing, &profile, params)
}

fn smooth_profile(
    slicing: &SlicingParameters,
    profile: &[f64],
    params: HeightProfileSmoothingParams,
) -> Result<Vec<f64>, SliceError> {
    let (knots, remainder) = profile.as_chunks::<2>();
    if !remainder.is_empty()
        || knots
            .iter()
            .any(|&[z, h]| !z.is_finite() || z < 0.0 || !h.is_finite() || h <= 0.0)
        || knots.windows(2).any(|pair| pair[0][0] > pair[1][0])
    {
        return Err(SliceError::InvalidInput(
            "expected layer-height pairs with nondecreasing nonnegative Z and positive heights"
                .to_owned(),
        ));
    }

    let skip = if slicing.first_object_layer_height_fixed() {
        4
    } else {
        0
    };
    let count = profile.len().saturating_sub(skip) / 2;
    if count < 3 {
        return Ok(profile.to_vec());
    }

    let radius = params.radius.max(1) as usize;
    let sigma = 0.3 * (radius - 1) as f64 + 0.8;
    let two_sq_sigma = 2.0 * sigma * sigma;
    let inv_root = 1.0 / (PI * two_sq_sigma).sqrt();
    let reach = radius.min(count - 1);
    let kernel: Vec<_> = (0..=reach)
        .map(|offset| {
            let x = offset as f64;
            inv_root * (-x * x / two_sq_sigma).exp()
        })
        .collect();
    let (minimum, maximum) = (slicing.min_layer_height, slicing.max_layer_height);
    let delta_h = maximum - minimum;
    let inv_delta_h = if delta_h == 0.0 { 1.0 } else { 1.0 / delta_h };
    let max_z_band = radius as f64 * slicing.layer_height;

    let mut current = profile.to_vec();
    let mut next = current.clone();
    for _ in 0..6 {
        let (input, _) = current[skip..].as_chunks::<2>();
        let (output, _) = next[skip..].as_chunks_mut::<2>();
        for (i, &[z, height]) in input.iter().enumerate() {
            let begin = i.saturating_sub(reach);
            let end = (i + reach + 1).min(count);
            let mut sum = 0.0;
            let mut total = 0.0;
            let neighbors = (begin..end)
                .zip(&input[begin..end])
                .filter(|(_, knot)| (z - knot[0]).abs() * slicing.layer_height <= max_z_band);
            for (j, &[_, other_height]) in neighbors {
                let dh = (maximum - other_height).abs();
                let weight = kernel[i.abs_diff(j)] * (dh * inv_delta_h).sqrt();
                sum += weight * other_height;
                total += weight;
            }
            let blurred = if total == 0.0 { height } else { sum / total }.clamp(minimum, maximum);
            output[i][1] = if params.keep_min {
                blurred.min(height)
            } else {
                blurred
            };
        }
        std::mem::swap(&mut current, &mut next);
    }
    Ok(current)
}
