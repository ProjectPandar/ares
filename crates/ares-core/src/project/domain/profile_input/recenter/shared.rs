//! Shared extruder printable-area center (`OrcaSlicer.cpp:4383-4413`).

use super::super::Project;
use crate::Point2d;

pub(super) struct SharedCenter([i32; 2]);

impl SharedCenter {
    pub(super) fn from_project(project: &Project, bed: [i32; 2]) -> Self {
        let printer = &project.settings().printer.remaining;
        let areas = &printer.extruder_printable_area.0;
        if areas.is_empty() || areas.len() != printer.extruder_printable_height.0.len() {
            return Self([0; 2]);
        }
        let mut min = [0.0_f64, 0.0];
        let mut max = [f64::from(bed[0]), f64::from(bed[1])];
        for area in areas {
            let (area_min, area_max) = point_box(area);
            for axis in 0..2 {
                min[axis] = min[axis].max(area_min[axis]);
                max[axis] = max[axis].min(area_max[axis]);
            }
        }
        Self([
            ((min[0] + max[0]) * 0.5) as i32,
            ((min[1] + max[1]) * 0.5) as i32,
        ])
    }

    pub(super) fn axis(&self, axis: usize) -> Option<f64> {
        let center = self.0[axis];
        (center != 0).then(|| f64::from(center))
    }
}

fn point_box(points: &[Point2d]) -> ([f64; 2], [f64; 2]) {
    let Some((first, rest)) = points.split_first() else {
        return ([0.0; 2], [0.0; 2]);
    };
    let mut min = [first.x, first.y];
    let mut max = min;
    for point in rest {
        min[0] = min[0].min(point.x);
        min[1] = min[1].min(point.y);
        max[0] = max[0].max(point.x);
        max[1] = max[1].max(point.y);
    }
    (min, max)
}
