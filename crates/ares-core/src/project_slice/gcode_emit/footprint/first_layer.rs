//! Plate-frame bounds (`Print::first_layer_islands`, `GCode.cpp:2930-2939`).

use super::FirstLayerBounds;
use crate::{
    SliceError,
    geometry::{BoundingBox, CoordinateScale, Point},
    project::effective_config::usage::has_brim,
    project_slice::{
        gcode_emit::{
            brim::{BrimPlan, outline},
            layers::Schedule,
            skirt::SkirtPlan,
        },
        perimeters::classic::traversal::PreparedPostClassicTraversal,
    },
};

pub(in crate::project_slice::gcode_emit) struct ObjectFootprint {
    pub bounds: [f64; 4],
    pub area: f32,
    pub layer_height: f32,
}

/// `Print.cpp:3197–3221`, `Brim.cpp:963–984`: merge the first layer's
/// slice boxes in plate coordinates. The default uses only the first
/// copy (`Print.cpp:3205-3211`); when the brim-defined gate holds
/// (`Print.hpp:419-424` on a flat plate), also merge per copy the front
/// support layer's spacing coverage and the brim plan's covered bounds.
/// Under the EFC outline gate (`Brim.cpp:96-102,152-158,963-984`) the
/// slice boxes come from the closed post-EFC bottom regions; the raw
/// first slice still supplies `area` (`Print.cpp:3212-3214`). Without
/// the gate only the first copy's slice boxes — plus any belt-brim apron
/// areas merged above — form the bounds (`Print.cpp:3205-3218`).
pub(in crate::project_slice::gcode_emit) fn export_object_footprint(
    traversal: &PreparedPostClassicTraversal,
    schedule: &Schedule,
    brim: Option<&BrimPlan>,
    support_spacing: &[Point],
    index: usize,
) -> Result<Option<ObjectFootprint>, SliceError> {
    let prepared = &traversal.objects[index];
    let copies = schedule.instances[index].as_slice();
    if copies.is_empty() {
        return Ok(None);
    }
    let object = &prepared
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let (post_regions, lslices) = object.object.as_parts();
    let (plan, _, _) = post_regions.as_parts();
    let layer_height = plan
        .layers
        .first()
        .map(|layer| layer.height as f32)
        .or_else(|| {
            prepared
                .records
                .iter()
                .flatten()
                .next()
                .map(|record| record.layer_height as f32)
        });
    let Some(layer_height) = layer_height else {
        return Ok(None);
    };
    let first_slice = lslices.first().map(Vec::as_slice).unwrap_or(&[]);
    let (plate_x, plate_y) = traversal.project.plate_origin();
    let scale = traversal.scale;
    // `Brim.cpp:941-943`: belt printers record no defined box.
    let flat_plate = !traversal
        .resolved
        .views
        .full
        .printer
        .remaining
        .belt_printer
        .0;
    let options = &traversal.print_object_config(index).0.object;
    let has_brim = flat_plate
        && has_brim(
            options,
            traversal.project.objects()[object.identity().0].has_brim_points(),
        );
    // `Brim.cpp:96-102,152-158,963-984`: under the EFC outline gate the
    // plate box consumes the closed post-EFC bottom regions.
    let efc_bottom = if has_brim && outline::efc_enabled(options) {
        Some(outline::bottom_regions(&object.object, scale)?)
    } else {
        None
    };
    let outline_slices = efc_bottom.as_deref().unwrap_or(first_slice);
    // `PrintInstance::shift_without_plate_offset` (`Print.cpp:3206`) moves the scaled box.
    let origin = Point::new(
        scale.scaled_delta(plate_x) as i64,
        scale.scaled_delta(plate_y) as i64,
    );
    let plate_shift = |shift: Point| Point::new(shift.x() - origin.x(), shift.y() - origin.y());
    let in_plate =
        |value: f64, origin: i64| scale.unscale((value / scale.factor()).round() as i64 - origin);
    let mut bounds = None;
    let slice_copies = if has_brim { copies.len() } else { 1 };
    for copy in copies.iter().take(slice_copies) {
        for polygon in outline_slices {
            include_points(
                polygon.contour().points(),
                plate_shift(copy.shift),
                scale,
                &mut bounds,
            );
        }
    }
    if has_brim {
        // `Brim.cpp:970-976`: front support layer coverage per copy.
        for copy in copies {
            include_points(support_spacing, plate_shift(copy.shift), scale, &mut bounds);
        }
    }
    if let Some(Some(belt)) = schedule.belt_brim.get(index) {
        if copies.len() > 1 {
            return Ok(None);
        }
        for area in belt
            .by_layer
            .iter()
            .chain(&belt.prologue)
            .flat_map(|band| &band.areas)
        {
            include_points(
                area.contour().points(),
                plate_shift(copies[0].shift),
                scale,
                &mut bounds,
            );
        }
    }
    if has_brim {
        include_bounds(
            brim.and_then(|brim| brim.covered_bounds(scale))
                .map(|(x0, y0, x1, y1)| {
                    (
                        in_plate(x0, origin.x()),
                        in_plate(y0, origin.y()),
                        in_plate(x1, origin.x()),
                        in_plate(y1, origin.y()),
                    )
                }),
            &mut bounds,
        );
    }
    let bounds = bounds.map_or([0.0; 4], |(x0, y0, x1, y1)| [x0, y0, x1, y1]);
    let scaled_area = first_slice.iter().fold(0_f32, |area, polygon| {
        (f64::from(area) + polygon.area()) as f32
    });
    Ok(Some(ObjectFootprint {
        bounds,
        area: (f64::from(scaled_area) * scale.factor().powi(2)) as f32,
        layer_height,
    }))
}

