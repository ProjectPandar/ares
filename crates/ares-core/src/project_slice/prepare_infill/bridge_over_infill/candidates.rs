use crate::{
    CancelToken, ProcessInternalBridgeFilter, SliceError,
    geometry::{
        ClipperError, Coord, CoordinateScale, ExPolygon, JoinType, Polygon,
        difference_polygons_paths, intersection_polygons_paths, offset_paths,
    },
    parallel::par_range_map_ordered_try,
    project_slice::region_slices::{RegionSurface, RegionSurfaceKind},
};

use super::types::{BridgeCandidateObject, CandidateSource, CandidateSurface};

mod aabb;
use aabb::{
    Aabb, ZoneSet, aabb_overlaps, append_clipped_expolygon, collect_local_unsupported,
    collect_zone_sets, inflate_aabb, polygon_aabb, select_clip_zones, union_aabb,
};

const MITER_LIMIT: f64 = 3.0;
const UNSCALED_EPSILON: f64 = 1.0e-4;

pub(super) struct CandidateLayer<'a> {
    pub(super) lower_layer_index: Option<usize>,
    pub(super) solid_infill_spacing: Coord,
    pub(super) regions: Vec<CandidateRegion<'a>>,
}

pub(super) struct CandidateRegion<'a> {
    pub(super) region_index: usize,
    pub(super) fill_expolygons: &'a [ExPolygon],
    pub(super) fill_surfaces: &'a [RegionSurface],
    pub(super) sparse_infill_density_percent: f64,
}

