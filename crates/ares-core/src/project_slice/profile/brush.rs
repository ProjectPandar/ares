use std::f64::consts::TAU;

use crate::{LayerConfigRange, Project, SliceError};

use super::{
    EPSILON, SlicingParameters, profile_object, profile_slicing_parameters,
    update_layer_height_profile,
};

/// Local edit modes from OrcaSlicer's `Slicing.hpp:182–187`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerHeightEditAction {
    Increase,
    Decrease,
    Reduce,
    Smooth,
}

/// One brush stamp, with its center, thickness delta and full width in millimeters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerHeightEditStamp {
    pub z: f64,
    pub delta: f64,
    pub band_width: f64,
    pub action: LayerHeightEditAction,
}

pub(crate) struct BrushDraft {
    pub(crate) object_id: u32,
    pub(crate) profile: Vec<f64>,
    ranges: Vec<LayerConfigRange>,
    slicing: SlicingParameters,
}

impl BrushDraft {
    pub(crate) fn new(project: &Project, index: usize) -> Result<Self, SliceError> {
        let source = profile_object(project, index)?;
        let slicing = profile_slicing_parameters(project, index, source)?;
        let ranges = source.layer_config_ranges().to_vec();
        let profile =
            update_layer_height_profile(&slicing, source.layer_height_profile(), &ranges)?;
        Ok(Self {
            object_id: source.id(),
            profile,
            ranges,
            slicing,
        })
    }

    pub(crate) fn texture(&self) -> Result<super::LayerHeightTexture, SliceError> {
        super::texture::generate_layer_height_texture(&self.slicing, &self.profile)
    }

    pub(crate) fn is_fixed(&self) -> bool {
        super::check_object_layers_fixed(&self.slicing, &self.profile)
    }

    pub(crate) fn dimensions(&self) -> [f64; 3] {
        [
            self.slicing.object_print_z_uncompensated_max - self.slicing.object_print_z_min,
            self.slicing.layer_height,
            self.slicing.max_layer_height,
        ]
    }

    pub(crate) fn stamp(&mut self, stamp: LayerHeightEditStamp) -> Result<&[f64], SliceError> {
        self.profile = adjust(&self.slicing, &self.ranges, &self.profile, stamp)?;
        Ok(&self.profile)
    }
}

/// Adjusts alternating Z and thickness values for an object without editing the project.
/// The returned profile retains the uncompensated object endpoint and unrounded values.
/// Ports `Slicing.cpp:528–721`.
pub fn adjust_layer_height_profile(
    project: &Project,
    object_index: usize,
    profile: &[f64],
    stamp: LayerHeightEditStamp,
) -> Result<Vec<f64>, SliceError> {
    let source = profile_object(project, object_index)?;
    let slicing = profile_slicing_parameters(project, object_index, source)?;
    adjust(&slicing, source.layer_config_ranges(), profile, stamp)
}

