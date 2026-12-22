//! `ArrangeJob::prepare_belt_regions` (`ArrangeJob.cpp:176-235` at `40ecc66f7`): the fixed
//! belt-purge-prism strip and the brim strips reserved on every arranged plate.

use std::collections::BTreeSet;

use crate::arrangement::{ArrangeParams, ArrangePolygon, Point, Polygon, SCALING_FACTOR};
use crate::geometry::ExPolygon;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

/// `scaled<coord_t>(double)`: divided and truncated.
fn scaled(value: f64) -> i64 {
    (value / SCALING_FACTOR) as i64
}

pub(super) fn belt_region_items(
    selected: &[ArrangePolygon],
    unselected: &[ArrangePolygon],
    config: &DynamicPrintConfig,
    params: &ArrangeParams,
    num_plates: i32,
) -> Vec<ArrangePolygon> {
    if !params.is_belt || params.is_seq_print {
        return Vec::new();
    }
    let area = config.option("printable_area").points();
    let mut points = area.iter();
    let Some(first) = points.next() else {
        return Vec::new();
    };
    let (mut min, mut max) = ([first[0], first[1]], [first[0], first[1]]);
    for point in points {
        min = [min[0].min(point[0]), min[1].min(point[1])];
        max = [max[0].max(point[0]), max[1].max(point[1])];
    }
    let belt_is_y = params.belt_axis == 1;
    let mut regions: Vec<([f64; 2], [f64; 2])> = Vec::new();

    let filaments: BTreeSet<i32> = selected
        .iter()
        .chain(unselected)
        .filter(|item| !item.is_virt_object)
        .flat_map(|item| item.extrude_ids.iter().copied())
        .collect();
    if config.option("enable_belt_purge_tower").bool() && filaments.len() > 1 {
        // The prism is at least one millimetre per island plus the gaps between them.
        let islands = filaments.len() as f64 - 1.0;
        let width = config
            .option("belt_purge_tower_width")
            .float()
            .max(2.0 * islands - 1.0)
            + 1.0;
        let strip = if belt_is_y {
            ([min[0].max(max[0] - width), min[1]], [max[0], max[1]])
        } else {
            ([min[0], min[1].max(max[1] - width)], [max[0], max[1]])
        };
        regions.push(strip);
    }

    // Virtual items are inflated by the one millimetre exclusion gap already.
    let brim = if config.option("brim_type").key() == "no_brim" {
        0.0
    } else {
        config.option("brim_width").float()
            + config.option("brim_object_gap").float()
            + config.option("extra_brim_width").float()
            - 1.0
    };
    if brim > 0.0 {
        regions.push((min, [min[0] + brim, max[1]]));
        regions.push(([max[0] - brim, min[1]], max));
        regions.push((min, [max[0], min[1] + brim]));
        regions.push(([min[0], max[1] - brim], max));
    }

    let mut items = Vec::new();
    for plate in 0..num_plates {
        for (index, &(lo, hi)) in regions.iter().enumerate() {
            let (min, max) = (
                Point::new(scaled(lo[0]), scaled(lo[1])),
                Point::new(scaled(hi[0]), scaled(hi[1])),
            );
            let contour = Polygon::new(vec![
                min,
                Point::new(max.x(), min.y()),
                max,
                Point::new(min.x(), max.y()),
            ]);
            items.push(ArrangePolygon {
                poly: ExPolygon::new(contour, Vec::new()),
                is_virt_object: true,
                bed_idx: plate,
                height: 1.0,
                name: format!("BeltRegion{index}"),
                ..ArrangePolygon::default()
            });
        }
    }
    items
}
