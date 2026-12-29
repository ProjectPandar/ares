//! Streaming two-box approximation of the final-move printable-area check.
//!
//! `calculate_time` inserts vertices between a block's preceding and current
//! stored positions; the inner box takes the extrusion ends and the outer box
//! also takes the position before each extrusion. Any inserted vertex is
//! bounded by the outer box. Only when the two boxes produce different check
//! results, or a coordinate reaches the signed low-word regime, does the caller
//! run the exact final-move check.

use std::collections::BTreeMap;

use super::{
    Group, PrintableAreaOutcome, coordinate_needs_exact, evaluate_groups, extruder_offsets,
    parse_object_label_id, parse_print_z, polygon, scale_round,
};
use crate::{
    Point3d, ProjectSettings, SliceError, geometry::Point, project_slice::MachineFrameTransform,
};

struct TrackerGroup {
    key: (i32, usize),
    inner_min_x: f64,
    inner_min_y: f64,
    inner_max_x: f64,
    inner_max_y: f64,
    outer_min_x: f64,
    outer_min_y: f64,
    outer_max_x: f64,
    outer_max_y: f64,
    max_print_z: f32,
}

pub(crate) struct PrintableAreaTracker {
    groups: Vec<TrackerGroup>,
    last: usize,
    object: i32,
    print_z: f32,
    custom: bool,
    xy_offset: [f64; 2],
    offsets: Vec<[f32; 2]>,
    machine_frame: MachineFrameTransform,
    active_frame: bool,
    belt_printer: bool,
}

impl PrintableAreaTracker {
    pub(crate) fn new(settings: &ProjectSettings, xy_offset: [f64; 2]) -> Self {
        let printer = &settings.printer.remaining;
        let machine_frame = MachineFrameTransform::from_printer(printer);
        Self {
            groups: Vec::new(),
            last: 0,
            object: -1,
            print_z: 0.0,
            custom: false,
            xy_offset,
            offsets: extruder_offsets(settings),
            active_frame: machine_frame.is_active(),
            machine_frame,
            belt_printer: printer.belt_printer.0,
        }
    }

    /// `process_tags` (`GCodeProcessor.cpp:4423-4463`).
    pub(crate) fn tag(&mut self, line: &str, bbl: bool) {
        let line = line.trim_start_matches([' ', '\t']);
        let Some(comment) = line.strip_prefix(';') else {
            return;
        };
        let role = if bbl { " FEATURE: " } else { "TYPE:" };
        if let Some(role) = comment.strip_prefix(role) {
            self.custom = role == "Custom";
        } else if comment.starts_with(" start printing object") {
            self.object = parse_object_label_id(comment);
        } else if comment.starts_with(" stop printing object") {
            self.object = -1;
        } else if let Some(z) = comment.strip_prefix(" Z_HEIGHT:") {
            self.print_z = parse_print_z(z);
        } else if self.belt_printer
            && let Some(z) = comment.strip_prefix("Z:")
        {
            self.print_z = parse_print_z(z);
        }
    }