fn adjust(
    slicing: &SlicingParameters,
    ranges: &[LayerConfigRange],
    profile: &[f64],
    stamp: LayerHeightEditStamp,
) -> Result<Vec<f64>, SliceError> {
    let top = slicing.object_print_z_uncompensated_max - slicing.object_print_z_min;
    let (knots, remainder) = profile.as_chunks::<2>();
    if !remainder.is_empty()
        || knots.len() < 2
        || knots[0][0] != 0.0
        || (knots[knots.len() - 1][0] - top).abs() >= EPSILON
        || knots
            .iter()
            .any(|&[z, h]| !z.is_finite() || !h.is_finite() || h <= 0.0)
        || knots.windows(2).any(|pair| pair[0][0] > pair[1][0])
    {
        return Err(SliceError::InvalidInput(
            "expected ordered layer height pairs from zero to the object top".to_owned(),
        ));
    }
    let LayerHeightEditStamp {
        z,
        delta,
        band_width,
        action,
    } = stamp;
    if !z.is_finite() || !delta.is_finite() || !band_width.is_finite() || band_width <= 0.0 {
        return Err(SliceError::InvalidInput(
            "expected finite layer height brush coordinates and positive width".to_owned(),
        ));
    }
    let start = if slicing.first_object_layer_height_fixed() {
        slicing.first_object_layer_height
    } else {
        0.0
    };
    if z < start || z > top {
        return Ok(profile.to_vec());
    }
    let center = knots.partition_point(|knot| knot[0] <= z) - 1;
    let height = interpolate(knots, center, z);
    if ranges
        .iter()
        .any(|range| z >= range.min_z() - height && z <= range.max_z() + height)
    {
        return Ok(profile.to_vec());
    }
    let Some(delta) = limited_delta(slicing, action, height, delta) else {
        return Ok(profile.to_vec());
    };

    let lo = start.max(z - 0.5 * band_width);
    let hi = z + 0.5 * band_width;
    let mut next = knots.partition_point(|knot| knot[0] < lo);
    if next == 0 {
        return Err(SliceError::InvalidInput(
            "layer height brush requires a knot before its band".to_owned(),
        ));
    }
    let mut edited = Vec::with_capacity(knots.len());
    edited.extend_from_slice(&knots[..next]);
    let first = edited.len();
    let mut sample_z = lo;
    while sample_z < hi {
        let old = interpolate(knots, next - 1, sample_z);
        let step = weight(sample_z, stamp) * delta;
        let height = match action {
            LayerHeightEditAction::Increase | LayerHeightEditAction::Decrease => old + step,
            LayerHeightEditAction::Reduce => {
                let difference = old - slicing.layer_height;
                old - difference.clamp(-step, step)
            }
            LayerHeightEditAction::Smooth => old,
        }
        .clamp(slicing.min_layer_height, slicing.max_layer_height);

        let last_z = edited[edited.len() - 1][0];
        if sample_z == top {
            if last_z + EPSILON > sample_z {
                edited.pop();
            }
            edited.push([sample_z, height]);
            next = knots.len();
            break;
        }
        if last_z + EPSILON < sample_z {
            edited.push([sample_z, height]);
        }
        let advanced = (sample_z + 0.1).min(top);
        if advanced <= sample_z {
            return Err(SliceError::InvalidInput(
                "layer height brush Z step does not advance".to_owned(),
            ));
        }
        sample_z = advanced;
        while next < knots.len() && knots[next][0] < sample_z {
            next += 1;
        }
    }
    let end = edited.len();
    if next < knots.len() {
        edited.extend_from_slice(&knots[next..]);
    } else if edited[end - 1][0] + 0.5 * EPSILON < top {
        edited.push(knots[knots.len() - 1]);
    }
    if action == LayerHeightEditAction::Smooth {
        smooth_band(&mut edited, first..end, stamp);
    }
    Ok(edited.into_flattened())
}

fn interpolate(knots: &[[f64; 2]], index: usize, z: f64) -> f64 {
    let [z1, h1] = knots[index];
    let Some(&[z2, h2]) = knots.get(index + 1) else {
        return h1;
    };
    let t = (z - z1) / (z2 - z1);
    (1.0 - t) * h1 + t * h2
}

fn limited_delta(
    slicing: &SlicingParameters,
    action: LayerHeightEditAction,
    height: f64,
    delta: f64,
) -> Option<f64> {
    let delta = match action {
        LayerHeightEditAction::Increase => delta,
        LayerHeightEditAction::Decrease => -delta,
        LayerHeightEditAction::Reduce | LayerHeightEditAction::Smooth => {
            let step = delta.abs().min((slicing.layer_height - height).abs());
            return (step >= EPSILON).then_some(step);
        }
    };
    if delta > 0.0 {
        let max = slicing.max_layer_height;
        (height < max - EPSILON).then_some(delta.min(max - height))
    } else {
        let min = slicing.min_layer_height;
        (height > min + EPSILON).then_some(delta.max(min - height))
    }
}

fn weight(z: f64, stamp: LayerHeightEditStamp) -> f64 {
    let offset = z - stamp.z;
    if offset.abs() < 0.5 * stamp.band_width {
        0.5 + 0.5 * (TAU * offset / stamp.band_width).cos()
    } else {
        0.0
    }
}

fn smooth_band(knots: &mut [[f64; 2]], band: std::ops::Range<usize>, stamp: LayerHeightEditStamp) {
    let end = band.end.min(knots.len() - 1);
    let mut previous = knots.to_vec();
    for _ in 0..6 {
        previous.copy_from_slice(knots);
        for i in band.start..end {
            let t = 0.5 * weight(previous[i][0], stamp);
            knots[i][1] =
                (1.0 - t) * previous[i][1] + 0.5 * t * (previous[i - 1][1] + previous[i + 1][1]);
        }
    }
}