pub(super) fn gather_candidates(
    layers: &[Option<CandidateLayer<'_>>],
    has_lightning_infill: bool,
    filter: ProcessInternalBridgeFilter,
    scale: CoordinateScale,
    cancel: &CancelToken,
) -> Result<BridgeCandidateObject, SliceError> {
    let candidates = par_range_map_ordered_try(layers.len(), cancel, |layer_index| {
        let Some(layer) = &layers[layer_index] else {
            return Ok(Vec::new());
        };
        let Some(lower_layer_index) = layer.lower_layer_index else {
            return Ok(Vec::new());
        };
        let lower = layers[lower_layer_index].as_ref();
        gather_layer(layer_index, layer, lower, filter, scale).map_err(|_| {
            SliceError::InvalidInput(
                "internal-bridge candidate coordinate is outside the supported Clipper range"
                    .to_owned(),
            )
        })
    })?;
    let surfaces_by_layer = candidates
        .into_iter()
        .enumerate()
        .filter(|(_, candidates)| !candidates.is_empty())
        .collect();
    Ok(BridgeCandidateObject {
        has_lightning_infill,
        surfaces_by_layer,
        lightning_expanded_surfaces: std::collections::BTreeMap::new(),
        lightning_generator: None,
        adaptive_infill_fields: Default::default(),
    })
}

fn gather_layer(
    layer_index: usize,
    current: &CandidateLayer<'_>,
    lower: Option<&CandidateLayer<'_>>,
    filter: ProcessInternalBridgeFilter,
    scale: CoordinateScale,
) -> Result<Vec<CandidateSurface>, ClipperError> {
    let mut solid_boxes = Vec::new();
    for region in &current.regions {
        for surface in region.fill_surfaces {
            let (kind, expolygon, ..) = surface.as_parts();
            if kind == RegionSurfaceKind::InternalSolid
                && let Some(bounds) = polygon_aabb(expolygon.contour())
            {
                solid_boxes.push(bounds);
            }
        }
    }
    if solid_boxes.is_empty() {
        return Ok(Vec::new());
    }

    let spacing = current.solid_infill_spacing as f64;
    let scaled_epsilon_f64 = scale.scaled_delta(UNSCALED_EPSILON);
    let scaled_epsilon = scaled_epsilon_f64 as f32;
    let multiplier = match filter {
        ProcessInternalBridgeFilter::Disabled => 3.0,
        ProcessInternalBridgeFilter::Limited | ProcessInternalBridgeFilter::NoFilter => 1.0,
    };
    let margin = ((3.5 * (1.0 + multiplier) + 2.0) * spacing).ceil() as i64
        + (scaled_epsilon_f64.ceil() as i64).saturating_mul(4)
        + 32;
    let padded_boxes: Vec<Aabb> = solid_boxes
        .iter()
        .map(|&bounds| inflate_aabb(bounds, margin))
        .collect();
    let overall_padded = padded_boxes
        .iter()
        .copied()
        .reduce(union_aabb)
        .expect("solid_boxes is nonempty");
    let zones = select_clip_zones(padded_boxes, overall_padded);
    let build_zone = |zone: Aabb| -> Result<Option<ZoneSet>, ClipperError> {
        let unsupported =
            compute_zone_unsupported(lower, zone, scaled_epsilon, spacing, multiplier)?;
        if unsupported.is_empty() {
            return Ok(None);
        }
        let boxes: Vec<Aabb> = unsupported
            .iter()
            .map(|polygon| polygon_aabb(polygon).unwrap_or([0, 0, -1, -1]))
            .collect();
        let overall = boxes
            .iter()
            .copied()
            .reduce(union_aabb)
            .expect("unsupported is nonempty");
        Ok(Some(ZoneSet {
            zone,
            unsupported,
            boxes,
            overall,
        }))
    };
    let zone_sets = collect_zone_sets(zones, build_zone)?;
    if zone_sets.is_empty() {
        return Ok(empty_unsupported_candidates(layer_index, current, filter));
    }

    let mut candidates = Vec::new();
    let mut local_unsupported = Vec::new();
    for (region_index, surface_index, surface) in current.regions.iter().flat_map(|region| {
        region
            .fill_surfaces
            .iter()
            .enumerate()
            .map(move |(index, surface)| (region.region_index, index, surface))
    }) {
        let (kind, expolygon, ..) = surface.as_parts();
        if kind != RegionSurfaceKind::InternalSolid {
            continue;
        }
        let Some(src_box) = polygon_aabb(expolygon.contour()) else {
            continue;
        };
        local_unsupported.clear();
        if let Some(set) = zone_sets
            .iter()
            .find(|set| aabb_overlaps(src_box, set.zone))
        {
            collect_local_unsupported(
                &mut local_unsupported,
                src_box,
                set.overall,
                &set.unsupported,
                &set.boxes,
            );
        }
        if local_unsupported.is_empty() {
            if filter == ProcessInternalBridgeFilter::NoFilter {
                candidates.push(CandidateSurface {
                    source: CandidateSource {
                        layer_index,
                        region_index,
                        surface_index,
                    },
                    new_polygons: Vec::new(),
                    bridge_angle: 0.0,
                });
            }
            continue;
        }
        let source = expolygon_paths(expolygon);
        let surface_unsupported = intersection_polygons_paths(&source, &local_unsupported)?;
        let new_polygons = match filter {
            ProcessInternalBridgeFilter::NoFilter => {
                if surface_unsupported.is_empty() {
                    Vec::new()
                } else {
                    offset_paths(
                        &surface_unsupported,
                        (4.0 * spacing) as f32,
                        JoinType::Miter,
                        MITER_LIMIT,
                    )?
                }
            }
            ProcessInternalBridgeFilter::Disabled | ProcessInternalBridgeFilter::Limited => {
                let unsupported_area = polygons_area(&surface_unsupported);
                let partially_supported =
                    unsupported_area < polygons_area(&source) - UNSCALED_EPSILON;
                if surface_unsupported.is_empty()
                    || (partially_supported && unsupported_area <= 9.0 * spacing * spacing)
                {
                    continue;
                }
                filtered_candidate(&source, &surface_unsupported, spacing, scale)?
            }
        };
        candidates.push(CandidateSurface {
            source: CandidateSource {
                layer_index,
                region_index,
                surface_index,
            },
            new_polygons,
            bridge_angle: 0.0,
        });
    }
    Ok(candidates)
}

fn compute_zone_unsupported(
    lower: Option<&CandidateLayer<'_>>,
    zone: Aabb,
    scaled_epsilon: f32,
    spacing: f64,
    multiplier: f64,
) -> Result<Vec<Polygon>, ClipperError> {
    let spacing_f32 = spacing as f32;
    let mut unsupported_raw = Vec::new();
    for expolygon in lower
        .into_iter()
        .flat_map(|lower| &lower.regions)
        .flat_map(|region| region.fill_expolygons)
    {
        append_clipped_expolygon(&mut unsupported_raw, expolygon, zone);
    }
    if unsupported_raw.is_empty() {
        return Ok(Vec::new());
    }
    let mut lower_solids_raw = Vec::new();
    for surface in lower
        .into_iter()
        .flat_map(|lower| &lower.regions)
        .flat_map(|region| {
            let dense_sparse = region.sparse_infill_density_percent == 100.0;
            region
                .fill_surfaces
                .iter()
                .filter(move |s| dense_sparse || s.as_parts().0 != RegionSurfaceKind::Internal)
        })
    {
        append_clipped_expolygon(&mut lower_solids_raw, surface.as_parts().1, zone);
    }
    let build_unsupported = || -> Result<Vec<Polygon>, ClipperError> {
        let closed = close_paths(&unsupported_raw, scaled_epsilon)?;
        offset_paths(
            &closed,
            (-multiplier * spacing) as f32,
            JoinType::Miter,
            MITER_LIMIT,
        )
    };
    let build_solids = || -> Result<Vec<Polygon>, ClipperError> {
        if lower_solids_raw.is_empty() {
            return Ok(Vec::new());
        }
        let shrunk = offset_paths(
            &lower_solids_raw,
            -spacing_f32,
            JoinType::Miter,
            MITER_LIMIT,
        )?;
        offset_paths(
            &shrunk,
            ((1.0 + multiplier) * spacing) as f32,
            JoinType::Miter,
            MITER_LIMIT,
        )
    };
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    let (unsup_res, solids_res) = rayon::join(build_unsupported, build_solids);
    #[cfg(not(all(feature = "parallel", not(target_arch = "wasm32"))))]
    let (unsup_res, solids_res) = (build_unsupported(), build_solids());
    let unsupported = unsup_res?;
    if unsupported.is_empty() {
        return Ok(Vec::new());
    }
    let lower_solids = solids_res?;
    difference_polygons_paths(&unsupported, &lower_solids)
}

fn empty_unsupported_candidates(
    layer_index: usize,
    current: &CandidateLayer<'_>,
    filter: ProcessInternalBridgeFilter,
) -> Vec<CandidateSurface> {
    if filter != ProcessInternalBridgeFilter::NoFilter {
        return Vec::new();
    }
    current
        .regions
        .iter()
        .flat_map(|region| {
            region
                .fill_surfaces
                .iter()
                .enumerate()
                .filter_map(move |(surface_index, surface)| {
                    (surface.as_parts().0 == RegionSurfaceKind::InternalSolid).then_some(
                        CandidateSurface {
                            source: CandidateSource {
                                layer_index,
                                region_index: region.region_index,
                                surface_index,
                            },
                            new_polygons: Vec::new(),
                            bridge_angle: 0.0,
                        },
                    )
                })
        })
        .collect()
}

fn filtered_candidate(
    source: &[Polygon],
    unsupported: &[Polygon],
    spacing: f64,
    scale: CoordinateScale,
) -> Result<Vec<Polygon>, ClipperError> {
    let spacing_f32 = spacing as f32;
    let scaled_epsilon = scale
        .checked_scale(UNSCALED_EPSILON)
        .expect("the fixed slicer epsilon fits every coordinate scale")
        as f32;
    let expanded = offset_paths(
        unsupported,
        (4.0 * spacing) as f32,
        JoinType::Miter,
        MITER_LIMIT,
    )?;
    let mut worth_bridging = intersection_polygons_paths(source, &expanded)?;
    let worth_expanded = offset_paths(&worth_bridging, spacing_f32, JoinType::Miter, MITER_LIMIT)?;
    let leftovers = difference_polygons_paths(source, &worth_expanded)?;
    let maximum_leftover_area = spacing
        * scale
            .checked_scale(12.0)
            .expect("the fixed 12 mm threshold fits every coordinate scale") as f64;
    let minimum_leftover_area = spacing * spacing;
    worth_bridging.extend(leftovers.into_iter().filter(|polygon| {
        let area = polygon.area();
        area < maximum_leftover_area && area > minimum_leftover_area
    }));
    let closed = close_paths(&worth_bridging, scaled_epsilon)?;
    intersection_polygons_paths(&closed, source)
}

fn close_paths(paths: &[Polygon], delta: f32) -> Result<Vec<Polygon>, ClipperError> {
    let expanded = offset_paths(paths, delta, JoinType::Miter, MITER_LIMIT)?;
    offset_paths(&expanded, -delta, JoinType::Miter, MITER_LIMIT)
}

fn expolygon_paths(expolygon: &ExPolygon) -> Vec<Polygon> {
    std::iter::once(expolygon.contour().clone())
        .chain(expolygon.holes().iter().cloned())
        .collect()
}

fn polygons_area(polygons: &[Polygon]) -> f64 {
    polygons.iter().map(Polygon::area).sum()
}
