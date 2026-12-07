//! The equal-size exclusion change in `OrcaSlicer.cpp:4432–4436,4539–4713`.

use super::{Project, bed_center_offset, point_pairs, saved_bed_size, shift_wipe_tower};
use crate::{Point2d, SliceError, plater::cli_recenter_bounds};

pub(crate) struct SavedCliBed {
    size: [i32; 3],
    exclusion: Vec<(f64, f64)>,
}

impl Project {
    pub(crate) fn capture_cli_refresh_bed(&self) -> Option<SavedCliBed> {
        if !self.documents.bbl_family_3mf || self.plates.len() != 1 {
            return None;
        }
        let raw = &self.documents.project_settings_raw;
        let size = saved_bed_size(raw).map(|extent| extent as i32);
        if size.into_iter().any(|extent| extent <= 0) {
            return None;
        }
        let exclusion = raw
            .get("bed_exclude_area")
            .map_or_else(Vec::new, point_pairs);
        Some(SavedCliBed { size, exclusion })
    }
}

impl SavedCliBed {
    pub(crate) fn recenter(self, project: Project) -> Result<Project, SliceError> {
        let printer = &project.settings().printer.remaining;
        let Some([width, depth]) = rectangle_span(&printer.printable_area.0) else {
            return Ok(project);
        };
        let dimensions = [
            width as i32,
            depth as i32,
            printer.printable_height.0 as i32,
        ];
        if self.size != dimensions || !printer.extruder_printable_area.0.is_empty() {
            return Ok(project);
        }
        let exclusion = &printer.bed_exclude_area.0;
        if exclusion.iter().map(|p| (p.x, p.y)).eq(self.exclusion) {
            return Ok(project);
        }
        let Some(exclude) = rectangle_span(exclusion) else {
            return Ok(project);
        };
        let (mut project, bounds) = cli_recenter_bounds(project)?;
        let Some((min, max)) = bounds else {
            return Ok(project);
        };
        let center = std::array::from_fn(|axis| {
            let extent = f64::from(dimensions[axis]);
            if max[axis] - min[axis] > extent - exclude[axis] {
                extent / 2.0
            } else {
                (extent + exclude[axis]) / 2.0
            }
        });
        let offset = bed_center_offset(center, (min, max));
        project.translate_all_instances(offset);
        shift_wipe_tower(&mut project.documents.project_settings_raw, offset);
        let print = &mut project.settings.project.print;
        print.wipe_tower_x.0[0].0 += offset[0];
        print.wipe_tower_y.0[0].0 += offset[1];
        Ok(project)
    }
}

/// `translate_models` takes the exclusion span from the first and diagonal corners.
fn rectangle_span(points: &[Point2d]) -> Option<[f64; 2]> {
    let [first, side, diagonal, far_side] = points else {
        return None;
    };
    let corners = [(side.x, side.y), (far_side.x, far_side.y)];
    let expected = [(diagonal.x, first.y), (first.x, diagonal.y)];
    let span = [diagonal.x - first.x, diagonal.y - first.y];
    (span.iter().all(|extent| *extent > 0.0)
        && (corners == expected || corners == [expected[1], expected[0]]))
    .then_some(span)
}