pub(in crate::project_slice::gcode_emit) fn first_layer_bounds(
    traversal: &PreparedPostClassicTraversal,
    skirt: Option<&SkirtPlan>,
    brim: &[Option<BrimPlan>],
    tower_corners: &[Point],
    islands: &[Point],
) -> Option<FirstLayerBounds> {
    let scale = traversal.scale;
    let mut bounds = None;
    include_points(islands, Point::new(0, 0), scale, &mut bounds);
    if let Some(skirt) = skirt {
        include_bounds(skirt.covered_bounds(scale), &mut bounds);
    }
    for brim in brim.iter().flatten() {
        let (x, y) = brim.occupied_origin();
        include_bounds(
            brim.covered_bounds(scale)
                .map(|(min_x, min_y, max_x, max_y)| (min_x + x, min_y + y, max_x + x, max_y + y)),
            &mut bounds,
        );
    }
    for point in tower_corners {
        let x = scale.unscale(point.x());
        let y = scale.unscale(point.y());
        include_bounds(Some((x, y, x, y)), &mut bounds);
    }
    bounds.map(|(min_x, min_y, max_x, max_y)| (min_x, min_y, max_x - min_x, max_y - min_y))
}

/// Print.cpp:3154–3164: prefer printed brim/skirt outlines, otherwise islands;
/// append the tower only after deciding whether object contours are needed.
pub(in crate::project_slice::gcode_emit) fn first_layer_convex_hull(
    traversal: &PreparedPostClassicTraversal,
    skirt: Option<&SkirtPlan>,
    brim: &[Option<BrimPlan>],
    tower_corners: &[Point],
    islands: &[Point],
) -> Vec<Point> {
    let mut points = Vec::new();
    for brim in brim.iter().flatten() {
        let (x, y) = brim.occupied_origin();
        let shift = Point::new(
            (x / traversal.scale.factor()).round() as i64,
            (y / traversal.scale.factor()).round() as i64,
        );
        points.extend(
            brim.covered_hull()
                .iter()
                .map(|p| Point::new(p.x() + shift.x(), p.y() + shift.y())),
        );
    }
    if let Some(skirt) = skirt {
        points.extend(skirt.covered_points());
    }
    if points.is_empty() {
        points.extend_from_slice(islands);
    }
    points.extend_from_slice(tower_corners);
    super::convex_hull(&points)
}

