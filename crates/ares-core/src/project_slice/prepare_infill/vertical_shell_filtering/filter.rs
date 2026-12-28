use crate::{
    SliceError,
    geometry::{
        BoundingBox, CoordinateScale, ExPolygon, JoinType, Polygon,
        clip_clipper_polygons_with_subject_bbox, difference_polygons_paths,
        intersection_ex_polygons, offset_paths,
    },
    project_slice::prepare_infill::{
        surface_type_detection::types::PreparedSurfaceTypeRecord,
        vertical_shell_filtering::range_error,
        vertical_shell_regularization::{self, types::VerticalShellRegularization},
        vertical_shell_trimming::{self, types::VerticalShellTrim},
    },
};

use super::types::VerticalShellTinyFilter;

const SCALED_AREA_SMALL_MM: f64 = 1.5;
const SCALED_AREA_LARGE_MM: f64 = 8.0;
const EPSILON_MM: f64 = 1.0e-4;
const DEFAULT_MITER_LIMIT: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Thresholds {
    pub(super) minimum: f32,
    pub(super) scaled_small: i64,
    pub(super) scaled_large: i64,
    pub(super) small: f32,
    pub(super) large: f32,
    pub(super) epsilon_quotient: f64,
}

pub(super) fn thresholds(solid_infill_spacing: i64, scale: CoordinateScale) -> Thresholds {
    let minimum = vertical_shell_regularization::minimum_spacing(solid_infill_spacing);
    let scaled_small = scale
        .checked_scale(SCALED_AREA_SMALL_MM)
        .expect("source area constant fits every supported coordinate scale");
    let scaled_large = scale
        .checked_scale(SCALED_AREA_LARGE_MM)
        .expect("source area constant fits every supported coordinate scale");
    let small = minimum * scaled_small as f32;
    let large = minimum * scaled_large as f32;
    let epsilon_quotient = EPSILON_MM / scale.factor();
    Thresholds {
        minimum,
        scaled_small,
        scaled_large,
        small,
        large,
        epsilon_quotient,
    }
}

pub(super) struct RecordOperands<'a> {
    pub(super) trim: &'a VerticalShellTrim,
    pub(super) regularization: &'a VerticalShellRegularization,
    pub(super) current: &'a PreparedSurfaceTypeRecord,
    pub(super) previous_lslices: Option<&'a [ExPolygon]>,
    pub(super) next_lslices: Option<&'a [ExPolygon]>,
}

pub(super) fn filter_record(
    operands: RecordOperands<'_>,
    solid_infill_spacing: i64,
    scale: CoordinateScale,
) -> Result<VerticalShellTinyFilter, SliceError> {
    let RecordOperands {
        trim,
        regularization,
        current,
        previous_lslices,
        next_lslices,
    } = operands;
    if trim.shell.is_empty() || regularization.regularized_shell.is_empty() {
        return Ok(VerticalShellTinyFilter {
            filtered_shell: Vec::new(),
        });
    }

    let limits = thresholds(solid_infill_spacing, scale);
    let epsilon = limits.epsilon_quotient as f32;
    let scaled_epsilon = scale
        .checked_scale(EPSILON_MM)
        .expect("source epsilon constant fits every supported coordinate scale");
    let mut object_volume: Option<Vec<Polygon>> = None;
    let mut internal_volume: Option<InternalVolume> = None;

    let mut filtered_shell = Vec::with_capacity(regularization.regularized_shell.len());
    for candidate in &regularization.regularized_shell {
        let area = candidate.area();
        let hidden_or_tiny = if area < f64::from(limits.small) {
            true
        } else if area < f64::from(limits.large) {
            let volume = ensure_object_volume(&mut object_volume, previous_lslices, next_lslices)?;
            // PrintObject.cpp:2982-2984 clips object_volume to the candidate's padded bbox.
            let clipped_volume = BoundingBox::from_expolygon(candidate)
                .map(|bbox| {
                    clip_clipper_polygons_with_subject_bbox(volume, bbox.inflated(scaled_epsilon))
                })
                .unwrap_or_default();
            difference_polygons_paths(&flatten_expolygon(candidate), &clipped_volume)
                .map_err(|_| range_error())?
                .is_empty()
        } else {
            false
        };

        let remove = if hidden_or_tiny {
            let internal_vol = ensure_internal_volume(&mut internal_volume, current, epsilon)?;
            should_remove_tiny_candidate(candidate, internal_vol, limits.minimum)?
        } else {
            false
        };
        if !remove {
            filtered_shell.push(candidate.clone());
        }
    }
    Ok(VerticalShellTinyFilter { filtered_shell })
}

