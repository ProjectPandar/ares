use crate::SliceError;

use super::parameters::SlicingParameters;

const PROGRESS_ERROR: &str = "layer_height does not advance print_z";
const NONFINITE_ERROR: &str = "nonfinite layer generation value";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LayerPair {
    pub(super) lo: f64,
    pub(super) hi: f64,
}

/// Layer identity and height coordinates from `libslic3r/Layer.hpp::Layer`
/// (`id`, `height`, `print_z`, `slice_z`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PlannedLayer {
    pub(super) id: usize,
    pub(super) height: f64,
    pub(super) print_z: f64,
    pub(super) slice_z: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PlannedPrintObject {
    pub(super) source_object_index: usize,
    pub(super) transform_index: usize,
    pub(super) slicing_parameters: SlicingParameters,
    pub(super) layers: Vec<PlannedLayer>,
    pub(super) belt_slice: Option<super::belt::BeltSlice>,
}

#[derive(Clone, Copy)]
pub(super) struct LayerPlanOptions {
    pub(super) precise_z_height: bool,
    pub(super) zaa_min_z: Option<f64>,
    pub(super) belt_slice: Option<super::belt::BeltSlice>,
}

pub(super) fn generate_layer_pairs(
    parameters: &SlicingParameters,
    profile: &[f64],
) -> Result<Vec<LayerPair>, SliceError> {
    let mut print_z = 0.0;
    let mut pairs = Vec::new();
    if parameters.first_object_layer_height_fixed() {
        print_z = parameters.first_object_layer_height;
        pairs.push(LayerPair {
            lo: 0.0,
            hi: print_z,
        });
    }
    let object_height = parameters.object_print_z_max - parameters.object_print_z_min;
    let shrinkage_z = parameters.object_shrinkage_compensation_z;
    let mut profile_index = 0;
    let mut probe = print_z + 0.5 * parameters.min_layer_height;
    require_finite(probe)?;

    while probe < object_height {
        let height = profile_height(parameters, profile, &mut profile_index, probe, shrinkage_z)?;
        require_finite(height)?;
        let candidate_midpoint = print_z + 0.5 * height;
        require_finite(candidate_midpoint)?;
        if candidate_midpoint >= object_height {
            break;
        }

        let next_print_z = print_z + height;
        require_finite(next_print_z)?;
        if next_print_z <= print_z {
            return Err(invalid(PROGRESS_ERROR));
        }
        pairs.push(LayerPair {
            lo: print_z,
            hi: next_print_z,
        });
        print_z = next_print_z;
        probe = print_z + 0.5 * parameters.min_layer_height;
        require_finite(probe)?;
    }
    Ok(pairs)
}

fn profile_height(
    parameters: &SlicingParameters,
    profile: &[f64],
    profile_index: &mut usize,
    probe: f64,
    shrinkage_z: f64,
) -> Result<f64, SliceError> {
    if *profile_index >= profile.len() {
        return Ok(parameters.min_layer_height);
    }
    let mut next = *profile_index + 2;
    while next < profile.len() {
        let next_z = profile[next] * shrinkage_z;
        require_finite(next_z)?;
        if probe < next_z {
            break;
        }
        *profile_index = next;
        next += 2;
    }

    let z1 = profile[*profile_index] * shrinkage_z;
    let h1 = profile[*profile_index + 1];
    require_finite(z1)?;
    require_finite(h1)?;
    if next >= profile.len() {
        return Ok(h1);
    }
    let z2 = profile[next] * shrinkage_z;
    let h2 = profile[next + 1];
    require_finite(z2)?;
    require_finite(h2)?;
    let position = (probe - z1) / (z2 - z1);
    require_finite(position)?;
    Ok((1.0 - position) * h1 + position * h2)
}

