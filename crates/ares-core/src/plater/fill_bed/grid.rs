//! The >100-item fill-bed path: `Plater::get_empty_cells` (`Plater.cpp:22537-22577`) and the
//! grid branch of `FillBedJob::process` (`FillBedJob.cpp:284-341`).

use crate::SliceError;
use crate::arrangement::{
    ArrangePolygon, SCALING_FACTOR, UNARRANGED, bed_exclusion_applies, has_bed_exclusion_regions,
};
use crate::geometry::{BoundingBox, Point};
use crate::plater::PlaterSession;

#[derive(Clone, Copy)]
struct FloatBox {
    min: [f64; 2],
    max: [f64; 2],
}

impl FloatBox {
    fn translate(self, offset: [f64; 2]) -> Self {
        Self {
            min: [self.min[0] + offset[0], self.min[1] + offset[1]],
            max: [self.max[0] + offset[0], self.max[1] + offset[1]],
        }
    }

    fn overlap(self, other: Self) -> bool {
        !(self.max[0] < other.min[0]
            || self.min[0] > other.max[0]
            || self.max[1] < other.min[1]
            || self.min[1] > other.max[1])
    }
}

fn box_of(ap: &ArrangePolygon) -> Option<FloatBox> {
    let poly = ap.transformed_poly();
    let mut bounds = BoundingBox::from_expolygon(&poly)?;
    bounds.offset(ap.inflation.max(0));
    let min = bounds.min();
    let max = bounds.max();
    Some(FloatBox {
        min: [
            min.x() as f64 * SCALING_FACTOR,
            min.y() as f64 * SCALING_FACTOR,
        ],
        max: [
            max.x() as f64 * SCALING_FACTOR,
            max.y() as f64 * SCALING_FACTOR,
        ],
    })
}

fn scaled(value: f64) -> i64 {
    (value / SCALING_FACTOR) as i64
}

fn open_cell(x: f64, y: f64, half: [f64; 2], excludes: &[FloatBox]) -> Option<Point> {
    let cell = FloatBox {
        min: [x - half[0], y - half[1]],
        max: [x + half[0], y + half[1]],
    };
    (!excludes.iter().any(|exclude| exclude.overlap(cell)))
        .then(|| Point::new(scaled(x), scaled(y)))
}

fn empty_cells(min: [f64; 2], max: [f64; 2], step: [f64; 2], excludes: &[FloatBox]) -> Vec<Point> {
    if step[0] <= 0.0 || step[1] <= 0.0 {
        return Vec::new();
    }
    let half = [step[0] / 2.0, step[1] / 2.0];
    let mut cells = Vec::new();
    let mut x = half[0] + min[0];
    while x < max[0] - half[0] {
        let mut y = half[1] + min[1];
        while y < max[1] - half[1] {
            if let Some(center) = open_cell(x, y, half, excludes) {
                cells.push(center);
            }
            y += step[1];
        }
        x += step[0];
    }
    cells
}

/// Places the priority-0 candidates in the empty grid cells of the current plate.
pub(super) fn place(
    session: &PlaterSession,
    selected: &mut [ArrangePolygon],
    fixed: &[ArrangePolygon],
) -> Result<(), SliceError> {
    let mut occupied = Vec::new();
    for item in fixed {
        if item.bed_idx != 0 || item.is_extrusion_cali_object {
            continue;
        }
        if item.is_bed_exclusion
            && !selected
                .iter()
                .any(|candidate| bed_exclusion_applies(candidate, item))
        {
            continue;
        }
        if let Some(bounds) = box_of(item) {
            occupied.push(bounds);
        }
    }
    let origin = session.plates.plate_origin(session.current_plate);
    for item in selected.iter() {
        if item.priority == 0 || item.bed_idx != 0 {
            continue;
        }
        if let Some(bounds) = box_of(item) {
            occupied.push(bounds.translate([-origin[0], -origin[1]]));
        }
    }
    let Some(front) = selected.first() else {
        return Ok(());
    };
    let Some(front_box) = BoundingBox::from_polygon(front.poly.contour()) else {
        return Ok(());
    };
    let size = front_box.size();
    let step = [
        size[0] * SCALING_FACTOR + front.brim_width,
        size[1] * SCALING_FACTOR + front.brim_width,
    ];
    let conditional = has_bed_exclusion_regions(fixed);
    let printer = &session.project.settings().printer.remaining;
    let build = session.plates.shared_build_volume(
        session.current_plate,
        &printer.extruder_printable_area.0,
        &printer.printable_area.0,
    );
    let mut excludes = Vec::new();
    if !conditional {
        for corners in printer.bed_exclude_area.0.as_chunks::<4>().0 {
            let (mut min, mut max) = ([f64::MAX; 2], [f64::MIN; 2]);
            for point in corners {
                let x = point.x + origin[0];
                let y = point.y + origin[1];
                min = [min[0].min(x), min[1].min(y)];
                max = [max[0].max(x), max[1].max(y)];
            }
            excludes.push(FloatBox { min, max });
        }
    }
    for boxed in &occupied {
        excludes.push(boxed.translate(origin));
    }
    let cells = empty_cells(
        [build.0[0], build.0[1]],
        [build.1[0], build.1[1]],
        step,
        &excludes,
    );
    let mut next = 0usize;
    for item in selected.iter_mut() {
        if item.priority != 0 {
            continue;
        }
        if let Some(&translation) = cells.get(next) {
            item.translation = translation;
            item.bed_idx = 0;
            next += 1;
        } else {
            item.bed_idx = UNARRANGED;
        }
    }
    Ok(())
}
