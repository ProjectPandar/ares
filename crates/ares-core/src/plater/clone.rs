//! The object menu's "Clone" (`Plater::clone_selection`,
//! `Plater.cpp:22529-22535` → `CloneDialog.cpp:85-125` →
//! `Selection::paste_objects_from_clipboard`, `Selection.cpp:3293-3362`),
//! single-object arm: `count` pastes of the clipboard snapshot, each
//! `Model::add_object(*snapshot)` placed at the nearest empty cell
//! (`GLCanvas3D::get_empty_cells` / `get_nearest_empty_cell`,
//! `GLCanvas3D.cpp:6240-6304`), then the optional current-plate
//! arrange when the dialog checkbox is set (`CloneDialog.cpp:118-121`).
//! The dialog bounds the count to 1..=1000 (`CloneDialog.cpp:45`).
//! See `docs/architecture/2026-12-13-plater-clone-selection.md`.

use super::arrange_job::ArrangeSettings;
use super::clone_sort::sort_cells_by_distance;
use super::selection;
use super::session::Model;
use super::{ArrangeScope, PlaterSession, transformation};
use crate::{ProjectObject, SliceError};

fn refused(what: String) -> SliceError {
    SliceError::InvalidInput(what)
}

/// The plate build volume in stored coordinates: the printable-area
/// bbox over the printable height (`PartPlate::get_build_volume` for
/// the current plate; stored coordinates are plate-local).
struct BedBox {
    min: [f64; 2],
    max: [f64; 2],
    height: f64,
}

impl BedBox {
    fn of(session: &PlaterSession) -> Self {
        let settings = session.project.settings();
        let area = &settings.printer.remaining.printable_area.0;
        let mut min = [f64::MAX; 2];
        let mut max = [f64::MIN; 2];
        for point in area {
            min = [min[0].min(point.x), min[1].min(point.y)];
            max = [max[0].max(point.x), max[1].max(point.y)];
        }
        Self {
            min,
            max,
            height: settings.printer.remaining.printable_height.0,
        }
    }

    fn center(&self) -> [f64; 2] {
        [
            0.5 * (self.min[0] + self.max[0]),
            0.5 * (self.min[1] + self.max[1]),
        ]
    }
}

impl PlaterSession {
    /// Clones the object at `object` `count` times (the dialog's
    /// 1..=1000), each clone a new object under fresh ids with the
    /// source name: every instance takes the one placement
    /// displacement (`Selection.cpp:3343-3349`), so a multi-instance
    /// source's instances stack in XY. With `arrange`, the current
    /// plate is arranged afterwards (`PREPARE_STATE_MENU`).
    pub fn clone_object(
        &mut self,
        (object, count, arrange): (usize, u32, Option<ArrangeSettings>),
    ) -> Result<(), SliceError> {
        if count == 0 || count > 1000 {
            return Err(refused("the number of copies is 1 to 1000".to_owned()));
        }
        let item = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| refused(format!("there is no object {object}")))?;
        if item.instances().is_empty() {
            return Err(refused(format!("object {object} has no instances")));
        }
        let bed = BedBox::of(self);
        for _ in 0..count {
            // Upstream appends the copy at the source transforms first
            // (`Selection.cpp:3322`) and only then searches the empty
            // cells over the live model (`:3324-3341`), so the copy
            // itself already occupies cells in the search.
            let identify = self.next_identify_id();
            let appended = self.project.append_clone_object(object, identify);
            let displacement = self.clone_displacement(object, &bed);
            self.project
                .apply_clone_displacement(appended, displacement);
            let instances = self.project.objects()[appended].instances().len();
            for instance in 0..instances {
                self.plates
                    .notify_instance_update(&Model(&mut self.project), (appended, instance));
            }
        }
        if let Some(settings) = arrange {
            let plate = self.current_plate;
            self.arrange(ArrangeScope::CurrentPlate(plate), settings)?;
        }
        Ok(())
    }

    /// `Selection.cpp:3324-3341` for one paste: start point and offset
    /// from the source's first-instance convex-hull bbox, the nearest
    /// empty cell, and the carried point offset.
    fn clone_displacement(&self, object: usize, bed: &BedBox) -> [f64; 3] {
        let (bbox_min, bbox_max) = selection::instance_bounding_box(&self.project, (object, 0));
        let in_current = bbox_min[0] < bed.max[0]
            && bbox_max[0] > bed.min[0]
            && bbox_min[1] < bed.max[1]
            && bbox_max[1] > bed.min[1];
        let center = [
            0.5 * (bbox_min[0] + bbox_max[0]),
            0.5 * (bbox_min[1] + bbox_max[1]),
        ];
        let first = self.project.objects()[object].instances()[0].transform();
        let first_offset = transformation::get_offset(first);
        let (start_point, start_offset) = if in_current {
            (center, first_offset)
        } else {
            (
                bed.center(),
                [bed.center()[0], bed.center()[1], bed.height * 0.5],
            )
        };
        let step = [
            (bbox_max[0] - bbox_min[0] + 1.0) as f32,
            (bbox_max[1] - bbox_min[1] + 1.0) as f32,
        ];
        let start = [start_point[0] as f32, start_point[1] as f32];
        let cell = self.nearest_empty_cell(bed, start, step);
        [
            f64::from(cell[0]) + (start_offset[0] - start_point[0]),
            f64::from(cell[1]) + (start_offset[1] - start_point[1]),
            start_offset[2],
        ]
    }

    /// `GLCanvas3D::get_nearest_empty_cell` (`GLCanvas3D.cpp:6295-6304`):
    /// the front cell of `get_empty_cells`, or the start point shifted
    /// by 5% of the larger bed side on both axes when none survives.
    fn nearest_empty_cell(&self, bed: &BedBox, start_point: [f32; 2], step: [f32; 2]) -> [f32; 2] {
        let cells = self.empty_cells(bed, start_point, step);
        if let Some(cell) = cells.first() {
            return *cell;
        }
        let offset = 0.05 * (bed.max[0] - bed.min[0]).max(bed.max[1] - bed.min[1]) as f32;
        [start_point[0] + offset, start_point[1] + offset]
    }

    /// `GLCanvas3D::get_empty_cells` (`GLCanvas3D.cpp:6240-6293`): the
    /// step grid over the build volume, a cell kept once per instance
    /// whose 2D hull does not contain it, sorted by distance to the
    /// start point. Hulls are built upstream per object at instance
    /// 0's frame and re-aimed per instance by its Z-rotation delta
    /// and offset (`:6261-6274`); here each instance's hull is the
    /// model parts' projected convex hull in its own frame, equal for
    /// the Z-only rotations the cells are searched under.
    fn empty_cells(&self, bed: &BedBox, start_point: [f32; 2], step: [f32; 2]) -> Vec<[f32; 2]> {
        let min_x = start_point[0]
            - step[0] * ((start_point[0] - bed.min[0] as f32) / step[0]) as i32 as f32;
        let min_y = start_point[1]
            - step[1] * ((start_point[1] - bed.min[1] as f32) / step[1]) as i32 as f32;
        let columns: Vec<f32> = std::iter::successors(Some(min_x), |x| Some(x + step[0]))
            .take_while(|x| *x < bed.max[0] as f32 - step[0] / 2.0)
            .collect();
        let rows: Vec<f32> = std::iter::successors(Some(min_y), |y| Some(y + step[1]))
            .take_while(|y| *y < bed.max[1] as f32 - step[1] / 2.0)
            .collect();
        let mut cells = Vec::with_capacity(columns.len() * rows.len());
        cells.extend(
            columns
                .iter()
                .flat_map(|x| rows.iter().map(move |y| [*x, *y])),
        );
        let mut retained = Vec::new();
        for object in self.project.objects() {
            for instance in object.instances() {
                retain_instance_cells(&mut retained, object, instance.transform(), &cells);
            }
        }
        let start = if start_point[0] < 0.0 && start_point[1] < 0.0 {
            [bed.center()[0] as f32, bed.center()[1] as f32]
        } else {
            start_point
        };
        sort_cells_by_distance(&mut retained, start);
        retained
    }
}