struct InternalVolume {
    polygons: Vec<Polygon>,
    bboxes: Vec<Option<BoundingBox>>,
}

fn ensure_object_volume<'a>(
    slot: &'a mut Option<Vec<Polygon>>,
    previous_lslices: Option<&[ExPolygon]>,
    next_lslices: Option<&[ExPolygon]>,
) -> Result<&'a [Polygon], SliceError> {
    if slot.is_none() {
        let prev = previous_lslices.unwrap_or_default();
        let next = next_lslices.unwrap_or_default();
        let computed = if prev.is_empty() || next.is_empty() {
            Vec::new()
        } else {
            // PrintObject.cpp:2959 builds object_volume via to_polygons(intersection_ex_by_piece(...)).
            flatten_expolygons(
                &intersection_ex_polygons(prev, &flatten_expolygons(next))
                    .map_err(|_| range_error())?,
            )
        };
        *slot = Some(computed);
    }
    Ok(slot.as_deref().unwrap())
}

fn ensure_internal_volume<'a>(
    slot: &'a mut Option<InternalVolume>,
    current: &PreparedSurfaceTypeRecord,
    epsilon: f32,
) -> Result<&'a InternalVolume, SliceError> {
    if slot.is_none() {
        let internal = vertical_shell_trimming::trim::polygons_internal(current);
        let polygons = if internal.is_empty() {
            Vec::new()
        } else {
            let grown = offset_paths(&internal, epsilon, JoinType::Miter, DEFAULT_MITER_LIMIT)
                .map_err(|_| range_error())?;
            offset_paths(&grown, -epsilon, JoinType::Miter, DEFAULT_MITER_LIMIT)
                .map_err(|_| range_error())?
        };
        let bboxes = polygons.iter().map(BoundingBox::from_polygon).collect();
        *slot = Some(InternalVolume { polygons, bboxes });
    }
    Ok(slot.as_ref().unwrap())
}

fn should_remove_tiny_candidate(
    candidate: &ExPolygon,
    internal_vol: &InternalVolume,
    minimum: f32,
) -> Result<bool, SliceError> {
    if internal_vol.polygons.is_empty() {
        return Ok(true);
    }
    let expanded = offset_paths(
        &flatten_expolygon(candidate),
        minimum,
        JoinType::Miter,
        DEFAULT_MITER_LIMIT,
    )
    .map_err(|_| range_error())?;
    let Some(bbox) = BoundingBox::from_polygons(&expanded) else {
        return Ok(true);
    };
    // PrintObject.cpp:2989-2995 compares diff(nearby, expanded).size() >= nearby.size().
    let nearby: Vec<Polygon> = internal_vol
        .polygons
        .iter()
        .zip(&internal_vol.bboxes)
        .filter(|(_, poly_bbox)| {
            poly_bbox.is_some_and(|candidate_bbox| candidate_bbox.overlap(bbox))
        })
        .map(|(polygon, _)| polygon.clone())
        .collect();
    if nearby.is_empty() {
        return Ok(true);
    }
    Ok(difference_polygons_paths(&nearby, &expanded)
        .map_err(|_| range_error())?
        .len()
        >= nearby.len())
}

pub(super) fn flatten_expolygons(expolygons: &[ExPolygon]) -> Vec<Polygon> {
    let mut paths = Vec::new();
    for expolygon in expolygons {
        paths.extend(flatten_expolygon(expolygon));
    }
    paths
}

fn flatten_expolygon(expolygon: &ExPolygon) -> Vec<Polygon> {
    let mut paths = Vec::with_capacity(1 + expolygon.holes().len());
    paths.push(expolygon.contour().clone());
    paths.extend(expolygon.holes().iter().cloned());
    paths
}