/// `GCode.cpp:3994–4000` merges the unscaled PrintObject boxes, not the print
/// hull; `Print.cpp:3197–3238` includes belt-brim layer and prologue areas.
pub(in crate::project_slice::gcode_emit) fn first_layer_object_center(
    traversal: &PreparedPostClassicTraversal,
    schedule: &Schedule,
    brim_areas: &[Option<BoundingBox>],
    support_spacing: &[Vec<Point>],
) -> Option<[f64; 2]> {
    let scale = traversal.scale;
    let (plate_x, plate_y) = traversal.project.plate_origin();
    let plate_shift = Point::new(
        -scale.scaled_delta(plate_x) as i64,
        -scale.scaled_delta(plate_y) as i64,
    );
    let flat_plate = !traversal
        .resolved
        .views
        .full
        .printer
        .remaining
        .belt_printer
        .0;
    let mut bounds = None;
    for (index, (prepared, copies)) in traversal
        .objects
        .iter()
        .zip(&schedule.instances)
        .enumerate()
    {
        let object = &prepared
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .object;
        let mut local = object
            .as_parts()
            .1
            .first()
            .and_then(|layer| BoundingBox::from_expolygons(layer));
        if let Some(Some(belt)) = schedule.belt_brim.get(index) {
            let points = belt
                .by_layer
                .iter()
                .chain(&belt.prologue)
                .flat_map(|band| &band.areas)
                .flat_map(|area| area.contour().points().iter().copied());
            if let Some(bbox) = BoundingBox::from_points(points) {
                let merged = local.get_or_insert(bbox);
                merged.merge_point(bbox.min());
                merged.merge_point(bbox.max());
            }
        }
        // Print.cpp:3197–3221, Brim.cpp:963–984: the default uses only the
        // first copy; the defined flat-brim box uses all copies and support.
        let has_brim = flat_plate
            && has_brim(
                &traversal.print_object_config(index).0.object,
                traversal.project.objects()[prepared
                    .predecessor
                    .predecessor
                    .predecessor
                    .predecessor
                    .object
                    .identity()
                    .0]
                    .has_brim_points(),
            );
        if has_brim {
            for &point in &support_spacing[index] {
                match &mut local {
                    Some(bounds) => bounds.merge_point(point),
                    None => local = BoundingBox::from_points(std::iter::once(point)),
                }
            }
        }
        if !has_brim && local.is_none() {
            continue;
        }
        let count = if has_brim { copies.len() } else { 1 };
        let points = copies.iter().take(count).flat_map(|copy| {
            local.into_iter().flat_map(|local| {
                [local.min(), local.max()]
                    .map(|point| Point::new(point.x() + copy.shift.x(), point.y() + copy.shift.y()))
            })
        });
        let brim = brim_areas[index].filter(|_| has_brim);
        if let Some(bbox) = BoundingBox::from_points(
            points.chain(brim.into_iter().flat_map(|area| [area.min(), area.max()])),
        ) {
            include_points(&[bbox.min(), bbox.max()], plate_shift, scale, &mut bounds);
        }
    }
    bounds.map(|(min_x, min_y, max_x, max_y)| [(min_x + max_x) / 2.0, (min_y + max_y) / 2.0])
}

fn include_bounds(additional: Option<FirstLayerBounds>, bounds: &mut Option<FirstLayerBounds>) {
    let Some((min_x, min_y, max_x, max_y)) = additional else {
        return;
    };
    *bounds = Some(match *bounds {
        Some((old_min_x, old_min_y, old_max_x, old_max_y)) => (
            old_min_x.min(min_x),
            old_min_y.min(min_y),
            old_max_x.max(max_x),
            old_max_y.max(max_y),
        ),
        None => (min_x, min_y, max_x, max_y),
    });
}

fn include_points(
    points: &[Point],
    shift: Point,
    scale: CoordinateScale,
    bounds: &mut Option<FirstLayerBounds>,
) {
    for point in points {
        let x = scale.unscale(point.x() + shift.x());
        let y = scale.unscale(point.y() + shift.y());
        *bounds = Some(match *bounds {
            Some((min_x, min_y, max_x, max_y)) => {
                (min_x.min(x), min_y.min(y), max_x.max(x), max_y.max(y))
            }
            None => (x, y, x, y),
        });
    }
}