/// One instance's retained cells: every grid cell its hull does not
/// contain, in grid order (`GLCanvas3D.cpp:6276-6282`).
fn retain_instance_cells(
    retained: &mut Vec<[f32; 2]>,
    object: &ProjectObject,
    transform: crate::Transform3d,
    cells: &[[f32; 2]],
) {
    let hull = instance_hull(object, transform);
    if hull.is_empty() {
        return;
    }
    for cell in cells {
        if !hull_contains(&hull, [f64::from(cell[0]), f64::from(cell[1])]) {
            retained.push(*cell);
        }
    }
}

/// The XY convex hull of an instance's model parts in world
/// coordinates (`ModelObject::convex_hull_2d`, `Model.cpp:1819-1881`):
/// the extreme points are mesh vertices, so the hull of every model
/// part vertex projected through the instance transform.
fn instance_hull(object: &ProjectObject, transform: crate::Transform3d) -> Vec<[f64; 2]> {
    let mut points = Vec::new();
    for volume in object.volumes() {
        if volume.volume_type() != crate::ProjectVolumeType::ModelPart {
            continue;
        }
        let world = transform.then(volume.transform());
        let m = world.as_matrix();
        for vertex in volume.mesh().vertices() {
            let v = [vertex.x, vertex.y, vertex.z];
            points.push([
                m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2] + m[0][3],
                m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2] + m[1][3],
            ]);
        }
    }
    convex_hull(points)
}

/// Monotone-chain convex hull, counter-clockwise from the lowest point.
fn convex_hull(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    points.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    points.dedup();
    if points.len() <= 1 {
        return points;
    }
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| {
        (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    };
    let mut lower: Vec<[f64; 2]> = Vec::new();
    for point in &points {
        while lower.len() >= 2
            && cross(lower[lower.len() - 2], lower[lower.len() - 1], *point) <= 0.0
        {
            lower.pop();
        }
        lower.push(*point);
    }
    let mut upper: Vec<[f64; 2]> = Vec::new();
    for point in points.iter().rev() {
        while upper.len() >= 2
            && cross(upper[upper.len() - 2], upper[upper.len() - 1], *point) <= 0.0
        {
            upper.pop();
        }
        upper.push(*point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// `Polygon::contains` for a convex hull: inside on one consistent
/// side of every edge (boundary counts as inside).
fn hull_contains(hull: &[[f64; 2]], point: [f64; 2]) -> bool {
    let mut sign = 0.0f64;
    for edge in 0..hull.len() {
        let a = hull[edge];
        let b = hull[(edge + 1) % hull.len()];
        let cross = (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]);
        if cross != 0.0 {
            if sign == 0.0 {
                sign = cross;
            } else if (cross < 0.0) != (sign < 0.0) {
                return false;
            }
        }
    }
    true
}