    /// One parsed linear move, before optional actual-speed vertex insertion.
    pub(crate) fn motion(
        &mut self,
        delta: [f64; 4],
        start: [f64; 4],
        end: [f64; 4],
        filament: usize,
    ) {
        if self.custom
            || delta[3] <= 0.0
            || (delta[0] == 0.0 && delta[1] == 0.0 && (delta[2] == 0.0 || !self.active_frame))
        {
            return;
        }
        let offset = self.offsets.get(filament).copied().unwrap_or_default();
        let (end_x, end_y, start_x, start_y) = if self.active_frame {
            let (end_x, end_y) = self.point_mm(end[0], end[1], offset);
            let (start_x, start_y) = self.point_mm(start[0], start[1], offset);
            (end_x, end_y, start_x, start_y)
        } else {
            (
                f64::from((end[0] + self.xy_offset[0]) as f32 + offset[0]),
                f64::from((end[1] + self.xy_offset[1]) as f32 + offset[1]),
                f64::from((start[0] + self.xy_offset[0]) as f32 + offset[0]),
                f64::from((start[1] + self.xy_offset[1]) as f32 + offset[1]),
            )
        };
        let key = (self.object, filament);
        let index = if self
            .groups
            .get(self.last)
            .is_some_and(|group| group.key == key)
        {
            self.last
        } else if let Some(index) = self.groups.iter().position(|group| group.key == key) {
            self.last = index;
            index
        } else {
            let index = self.groups.len();
            self.groups.push(TrackerGroup {
                key,
                inner_min_x: end_x,
                inner_min_y: end_y,
                inner_max_x: end_x,
                inner_max_y: end_y,
                outer_min_x: end_x,
                outer_min_y: end_y,
                outer_max_x: end_x,
                outer_max_y: end_y,
                max_print_z: 0.0,
            });
            self.last = index;
            index
        };
        let group = &mut self.groups[index];
        if end_x < group.inner_min_x {
            group.inner_min_x = end_x;
        }
        if end_y < group.inner_min_y {
            group.inner_min_y = end_y;
        }
        if end_x > group.inner_max_x {
            group.inner_max_x = end_x;
        }
        if end_y > group.inner_max_y {
            group.inner_max_y = end_y;
        }
        if start_x < group.outer_min_x {
            group.outer_min_x = start_x;
        }
        if start_y < group.outer_min_y {
            group.outer_min_y = start_y;
        }
        if end_x < group.outer_min_x {
            group.outer_min_x = end_x;
        }
        if end_y < group.outer_min_y {
            group.outer_min_y = end_y;
        }
        if start_x > group.outer_max_x {
            group.outer_max_x = start_x;
        }
        if start_y > group.outer_max_y {
            group.outer_max_y = start_y;
        }
        if end_x > group.outer_max_x {
            group.outer_max_x = end_x;
        }
        if end_y > group.outer_max_y {
            group.outer_max_y = end_y;
        }
        if self.print_z > group.max_print_z {
            group.max_print_z = self.print_z;
        }
    }

    fn point_mm(&self, x: f64, y: f64, offset: [f32; 2]) -> (f64, f64) {
        let stored_x = (x + self.xy_offset[0]) as f32 + offset[0];
        let stored_y = (y + self.xy_offset[1]) as f32 + offset[1];
        let machine_x = f64::from(stored_x) - self.xy_offset[0] - f64::from(offset[0]);
        let machine_y = f64::from(stored_y) - self.xy_offset[1] - f64::from(offset[1]);
        let build = self
            .machine_frame
            .apply_inverse(Point3d::new(machine_x, machine_y, 0.0));
        (build.x + self.xy_offset[0], build.y + self.xy_offset[1])
    }

    pub(crate) fn result(
        &self,
        settings: &ProjectSettings,
    ) -> Result<PrintableAreaOutcome, SliceError> {
        let printer = &settings.printer.remaining;
        let plate = polygon(&printer.printable_area.0);
        let plate_offset = Point::new(
            scale_round(self.xy_offset[0]),
            scale_round(self.xy_offset[1]),
        );
        if plate.points().iter().any(|point| {
            coordinate_needs_exact(point.x() + plate_offset.x())
                || coordinate_needs_exact(point.y() + plate_offset.y())
        }) {
            return Ok(PrintableAreaOutcome::NeedsExact);
        }
        let mut inner = BTreeMap::new();
        let mut outer = BTreeMap::new();
        for group in &self.groups {
            let inner_group = Group {
                min: Point::new(
                    scale_round(group.inner_min_x),
                    scale_round(group.inner_min_y),
                ),
                max: Point::new(
                    scale_round(group.inner_max_x),
                    scale_round(group.inner_max_y),
                ),
                max_print_z: group.max_print_z,
            };
            let outer_group = Group {
                min: Point::new(
                    scale_round(group.outer_min_x),
                    scale_round(group.outer_min_y),
                ),
                max: Point::new(
                    scale_round(group.outer_max_x),
                    scale_round(group.outer_max_y),
                ),
                max_print_z: group.max_print_z,
            };
            if outer_group.needs_exact() {
                return Ok(PrintableAreaOutcome::NeedsExact);
            }
            inner.insert(group.key, inner_group);
            outer.insert(group.key, outer_group);
        }
        let inner = evaluate_groups(settings, self.xy_offset, &inner)?;
        let outer = evaluate_groups(settings, self.xy_offset, &outer)?;
        if inner == outer {
            Ok(PrintableAreaOutcome::Resolved(inner))
        } else {
            Ok(PrintableAreaOutcome::NeedsExact)
        }
    }
}
