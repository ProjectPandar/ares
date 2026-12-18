mod slab;

use std::sync::OnceLock;

use crate::geometry::{Line, Point};

pub(super) use slab::AxisSlabs;
use slab::point_coordinate;

const DIRECT_SCAN_THRESHOLD: usize = 16;

pub(super) fn classify(
    lines: &[Line],
    (y_slabs, x_slabs): (&OnceLock<AxisSlabs>, &OnceLock<AxisSlabs>),
    point: Point,
) -> i32 {
    if lines.is_empty() {
        return 1;
    }
    let x_counts = ray_counts(lines, y_slabs, point, 0);
    match classify_counts(x_counts) {
        Some(classification) => classification,
        None => classify_counts(ray_counts(lines, x_slabs, point, 1)).unwrap_or(0),
    }
}

fn ray_counts(
    lines: &[Line],
    slabs_cell: &OnceLock<AxisSlabs>,
    point: Point,
    coordinate: usize,
) -> (i32, i32) {
    if lines.len() <= DIRECT_SCAN_THRESHOLD {
        let mut counts = (0, 0);
        for &line in lines {
            let child = leaf_counts(line, point, coordinate);
            if child.0 < 0 || child.1 < 0 {
                return (-1, -1);
            }
            counts.0 += child.0;
            counts.1 += child.1;
        }
        return counts;
    }
    let other_coordinate = (coordinate + 1) % 2;
    let slabs = slabs_cell.get_or_init(|| AxisSlabs::build(lines, other_coordinate));
    let bucket = slabs.bucket_i64(point_coordinate(point, other_coordinate));
    let mut counts = (0, 0);
    for &line_index in bucket {
        let child = leaf_counts(lines[line_index as usize], point, coordinate);
        if child.0 < 0 || child.1 < 0 {
            return (-1, -1);
        }
        counts.0 += child.0;
        counts.1 += child.1;
    }
    counts
}

fn leaf_counts(line: Line, point: Point, coordinate: usize) -> (i32, i32) {
    let other_coordinate = (coordinate + 1) % 2;
    let point_other = point_coordinate(point, other_coordinate);
    let line_a_other = point_coordinate(line.a, other_coordinate);
    let line_b_other = point_coordinate(line.b, other_coordinate);
    if point_other < line_a_other.min(line_b_other) || point_other >= line_a_other.max(line_b_other)
    {
        return (0, 0);
    }

    let point_coordinate_value = point_coordinate(point, coordinate);
    let line_a_coordinate = point_coordinate(line.a, coordinate);
    let line_b_coordinate = point_coordinate(line.b, coordinate);
    let line_max = line_a_coordinate.max(line_b_coordinate);
    let line_min = line_a_coordinate.min(line_b_coordinate);
    if point_coordinate_value > line_max {
        return (1, 0);
    }
    if point_coordinate_value < line_min {
        return (0, 1);
    }

    let distance_other = (line_b_other - line_a_other) as f64;
    let t = (point_other - line_a_other) as f64 / distance_other;
    let intersection =
        line_a_coordinate as f64 + t * (line_b_coordinate - line_a_coordinate) as f64;
    let origin = point_coordinate_value as f64;
    if origin > intersection {
        (1, 0)
    } else if origin < intersection {
        (0, 1)
    } else {
        (-1, -1)
    }
}

fn classify_counts(counts: (i32, i32)) -> Option<i32> {
    if counts.0 < 0 || counts.1 < 0 {
        Some(0)
    } else if counts.0 % 2 == 1 && counts.1 % 2 == 1 {
        Some(-1)
    } else if counts.0 % 2 == 0 && counts.1 % 2 == 0 {
        Some(1)
    } else {
        None
    }
}

/// `point_outside_closed_contours` on the unscaled point — upstream
/// passes the f64 `Vec` directly (`AABBTreeLines.hpp:241,325,342`).
/// The ray-count math runs in millimetres against `coord *
/// scale_factor` endpoints so sub-unit positions classify correctly.
pub(super) fn classify_mm(
    lines: &[Line],
    (y_slabs, x_slabs): (&OnceLock<AxisSlabs>, &OnceLock<AxisSlabs>),
    point: [f64; 2],
    scale: f64,
) -> i32 {
    if lines.is_empty() {
        return 1;
    }
    let x_counts = ray_counts_mm(lines, y_slabs, point, 0, scale);
    match classify_counts(x_counts) {
        Some(classification) => classification,
        None => classify_counts(ray_counts_mm(lines, x_slabs, point, 1, scale)).unwrap_or(0),
    }
}

fn ray_counts_mm(
    lines: &[Line],
    slabs_cell: &OnceLock<AxisSlabs>,
    point: [f64; 2],
    coordinate: usize,
    scale: f64,
) -> (i32, i32) {
    if lines.len() <= DIRECT_SCAN_THRESHOLD {
        return scan_all_mm(lines, point, coordinate, scale);
    }
    let other_coordinate = (coordinate + 1) % 2;
    let slabs = slabs_cell.get_or_init(|| AxisSlabs::build(lines, other_coordinate));
    let Some(bucket) = slabs.bucket_mm(point[other_coordinate], scale) else {
        return scan_all_mm(lines, point, coordinate, scale);
    };
    let mut counts = (0, 0);
    for &line_index in bucket {
        let child = leaf_counts_mm(lines[line_index as usize], point, coordinate, scale);
        if child.0 < 0 || child.1 < 0 {
            return (-1, -1);
        }
        counts.0 += child.0;
        counts.1 += child.1;
    }
    counts
}

fn scan_all_mm(lines: &[Line], point: [f64; 2], coordinate: usize, scale: f64) -> (i32, i32) {
    let mut counts = (0, 0);
    for &line in lines {
        let child = leaf_counts_mm(line, point, coordinate, scale);
        if child.0 < 0 || child.1 < 0 {
            return (-1, -1);
        }
        counts.0 += child.0;
        counts.1 += child.1;
    }
    counts
}

fn leaf_counts_mm(line: Line, point: [f64; 2], coordinate: usize, scale: f64) -> (i32, i32) {
    let other_coordinate = (coordinate + 1) % 2;
    let point_other = point[other_coordinate];
    let line_a_other = point_coordinate(line.a, other_coordinate) as f64 * scale;
    let line_b_other = point_coordinate(line.b, other_coordinate) as f64 * scale;
    if point_other < line_a_other.min(line_b_other) || point_other >= line_a_other.max(line_b_other)
    {
        return (0, 0);
    }

    let point_coordinate_value = point[coordinate];
    let line_a_coordinate = point_coordinate(line.a, coordinate) as f64 * scale;
    let line_b_coordinate = point_coordinate(line.b, coordinate) as f64 * scale;
    let line_max = line_a_coordinate.max(line_b_coordinate);
    let line_min = line_a_coordinate.min(line_b_coordinate);
    if point_coordinate_value > line_max {
        return (1, 0);
    }
    if point_coordinate_value < line_min {
        return (0, 1);
    }

    let t = (point_other - line_a_other) / (line_b_other - line_a_other);
    let intersection = line_a_coordinate + t * (line_b_coordinate - line_a_coordinate);
    if point_coordinate_value > intersection {
        (1, 0)
    } else if point_coordinate_value < intersection {
        (0, 1)
    } else {
        (-1, -1)
    }
}
