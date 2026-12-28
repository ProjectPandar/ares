mod pattern;
mod transform;

pub(crate) use transform::line_spacing;

use super::{
    connect::{FillConnectionParams, connect_infill},
    corner_smoothing, multiline_offset,
};
use crate::geometry::{
    ClipperError, CoordinateScale, ExPolygon, JoinType, Point, Polyline,
    intersection_open_polylines, offset_expolygon,
};
use transform::{rotate_expolygon, rotate_polylines, translate_expolygon, translate_polylines};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CrossHatchFillParams {
    pub(crate) z: f64,
    pub(crate) spacing: f64,
    pub(crate) overlap: f64,
    pub(crate) angle: f32,
    pub(crate) density: f32,
    pub(crate) multiline: i32,
    pub(crate) smooth_factor: f64,
    pub(crate) resolution: f64,
    pub(crate) anchor_length: f32,
    pub(crate) anchor_length_max: f32,
    pub(crate) dont_sort: bool,
}

pub(crate) fn fill_surface(
    surface: &ExPolygon,
    params: CrossHatchFillParams,
    shift: Point,
    scale: CoordinateScale,
) -> Result<Vec<Polyline>, ClipperError> {
    // FillBase.hpp:52 / FillBase.cpp:1820-1828 admits small anchor maxima:
    // the shared connector chains these paths instead of connecting boundaries.

    let offset_delta = ((params.overlap - 0.5 * params.spacing) / scale.factor()) as f32;
    let components = offset_expolygon(surface, offset_delta, JoinType::Miter, 3.0)?;
    // FillBase.cpp:131–148 shifts the offset polygons before Cross Hatch rotates them.
    let shift_origin = shift != Point::new(0, 0);
    let inverse_shift = Point::new(
        shift
            .x()
            .checked_neg()
            .ok_or(ClipperError::CoordinateOutOfRange)?,
        shift
            .y()
            .checked_neg()
            .ok_or(ClipperError::CoordinateOutOfRange)?,
    );
    let mut result = Vec::new();
    for component in components {
        let component = if shift_origin {
            translate_expolygon(component, inverse_shift)?
        } else {
            component
        };
        let mut component_paths = fill_component(component, params, scale)?;
        result.append(&mut component_paths);
    }
    if shift_origin {
        translate_polylines(&mut result, shift)?;
    }
    Ok(result)
}

fn fill_component(
    component: ExPolygon,
    params: CrossHatchFillParams,
    scale: CoordinateScale,
) -> Result<Vec<Polyline>, ClipperError> {
    let rotate = f64::from(params.angle.abs()) >= 1e-4_f64;
    let component = if rotate {
        rotate_expolygon(component, f64::from(-params.angle))?
    } else {
        component
    };

    let (bbox_min, width, height) = transform::aligned_contour_bounds(
        component.contour(),
        params.spacing,
        params.density,
        params.multiline,
        scale,
    )?;
    let mut polylines = pattern::generate_infill_layers(
        params.z / scale.factor(),
        pattern::repeat_ratio(params.density),
        line_spacing(params.spacing, params.density, params.multiline, scale),
        width,
        height,
    )?;
    translate_polylines(&mut polylines, bbox_min)?;
    // FillCrossHatch.cpp:213–220 rounds transition corners before multiline expansion.
    if corner_smoothing::sanitize_factor(params.smooth_factor) > 0.0 {
        let tolerance =
            corner_smoothing::corner_smoothing_tolerance(params.resolution) / scale.factor();
        for line in &mut polylines {
            corner_smoothing::smooth(line, params.smooth_factor, tolerance);
        }
    }
    let polylines = multiline_offset::apply(polylines, params.multiline, params.spacing, scale)?;

    let (contour, holes) = component.into_parts();
    let mut clip = Vec::with_capacity(holes.len() + 1);
    clip.push(contour);
    clip.extend(holes);
    let mut polylines = intersection_open_polylines(&polylines, &clip)?;
    polylines = crate::fill::join_close_ends::join_cut_outlines(polylines, params.multiline, scale);
    let minimum_length = (0.8 * params.spacing) / scale.factor();
    polylines.retain(|polyline| polyline.length() >= minimum_length);
    if polylines.is_empty() {
        return Ok(Vec::new());
    }
    let mut clip = clip.into_iter();
    let component = ExPolygon::new(
        clip.next().expect("trusted CrossHatch contour is present"),
        clip.collect(),
    );

    let mut connected = connect_infill(
        polylines,
        &component,
        params.spacing,
        FillConnectionParams {
            anchor_length: params.anchor_length,
            anchor_length_max: params.anchor_length_max,
            multiline: params.multiline,
            dont_sort: params.dont_sort,
        },
        scale,
    )?;
    if rotate {
        rotate_polylines(&mut connected, f64::from(params.angle))?;
    }
    Ok(connected)
}