pub(super) fn adjust_layer_pairs_to_object_height(
    parameters: &SlicingParameters,
    pairs: &mut [LayerPair],
) -> Result<bool, SliceError> {
    let object_height = parameters.object_print_z_max - parameters.object_print_z_min;
    let Some(last) = pairs.last() else {
        return Ok(false);
    };
    if (last.hi - object_height).abs() < 1.0e-4 {
        return Ok(true);
    }
    if pairs.len() < 6 {
        return Ok(false);
    }
    let start = pairs.len() - 5;
    let mut heights = pairs[start..]
        .iter()
        .map(|pair| pair.hi - pair.lo)
        .collect::<Vec<_>>();
    let mut adjustable = [true; 5];
    let grow = last.hi < object_height;
    let mut gap = (last.hi - object_height).abs();
    // `Slicing.cpp:756-809` (`adjust_layer_series_to_align_object_height`):
    // `can_adjust[i]` gates only the boundary-clamp checks; subsequent
    // iterations still apply the `else` delta update to saturated layers.
    let boundary = if grow {
        parameters.max_layer_height
    } else {
        parameters.min_layer_height
    };
    while gap > 0.0 {
        let count = adjustable.iter().filter(|enabled| **enabled).count();
        if count == 0 {
            return Ok(false);
        }
        let delta = gap / count as f64;
        let signed_delta = if grow { delta } else { -delta };
        let mut remaining = 0.0;
        for (height, enabled) in heights.iter_mut().zip(&mut adjustable) {
            if *enabled && (*height - boundary).abs() < 1.0e-4 {
                remaining += delta;
                *enabled = false;
                continue;
            }
            let candidate = *height + signed_delta;
            let exceeds = if grow {
                candidate > boundary
            } else {
                candidate < boundary
            };
            if *enabled && exceeds {
                remaining += (candidate - boundary).abs();
                *height = boundary;
                *enabled = false;
            } else {
                *height = candidate;
            }
        }
        require_finite(remaining)?;
        gap = remaining;
        if gap.abs() < 1.0e-4 {
            break;
        }
    }
    for index in 0..5 {
        if index > 0 {
            pairs[start + index].lo = pairs[start + index - 1].hi;
        }
        pairs[start + index].hi = pairs[start + index].lo + heights[index];
    }
    Ok(true)
}

pub(super) fn planned_layers_with_zaa(
    pairs: &[LayerPair],
    zaa_min_z: Option<f64>,
    parameters: &SlicingParameters,
) -> Result<Vec<PlannedLayer>, SliceError> {
    // A thin object with a raft can produce no layer pairs. Keep the empty
    // series so `prepare_post_top_empty_layers` reports the missing layers
    // error (`PrintObjectSlice.cpp:958-959`) instead of an internal failure.
    // `new_layers` (`PrintObjectSlice.cpp:56-69`): the layer id starts
    // at `raft_layers()` and `print_z = hi + object_print_z_min` —
    // `hi` is object-relative, so the raft offset lands here and
    // propagates to Z-dependent fills (`Fill.cpp:1243`).
    // `SlicingParameters::raft_layers()` (`Slicing.hpp:42`).
    let raft_layers = parameters.base_raft_layers + parameters.interface_raft_layers;
    let object_z_min = parameters.object_print_z_min;
    pairs
        .iter()
        .enumerate()
        .map(|(index, pair)| {
            let height = pair.hi - pair.lo;
            let print_z = pair.hi + object_z_min;
            // OrcaSlicer 2.4.2 `PrintObjectSlice.cpp::compute_slice_z`.
            let slice_z = match (index, zaa_min_z) {
                (0, _) | (_, None) => 0.5 * (pair.lo + pair.hi),
                (_, Some(offset)) => pair.lo + offset,
            };
            require_finite(height)?;
            require_finite(print_z)?;
            require_finite(slice_z)?;
            let is_approx = |value: f64, test: f64| (value - test).abs() < 1e-4;
            if (slice_z < pair.lo && !is_approx(slice_z, pair.lo))
                || (slice_z > pair.hi && !is_approx(slice_z, pair.hi))
            {
                return Err(invalid("Bad min Z value"));
            }
            Ok(PlannedLayer {
                id: index + raft_layers,
                height,
                print_z,
                slice_z,
            })
        })
        .collect()
}

pub(super) fn plan_print_object(
    (source_object_index, transform_index): (usize, usize),
    parameters: &SlicingParameters,
    profile: &[f64],
    options: LayerPlanOptions,
) -> Result<PlannedPrintObject, SliceError> {
    let mut pairs = generate_layer_pairs(parameters, profile)?;
    if options.precise_z_height {
        adjust_layer_pairs_to_object_height(parameters, &mut pairs)?;
    }
    Ok(PlannedPrintObject {
        source_object_index,
        transform_index,
        slicing_parameters: parameters.clone(),
        layers: planned_layers_with_zaa(&pairs, options.zaa_min_z, parameters)?,
        belt_slice: options.belt_slice,
    })
}

fn require_finite(value: f64) -> Result<(), SliceError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(invalid(NONFINITE_ERROR))
    }
}

fn invalid(message: &str) -> SliceError {
    SliceError::InvalidInput(message.to_owned())
}
